#!/usr/bin/env bash
# Test of post-merge-report.sh (#8045): which report opens, keeps and closes
# the "main is red" issue. A fake gh keeps the issues as files and a real git
# history gives the order of the commits: c1 - c2 - c3 on one line, and x with
# no common commit. Each case runs one or more reports and checks the end state.
# The fake returns what the script's --jq filters produce; the filters
# themselves run only against the real gh.
# Usage: bash .github/scripts/test-post-merge-report.sh   (SCRIPT overrides the script)
# Provenance: our own docs/process/merge.md "Red main hold" and issue #8045;
# GitHub's public Actions documentation (concurrency, `queue`).
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
script="${SCRIPT:-$here/post-merge-report.sh}"
workflow="$here/../workflows/post-merge.yml"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# An issue is the directory $FAKE/<number> with state, body and comments.
# $FAKE/fail-<list|view|edit|comment|close> makes that call fail.
# $FAKE/stale-open holds numbers that the late search index still lists as open.
# $FAKE/slow makes each call take some time, so that two reports overlap.
cat >"$tmp/gh" <<'EOS'
#!/usr/bin/env bash
[ "$1" = issue ] || exit 2
cmd=$2
shift 2
echo "$cmd $*" >>"$FAKE/log"
[ ! -e "$FAKE/slow" ] || sleep 0.05
[ ! -e "$FAKE/fail-$cmd" ] || { echo "HTTP 502" >&2; exit 1; }
n=$1 state="" body="" json=""
while [ $# -gt 0 ]; do
  case "$1" in
    --state) state=$2; shift ;;
    --body) body=$2; shift ;;
    --json) json=$2; shift ;;
  esac
  shift
done
issues() { (cd "$FAKE" && ls -d [0-9]* 2>/dev/null | sort -rn); }
case "$cmd" in
  list)
    if [ "$state" = all ]; then issues | head -n 1; else
      for i in $(issues); do
        if [ "$(cat "$FAKE/$i/state")" = OPEN ] || grep -qx "$i" "$FAKE/stale-open" 2>/dev/null; then echo "$i"; fi
      done
    fi
    ;;
  view)
    [ "$json" = body ] || cat "$FAKE/$n/state"
    cat "$FAKE/$n/body"
    ;;
  create)
    n=$(($(issues | head -n 1) + 1))
    mkdir "$FAKE/$n"
    echo OPEN >"$FAKE/$n/state"
    printf '%s\n' "$body" >"$FAKE/$n/body"
    ;;
  edit) [ -z "$body" ] || printf '%s\n' "$body" >"$FAKE/$n/body" ;;
  comment) printf '%s\n' "$body" >>"$FAKE/$n/comments" ;;
  close) echo CLOSED >"$FAKE/$n/state" ;;
  *) exit 2 ;;
esac
EOS
chmod +x "$tmp/gh"

git() { command git -C "$tmp/repo" -c user.name=t -c user.email=t@t -c commit.gpgsign=false "$@"; }
mkdir "$tmp/repo"
git init -q
commit() { git commit -q --allow-empty -m "$1" && git rev-parse HEAD; }
c1=$(commit c1)
c2=$(commit c2)
c3=$(commit c3)
git checkout -q --orphan other
x=$(commit x)
gone=9999999999999999999999999999999999999999

count=0
fail=0
new_case() {
  count=$((count + 1))
  name=$1
  FAKE="$tmp/case-$count"
  mkdir "$FAKE"
  : >"$FAKE/log"
}
issue() { # <number> <OPEN|CLOSED> <marked commit, or - for no marker>
  mkdir "$FAKE/$1"
  echo "$2" >"$FAKE/$1/state"
  echo "The gate failed." >"$FAKE/$1/body"
  [ "$3" = - ] || printf '\n<!-- post-merge-last-sha: %s -->\n' "$3" >>"$FAKE/$1/body"
}
report() { # <success|failure> <commit>
  (cd "$tmp/repo" && FAKE="$FAKE" GH="$tmp/gh" REPO=o/r STATUS="$1" SHA="$2" RUN_URL=https://run \
    OUTPUT=/dev/null bash "$script") >>"$FAKE/out" 2>&1
  rc=$?
}
# The end state: "<number> <state> <marked commit>" of each issue, by name.
state() {
  local i m s=""
  for i in $(cd "$FAKE" && ls -d [0-9]* 2>/dev/null | sort -n); do
    m=$(sed -n 's/.*<!-- post-merge-last-sha: \(.*\) -->.*/\1/p' "$FAKE/$i/body" | paste -sd, -)
    case "$m" in "$c1") m=c1 ;; "$c2") m=c2 ;; "$c3") m=c3 ;; "$x") m=x ;; "$gone") m=gone ;; "") m=- ;; esac
    s="$s${s:+; }$i $(cat "$FAKE/$i/state") $m"
  done
  echo "${s:-no issue}"
}
writes() { grep -cE '^(create|edit|comment|close) ' "$FAKE/log"; }
expect() { # <end state> [exit code of the last report] [number of writes]
  local got
  got="$(state)"
  if [ "$got" = "$1" ] && [ "$rc" = "${2:-0}" ] && { [ -z "${3:-}" ] || [ "$(writes)" = "$3" ]; }; then
    printf 'ok   %-42s -> %s\n' "$name" "$got"
  else
    printf 'FAIL %-42s -> %s (exit %s, %s writes), want %s (exit %s, %s writes)\n' \
      "$name" "$got" "$rc" "$(writes)" "$1" "${2:-0}" "${3:-any}"
    sed 's/^/     /' "$FAKE/out"
    fail=1
  fi
}

# Order of the commits.
new_case old-green-after-newer-red
report failure "$c2"; report success "$c1"
expect "1 OPEN c2" 0 1
new_case newer-green-after-red
report failure "$c1"; report success "$c2"
expect "1 CLOSED c2"
new_case same-commit-green-on-a-re-run
report failure "$c1"; report success "$c1"
expect "1 CLOSED c1"
new_case old-red-after-newer-green
issue 1 CLOSED "$c1"; report success "$c3"; report failure "$c2"
expect "1 CLOSED c3" 0 1
new_case old-red-after-newer-green-closed-it
report failure "$c1"; report success "$c3"; report failure "$c2"
expect "1 CLOSED c3"
new_case old-red-after-newer-red-keeps-the-commit
report failure "$c3"; report failure "$c1"; report success "$c2"
expect "1 OPEN c3" 0 1
new_case newer-red-moves-the-commit
report failure "$c1"; report failure "$c3"; report success "$c2"
expect "1 OPEN c3"
new_case newer-red-after-green-opens-a-new-issue
issue 1 CLOSED "$c1"; report failure "$c2"
expect "1 CLOSED c1; 2 OPEN c2"
new_case green-closes-only-the-issues-it-contains
issue 1 OPEN "$c1"; issue 2 OPEN "$c3"; report success "$c2"
expect "1 CLOSED c2; 2 OPEN c3"

# No proof of the order: never close.
new_case unrelated-green
issue 1 OPEN "$c1"; report success "$x"
expect "1 OPEN c1" 0 0
new_case unrelated-red-gets-its-own-issue
issue 1 OPEN "$x"; report failure "$c1"; report success "$c2"
expect "1 OPEN x; 2 CLOSED c2"
new_case red-commit-not-in-git
issue 1 OPEN "$gone"; report success "$c3"
expect "1 OPEN gone" 0 0
new_case green-commit-not-in-git
issue 1 OPEN "$c1"; report success "$gone"
expect "1 OPEN c1" 0 0
new_case open-issue-without-a-marker
issue 1 OPEN -; report success "$c3"
expect "1 OPEN -" 0 0
new_case red-gives-the-marker-back
issue 1 OPEN -; report failure "$c1"; report success "$c2"
expect "1 CLOSED c2"

# The search index is late: the state in the issue decides.
new_case red-with-a-closed-issue-still-listed-open
issue 1 CLOSED "$c1"; echo 1 >"$FAKE/stale-open"; report failure "$c2"
expect "1 CLOSED c1; 2 OPEN c2"

# GitHub fails: no wrong close, no second issue, and the job is red.
for call in list view; do
  for status in success failure; do
    new_case "api-failure-$call-$status"
    issue 1 OPEN "$c1"; : >"$FAKE/fail-$call"; report "$status" "$c2"
    expect "1 OPEN c1" 1 0
  done
done
new_case api-failure-edit-never-closes
issue 1 OPEN "$c1"; : >"$FAKE/fail-edit"; report success "$c2"
expect "1 OPEN c1" 1
new_case api-failure-comment-keeps-the-red-commit
issue 1 OPEN "$c1"; : >"$FAKE/fail-comment"; report failure "$c3"
rm "$FAKE/fail-comment"; report success "$c2"
expect "1 OPEN c3"

# Two reports at the same time. The workflow lets one report run and the others
# wait. First that contract, then two reports that overlap behind one lock (the
# concurrency group), in both orders. The end state is the same in both: the
# commits of the issues that are open.
new_case workflow-runs-one-report-at-a-time
block=$(sed -n '/^  report:$/,$p' "$workflow" | sed -n '/^    concurrency:$/,/^    permissions:$/p' | sed '1d;$d')
want='      group: post-merge-report
      cancel-in-progress: false
      queue: max'
if [ "$block" = "$want" ]; then printf 'ok   %s\n' "$name"; else
  printf 'FAIL %s: the report job has\n%s\n' "$name" "$block"
  fail=1
fi
queued() { (flock 9; report "$@"; exit "$rc") 9>"$FAKE/group"; }
both() { # <commits of the open issues> <status> <commit> <status> <commit>
  local want=$1 order a b got base=$name
  shift
  for order in first-then-second second-then-first; do
    new_case "$base-$order"
    issue 1 OPEN "$c1"
    : >"$FAKE/slow"
    queued "$1" "$2" & a=$!
    sleep 0.05 # the first one has the lock, or is in the middle of its work
    queued "$3" "$4" & b=$!
    rc=0
    wait "$a" || rc=$?
    wait "$b" || rc=$?
    got=$(state | tr ';' '\n' | awk '$2 == "OPEN" { print $3 }' | paste -sd, -)
    if [ "${got:-none}" = "$want" ] && [ "$rc" = 0 ]; then
      printf 'ok   %-42s -> open: %s\n' "$name" "${got:-none}"
    else
      printf 'FAIL %-42s -> open: %s (exit %s), want %s: %s\n' "$name" "${got:-none}" "$rc" "$want" "$(state)"
      fail=1
    fi
    set -- "$3" "$4" "$1" "$2"
  done
}
name=both-old-green-new-red
both c3 success "$c2" failure "$c3"
name=both-old-red-new-green
both none failure "$c2" success "$c3"
name=both-red
both c3 failure "$c2" failure "$c3"
exit "$fail"
