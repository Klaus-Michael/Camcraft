#!/usr/bin/env bash
# post-merge.yml's reporting (#1451): one rolling issue "main is red
# (post-merge gate)". Red: open it, or comment on the open one, with the
# failing suites, the head sha and the run URL. Green: comment the green sha
# and close it. Never one issue per run.
# Inputs (env): STATUS (success|failure), SHA, RUN_URL, REPO, OUTPUT (the
# gate's stdout file), GH (gh binary override, tests use a fake), WASM_RESULT
# (the wasm job's result, #5836: success|failure|skipped; failure adds a named
# wasm row to the failing steps, and a failed wasm job is never a runner stall).
# Priority (AGENTS.md "Priorities", P1..P9): a red gate on main is P2; it is
# P1 (wrong output) only when a failing suite is one of OUTPUT_SUITES below,
# the suites whose job is to compare posted NC or CL output with a golden or
# recorded stream. A compile error, a lathe/sim/motion law or a post-crate
# unit (lib) test stays P2. An open P2 issue is raised to P1 when a later run
# fails an output suite; it is never lowered here (a human does that).
# Order (#3184, #8045): each push to main has its own run, so runs can finish
# out of order. The body of the rolling issue keeps the last reported commit in
# a hidden marker (MARK below). The marker moves only to the same commit or to
# a descendant of it. This needs the full history (fetch-depth: 0).
#   Green: closes an open issue only when its commit is the marked commit or a
#   descendant of it. An older commit, an unrelated or unknown commit, or an
#   issue without a marker: the issue stays open.
#   Red: a commit older than the commit of a rolling issue reports nothing, so
#   it opens no issue after a newer green run. A commit that cannot be compared
#   with the open issue opens its own issue.
#   A failed read of GitHub ends the script with exit 1 before any write.
# The read, the decision and the writes are not one atomic step: the report job
# must run one at a time (post-merge.yml, concurrency group post-merge-report).
# Test: .github/scripts/test-post-merge-report.sh.
# Runner stall (#3303): a red run with no FAIL row, but with a STALL row (the
# xtask watchdog killed a silent step) or the "gate step TIMEOUT" line (the
# workflow's step timeout stopped the gate), is a runner stop, not a red main.
# It opens and comments on no issue: it writes one warning that names the step
# and the runner (env RUNNER), and exits 0. The coordinator logs it on the
# runner-stop issue and re-runs the run one time (AGENTS.md "Runner stops").
# Provenance: our own AGENTS.md "Issue Law"; GitHub's public gh CLI docs.
set -uo pipefail
gh_bin="${GH:-gh}"
repo="${REPO:?REPO is required}"
sha="${SHA:?SHA is required}"
title="main is red (post-merge gate)"
short="${sha:0:10}"

# Read after the block below, which runs only on a red status: set them first.
summary=""
red_rows=""
red_progress=""
if [ "${STATUS:-}" != success ]; then
  gate_out="${OUTPUT:-/dev/null}"
  summary=$(sed -n '/^== gate summary/,$p' "$gate_out" 2>/dev/null || true)
  # A FAIL anywhere is a red main: a FAIL row of the summary, or a "FAIL in"
  # line that the gate prints as each step ends. A later hang can stop the
  # gate before its summary, so the progress lines count too (#3303). No
  # grep -q in a pipe here: under pipefail its early exit can give the writer
  # SIGPIPE, and a match then reads as a miss.
  red_rows=$(grep -E '^ +FAIL ' <<<"$summary" || true)
  red_progress=$(grep -E '^ +FAIL in ' "$gate_out" 2>/dev/null || true)
  # A failed wasm job is a red main, never a runner stall (#5836).
  if [ -z "$red_rows" ] && [ -z "$red_progress" ] && [ "${WASM_RESULT:-}" != failure ]; then
    stalls=$(grep -E '^ +STALL ' <<<"$summary" || true)
    [ -n "$stalls" ] || stalls=$(grep -E '^gate step TIMEOUT ' "$gate_out" 2>/dev/null || true)
    if [ -n "$stalls" ]; then
      stalls=$(head -n 10 <<<"$stalls")
      step=$(sed -E -e 's/^ +STALL +[0-9]+s +//' -e 's/^gate step TIMEOUT .*last started step: //' -e 's/  .*//' <<<"$stalls" | paste -sd ';' -)
      echo "::warning title=runner stall::runner stall: $step on ${RUNNER:-unknown runner} at $short (${RUN_URL:-no run url}); not a red main, no issue opened"
      printf 'runner stall: %s on %s\n%s\n' "$step" "${RUNNER:-unknown runner}" "$stalls"
      exit 0
    fi
  fi
fi

# Whole test-binary names (the stem of tests/<name>.rs), matched anchored,
# never as substrings: "compost" or a "post suites" step note does not match.
# Taken from the batch tier's plan (cargo xtask gate batch --dry-run): app's
# golden CL/NC suites and posted-output suites, post's recorded-stream and
# per-dialect golden suites (script_<dialect>).
OUTPUT_SUITES='^(golden_cl|solid_law_goldens|recorded_post_streams|recorded_streams|posting|post_engine|post_cycle_feed_spindle|carvera_post|grblhal_post|lathe_post|lathe_post_css|lathe_post_g76|lathe_post_inch|lathe_post_tormach|lathe_post_tormach_thread|plasma_post|tinyg_post|tormach_post|wire_post|fanuc_post|doosan_dnm_post|inverted_post|script_[a-z0-9_]+)$'

# Only an agent-filed issue (source:agent) is ever commented on or closed here;
# a human-filed issue with the same title is left alone.
list_issues() { # <open|all> <jq selection of the matching numbers>
  "$gh_bin" issue list -R "$repo" --state "$1" --label source:agent --search "\"$title\" in:title sort:created-desc" \
    --limit 20 --json number,title \
    --jq "[.[] | select(.title == \"$title\")]$2"
}
if ! listed=$(list_issues open "[].number") ||
  # The newest rolling issue, open or closed: it holds the order marker.
  ! latest=$(list_issues all "[0].number // empty"); then
  echo "cannot list the rolling issues; report stopped without a change" >&2
  exit 1
fi

MARK="post-merge-last-sha"
marker="<!-- $MARK: $sha -->"

# Where this run's commit is against commit $1: same, newer (a descendant),
# older (an ancestor), or unknown (no common line, or git cannot decide).
relation() {
  local this that
  this=$(git rev-parse --verify --quiet "$sha^{commit}" 2>/dev/null) || this=""
  that=$(git rev-parse --verify --quiet "$1^{commit}" 2>/dev/null) || that=""
  if [ -z "$this" ] || [ -z "$that" ]; then echo unknown
  elif [ "$this" = "$that" ]; then echo same
  elif git merge-base --is-ancestor "$that" "$this" 2>/dev/null; then echo newer
  elif git merge-base --is-ancestor "$this" "$that" 2>/dev/null; then echo older
  else echo unknown; fi
}

# Write this run's commit into the marker of issue $1. The old marker line is
# replaced, never kept: the body holds one marker.
set_marker() {
  local body kept
  if ! body=$("$gh_bin" issue view "$1" -R "$repo" --json body --jq .body 2>/dev/null); then
    echo "cannot read issue #$1 body; marker not updated" >&2
    return 1
  fi
  kept=$(printf '%s\n' "$body" | sed "/<!-- $MARK: /d")
  "$gh_bin" issue edit "$1" -R "$repo" --body "$kept

$marker"
}

# Read every issue before the first write. The list comes from GitHub's search
# index, which can be late: the state in the issue itself decides.
open=""        # the open rolling issues, newest first
older=""       # an issue whose marked commit is newer than this run's commit
rel=()         # issue number -> relation, or "none" without a marker
for n in $(printf '%s\n' "$latest" "$listed" | awk 'NF && !seen[$0]++'); do
  if ! view=$("$gh_bin" issue view "$n" -R "$repo" --json state,body --jq '.state + "\n" + .body' 2>/dev/null); then
    echo "cannot read issue #$n; report stopped without a change" >&2
    exit 1
  fi
  case "${view%%$'\n'*}" in
    OPEN) open="$open $n" ;;
    CLOSED) ;;
    *) if grep -qxF -- "$n" <<<"$listed"; then open="$open $n"; fi ;;
  esac
  last=$(sed -n "s/.*<!-- $MARK: \([0-9a-f]\{7,40\}\) -->.*/\1/p" <<<"$view" | tail -n 1)
  if [ -n "$last" ]; then rel[$n]=$(relation "$last"); else rel[$n]=none; fi
  if [ "${rel[$n]}" = older ] && [ -z "$older" ]; then
    older="$n"
    echo "::notice title=post-merge report::$short is older than the last reported commit ${last:0:10} (#$n)"
  fi
done

if [ "${STATUS:-}" = success ]; then
  for n in $open; do
    case "${rel[$n]}" in
      same | newer)
        set_marker "$n" || exit 1
        "$gh_bin" issue comment "$n" -R "$repo" --body "Green again: the post-merge batch gate passed on \`$sha\` (${RUN_URL:-no run url}). Closing; a new red run opens a new issue." || exit 1
        "$gh_bin" issue close "$n" -R "$repo" --reason completed || exit 1
        echo "closed #$n"
        ;;
      older) echo "#$n stays open: a newer commit is red" ;;
      *) echo "::warning title=main-is-red issue not closed::#$n stays open: cannot show that the green commit $short contains its red commit" ;;
    esac
  done
  # Record the green commit on the newest issue when it was closed before, so
  # an older red run that finishes later does not open a new issue.
  if [ -n "$latest" ] && ! grep -qw -- "$latest" <<<"$open"; then
    case "${rel[$latest]}" in same | newer | none) set_marker "$latest" || exit 1 ;; esac
  fi
  [ -n "$open" ] || echo "green, no open red issue"
  exit 0
fi

if [ -n "$older" ]; then
  echo "red, but a newer commit was reported on #$older: nothing reported"
  exit 0
fi

# Failing steps: the gate summary's "  FAIL  <secs>s  <step>  <note>" rows.
# Without a summary, the "FAIL in" lines of the steps that ended red.
fails=$(head -n 40 <<<"$red_rows")
[ -n "$fails" ] || fails=$(head -n 40 <<<"$red_progress")
# A sharded run (#6065, post-merge-lanes.sh): a lane with no output, lanes on
# different heads, and the verdict's lane faults are lines that start with the lane.
[ -n "$fails" ] || fails=$(grep -E '^(- )?lane [0-9]+/[0-9]+[ :]' "${OUTPUT:-/dev/null}" 2>/dev/null | head -n 40 || true)
# The wasm job (#5836) is not a gate step: it gets its own named row, so a red
# wasm build over a green gate names wasm and not "the gate did not finish".
if [ "${WASM_RESULT:-}" = failure ]; then
  wasm_row="  FAIL  wasm  the browser shell build job (web/build-app-wasm.sh) failed; its log is the wasm job of the run"
  if [ -n "$fails" ]; then fails=$(printf '%s\n%s' "$fails" "$wasm_row"); else fails="$wasm_row"; fi
fi
[ -n "$fails" ] || fails="(no FAIL row in the gate summary: the gate did not finish or failed to build; see the run)"
# The FAIL rows' notes read "failed: tests/<name>.rs, ..." (xtask exec.rs read_log,
# which prints cargo's "Running <path>"); a directory suite reads tests/<name>/main.rs.
suites=$(printf '%s\n' "$fails" | grep -oE 'tests/[A-Za-z0-9_]+(/main)?\.rs' | sed -e 's#^tests/##' -e 's#\.rs$##' -e 's#/main$##' | sort -u || true)
out_hit=$(printf '%s\n' "$suites" | grep -E "$OUTPUT_SUITES" || true)

body=$(printf 'The post-merge batch gate failed on `%s`.\n\nRun: %s\n\nFailing steps:\n```\n%s\n```\n\nEach push to main has its own run, so this run gates exactly this commit. If the run of the commit before it is green, this commit broke main. Fix it in the normal order; this issue closes itself on the next green run.\n\n%s\n' \
  "$sha" "${RUN_URL:-no run url}" "$fails" "$marker")

# Comment on the newest open issue that this commit follows. An issue whose
# commit cannot be compared gets no comment: its marker could not name this red
# commit, and a green run of the other line would close it. A new issue does.
target=""
for n in $open; do
  case "${rel[$n]}" in same | newer | none) target="$n"; break ;; esac
done
if [ -n "$target" ]; then
  # The marker goes first: if a later write fails, the issue already names this
  # red commit, and the green run of an older commit does not close it.
  set_marker "$target" || exit 1
  "$gh_bin" issue comment "$target" -R "$repo" --body "Still red on \`$short\` (${RUN_URL:-no run url}).

Failing steps:
\`\`\`
$fails
\`\`\`" || exit 1
  if [ -n "$out_hit" ]; then
    "$gh_bin" issue edit "$target" -R "$repo" --add-label P1 --remove-label P2 || exit 1
  fi
  echo "commented on #$target"
else
  prio=P2; [ -n "$out_hit" ] && prio=P1
  "$gh_bin" issue create -R "$repo" --title "$title" \
    --label "$prio" --label source:agent --label effort:low --label area:build \
    --body "$body" || exit 1
fi
