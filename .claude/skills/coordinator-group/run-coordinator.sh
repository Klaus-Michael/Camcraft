#!/usr/bin/env bash
# Start one coordinator of the coordinator group the right way: through coor wrap, one at a time.
# Provenance: our own process (docs/process/roles.md **Coordinator group**; skill coordinator-group).
#
#   run-coordinator.sh           start, and continue the last conversation if there is one
#   run-coordinator.sh --new     start with an empty conversation
#   run-coordinator.sh --check   only check that all is ready; start nothing
#
# Run it from the clone of the coordinator, by its path. It works on Linux and on macOS.
# Settings (environment):
#   COORDINATOR_HOME   the settings folder of this coordinator (default: ~/.coor-camcraft-coordinator).
#                      An inherited COOR_HOME is not used: it can be the folder of a different agent.
#   COORDINATOR_TOOL   the agent tool that coor wrap starts (default: claude)
#   COORDINATOR_MODEL  the model for the tool (default: the default of the tool)
#   COORDINATOR_ARGS   more options for the tool, divided by spaces (default: none)
#   COORDINATOR_TMPDIR a folder for temporary files (default: the system folder)
# The script reads no token and prints none.
set -euo pipefail

die() { echo "run-coordinator.sh: $*" >&2; exit 1; }

# A time limit where the system has one (macOS has no `timeout` without extra tools).
limit() {
  local seconds="$1"; shift
  if command -v timeout >/dev/null 2>&1; then timeout "$seconds" "$@"
  elif command -v gtimeout >/dev/null 2>&1; then gtimeout "$seconds" "$@"
  else "$@"
  fi
}

mode="${1:-}"
case "$mode" in ""|--new|--check) ;; *) die "unknown option '$mode' (use --new or --check)";; esac

home="${COORDINATOR_HOME:-$HOME/.coor-camcraft-coordinator}"
home="${home%/}"
if [ -n "${COOR_HOME:-}" ] && [ "$COOR_HOME" != "$home" ]; then
  echo "run-coordinator.sh: the inherited COOR_HOME is not used; the folder is $home" >&2
fi
export COOR_HOME="$home"
unset COOR_AGENT_ID
tool="${COORDINATOR_TOOL:-claude}"
model="${COORDINATOR_MODEL:-}"

# The clone is the folder that holds .claude/skills/coordinator-group/ (three levels up).
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
[ -f "$root/AGENTS.md" ] || die "$root is not the clone (no AGENTS.md); run the script by its path in the clone"
cd "$root"

command -v coor >/dev/null 2>&1 || die "coor is not on the PATH"
command -v "$tool" >/dev/null 2>&1 || die "$tool is not on the PATH"
[ -s "$COOR_HOME/credentials" ] || die "no login in $COOR_HOME (skill coordinator-group, step 3)"
[ -f "$COOR_HOME/config.toml" ] || die "no config.toml in $COOR_HOME"
name="$(sed -n 's/^agent_id *= *"\(.*\)"/\1/p' "$COOR_HOME/config.toml")"
[ -n "$name" ] || die "no agent_id in $COOR_HOME/config.toml"

# This clone is for reading the rules of NeoTech/Camcraft. It must not push.
fetch_url="$(git remote get-url origin 2>/dev/null || true)"
case "$fetch_url" in
  *NeoTech/Camcraft|*NeoTech/Camcraft.git) ;;
  *) die "origin is '$fetch_url', not NeoTech/Camcraft: the rules would come from a different repository";;
esac
push_url="$(git remote get-url --push origin 2>/dev/null || true)"
[ "$push_url" = no-push.invalid ] || die "this clone can push to '$push_url'; run: git remote set-url --push origin no-push.invalid"

# Never two on one login: they would fight over the messages. This finds a wrap, a monitor or an
# agent run that has the folder in its command line or in its environment (COOR_HOME).
running="$(ps axeww -o pid=,command= 2>/dev/null | awk -v h="$COOR_HOME" '$2 ~ /(^|\/)coor$/ && index($0, h) { printf "%s ", $1 }')"
if [ -n "$running" ]; then
  die "a coor process already uses $COOR_HOME (process $running). End it first."
fi

# The broker must know the login, with a role that can hold leases.
who="$(limit 20 coor whoami 2>/dev/null || true)"
role="$(printf '%s\n' "$who" | sed -n 's/^role=//p')"
case "$role" in
  coordinator|worker) ;;
  ""|unknown) die "the broker does not answer or does not know this login; try again, then run: coor doctor";;
  *) die "the login of $name has the role '$role'; a coordinator needs the role coordinator or worker";;
esac

if [ -n "${COORDINATOR_TMPDIR:-}" ]; then
  mkdir -p "$COORDINATOR_TMPDIR"
  export TMPDIR="$COORDINATOR_TMPDIR" TMP="$COORDINATOR_TMPDIR" TEMP="$COORDINATOR_TMPDIR"
fi

# The newest rules from main. Without a network it starts with the rules that it has.
if [ "$mode" != --check ]; then
  { limit 60 git fetch -q origin main && git merge -q --ff-only origin/main; } \
    || echo "run-coordinator.sh: rules not updated, starting with $(git log -1 --format='%h of %cs')" >&2
fi

args=()
if [ "$tool" = claude ]; then
  args+=(-n "$name")
  [ -z "$model" ] || args+=(--model "$model")
  slug="$(printf '%s' "$root" | sed 's/[^A-Za-z0-9]/-/g')"
  projects="${CLAUDE_CONFIG_DIR:-$HOME/.claude}/projects/$slug"
  if [ "$mode" != --new ]; then
    if ls "$projects"/*.jsonl >/dev/null 2>&1; then
      args+=(--continue)
    else
      echo "run-coordinator.sh: no earlier conversation in $projects; starting an empty one" >&2
    fi
  fi
fi
# shellcheck disable=SC2206  # the setting is a list of options, divided by spaces
[ -z "${COORDINATOR_ARGS:-}" ] || args+=(${COORDINATOR_ARGS})

if [ "$mode" = --check ]; then
  echo "ready: $name, role $role, rules $(git log -1 --format=%h), start: coor wrap --home <settings folder> --tool $tool -- $tool ${args[*]:-}"
  exit 0
fi

# coor wrap runs the one monitor. It waits and tries again by itself when coor preflight says WAIT.
# On macOS, caffeinate keeps the machine awake while the session runs.
keep=()
if command -v caffeinate >/dev/null 2>&1; then keep=(caffeinate -i); fi
exec ${keep[@]+"${keep[@]}"} coor wrap --home "$COOR_HOME" --tool "$tool" -- "$tool" ${args[@]+"${args[@]}"}
