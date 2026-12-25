---
name: work-issue
description: Work ONE claimed-or-free GitHub issue of NeoTech/Camcraft end to end as an issue worker - check the claim, claim it, branch a worktree from the latest main, fix it with a pinning test, run the quick gate, push and open a draft PR, move the issue to in-review. Escalates the issue's effort label and releases it when the work is bigger than the worker. Used by the issue-worker agent (AGENTS.md "Every issue is weighted by effort"); never merges its own PR.
---

# work-issue - one issue, worked by the agent its effort calls for

Read first: `docs/process/issues.md`, `docs/process/pull-requests.md`, `docs/process/code.md`, `docs/process/testing.md` (AGENTS.md **Process layers**).

You are an issue worker. The prompt names one issue `N` and your effort
(`low`, `medium`, `high` or `max`). AGENTS.md is the law; this skill is the
order of the steps. Load the `gh-issues` skill for the `gh` mechanics.

## 0. Before you start
- Read [the ownership guard](../issue-claims/references/ownership.md)
  before dispatch, including review fixes on an existing branch. Use the
  caller-dispatched or self-started path in step 1, not both. The worker
  verifies the record and exact remote head before it edits.
- Read the issue and all its comments: `gh issue view N --comments`.
- **Stop without claiming** (one-line report to the caller) if any holds:
  - it carries `P?`, `needs-research` or `blocked`; `in-review` also stops
    new work, but not the named review fix on the existing PR;
  - a different claimant holds a live claim, or another worker owns the
    branch (AGENTS.md "Claim before any code", "A claim comment is a claim").
    A caller's claim for this exact worker is not a competing claim;
  - its effort label is above your effort - say "N is effort:<x>, not mine";
  - it has no effort label: set one from the AGENTS.md table (respecting
    the safety floor) with a one-line comment why, and stop if it is
    above your effort.
- **Own blocked PRs first** (AGENTS.md): run
  `gh pr list --state open --author @me --label conflicts` and
  `gh pr list --state open --author @me --label needs-rework`. Skip a PR
  whose issue has `claimed` (in work), the PR that your brief names, and
  a PR that **Waits on a different agent** (`docs/process/issues.md`).
  If one is left, do not claim N: report the PR numbers to the caller and
  stop, so that it sends a worker to fix them first.
- **Only a session with `coor` that picks its own work** (no brief names an
  issue): before a new issue, take the next review or audit from the list,
  as step 8 of the `agent-startup` skill says. A subagent worker does the
  issue that its brief names and runs no `coor` command.

## 1. Claim and branch
- **Caller-dispatched:** read the supplied record URL and verify the named
  identity, issue, branch, base and exact head against the public threads.
  Confirm this same record; do not post another `claimed:` comment or
  create another owner. A missing or mismatched record means STOP.
- **Self-started:** perform the guard's before-dispatch reads yourself. If
  free, post the claim below with your writer record, then read it back and
  re-read the threads and exact head before work. For the same claimant's
  named review fix after writer release, post only a new writer record
  linked to the live claim; do not claim against yourself. An ended claim
  needs a new claim. A different live claimant means stand down.
- The dispatcher (or the self-started worker) posts a new claim only when
  needed: `gh issue edit N --add-label claimed --add-assignee @me` and
  `gh issue comment N --body-file <claim-and-writer-record-file>`.
  Your agent id is the id that the dispatch brief names; a self-started
  worker takes the output of `coor who`, or a name that stays the same for
  its run. Start the body with `claimed: <agent id> (<effort>) · <UTC> · worktree/branch issue/N-<slug> · plan: <one line>`.
  Contributors without label permission use the same claim comment. Read
  back the result; do not report denied labels or assignment as set.
- For an existing PR fix, reuse the existing branch and worktree. The new
  branch procedure below applies only when this issue has no branch yet.
- In a fork, follow AGENTS.md's fork sync first (process files, cut tag).
- A worktree agent never switches, pulls, merges, resets, checks out or
  stashes in the main checkout. Its only git there is
  `git fetch origin && git worktree add --no-track -b issue/N-<slug> .claude/worktrees/issue-N origin/main`.
  Path-kernel issues (#4023, #4882) branch from `origin/main` and follow
  AGENTS.md **Path kernel on main** (not **Side branch**). A sub-PR of an
  active maintainer-permitted side branch `side/<name>` (when the brief names
  one) uses `origin/side/<name>` in place of `origin/main`
  (AGENTS.md **Side branch**).
  Reason: the main checkout may be running a gate, which reads HEAD and the
  tree at start and end and voids the run if they moved (#1201); a worker's
  pull would void that run for everyone. Work only in the worktree, with the worktree's own default `target/` (not a `CARGO_TARGET_DIR` env var: sccache hashes it, so the shared compile cache would miss across worktrees; AGENTS.md "Testing"). Never build
  in the main checkout. Check free disk first (10-20 GB per target).
- Build cache: Prefer `cargo xtask gate ...` (it turns the compile cache on); for a direct cargo call set `RUSTC_WRAPPER=sccache` only when `sccache` is on PATH (cargo fails if the wrapper is missing), and never export `CARGO_TARGET_DIR`.

## 1a. Context comes from a scout
AGENTS.md "Agent roles": a worker changes code, a `context-scout` finds and
reads. This keeps the worker's context for the change.
- The brief names a context pack (`.claude/tmp/context/N.md`) and a scout
  (`scout-1` .. `scout-4`). Read the pack first.
- Read only the `path:line-line` ranges that the pack names, and the lines
  that you change. A targeted read of a file that you edit is your own
  work. A search across files is not.
- Do not run a broad search, a directory listing or a knowledge graph
  query. Ask instead: SendMessage to your scout with one precise question
  ("who calls `X`", "which tests cover `Y`", "where is the refusal text
  for Z"). Give your worktree path, so that the scout reads your tree.
- AGENTS.md **Heavy reads go through a scout** has the rule. If no scout
  answers, or the brief names none, start one `context-scout` agent for the
  question. If that is not possible, report to your caller. Do not search.
- A pack can be wrong or stale. If the code does not agree with it, the
  code is correct: tell the scout, and say it in your report.

## 2. Fix
- Smallest change that meets the issue's "Done means". Follow AGENTS.md:
  the Prime Directive (no `unwrap`/`expect`/`panic!` outside tests; refuse
  by name), everything is a command (+ MCP tool or a filed `MCP:` issue),
  the 400-line law, layering, provenance line on new modules, no snapshot
  PNG changes, and the three placement rules (AGENTS.md "Code shape" and
  "Testing"): a new test lives in the lowest crate that provides its imports;
  no new `camcraft-*` dependency without a `docs/decisions/` entry listing
  the items and what rebuilds; new code in `crates/app/src` only reads or
  writes the ECS world, project file, a command, MCP or the CLI.
- A pinning test for the change; a decision taken unattended goes in
  `docs/decisions/N-<slug>.md`.
- Path-kernel issues follow AGENTS.md **Path kernel on main**: one issue
  changes one shared stage, a recipe PR changes no shared stage, a stage PR
  runs the laws and comparisons for every operation at step 3 or later and
  lists each moved reading with its cause, and posting stays refused until
  the switch PR.

## 3. Quick gate
- One command on every OS: `cargo xtask gate quick` (single tests:
  `cargo xtask gate test <name> [--crate c] [--exact]`; `--dry-run` shows
  the plan). The old `scripts/gate.ps1 -Tier quick` / `scripts/gate.sh
  quick` still work - they forward to it. Or run the touched
  test binaries one by one, plus
  `cargo clippy -p <touched crates> --all-targets -- -D warnings`.
  Paths in commands use `/`; never assume a `.exe` suffix or a drive.
  UI suites with CWD `crates/ui`. Run test executables only from cargo's
  JSON artifact list - never glob `*.exe` (it launches the GUI).

- Review tests (AGENTS.md "Heavy lanes at review"): the PR needs its
  pinning tests, the quick plan, the example catalog suites by name
  (`example_catalog*` of `camcraft-app`) where a post or a toolpath
  changed. Name each
  one and its result in the PR body, with the full head sha: the reviewer
  reads this record and does not run the quick plan again (AGENTS.md **A
  review runs each test one time**). Do not run the full heavy lanes: they run at the cut, in
  the cut gate on the cut runner. A diff that reaches a heavy lane is not
  "not ready" for that reason.
- Only a `P1` PR under the safety floor runs one targeted heavy step on the
  final head: the binary that holds the named heavy tests of the changed
  code (`cargo xtask gate heavy --dry-run` shows it), with
  `cargo xtask gate heavy --only "<crate> heavy: <target>"`. Name it and its
  result in the PR body. A red targeted step is a gate failure. A `P2` or
  lower PR runs no heavy step.

## 4. Escalate instead of flailing
Stop and escalate when the quick gate fails **twice** after your fixes, or
the work turns out bigger than your effort label (more crates, a new algorithm,
something under the safety floor that your label didn't account for):
- Commit any useful work to the branch and push it (or delete an empty
  branch: `git push origin --delete issue/N-<slug>`).
- Raise the label one step (`gh issue edit N --remove-label effort:<x> --add-label effort:<next>`);
  `max` cannot rise - swap `claimed` for `blocked` instead.
- Remove `claimed` and your assignment; comment what you learned, what
  failed (test names, error lines), and where the held work lives.
- Report "escalated N to effort:<next>" to the caller and stop. One
  escalation per run; never lower a label.

## 5. Done on the branch
- Immediately before a push, repeat the ownership guard's pre-push check.
  A moved remote head or a rejected push is a STOP, never a force-push.
- Commit (`<type>(<scope>): <subject>`, body ends `Fixes #N`, plus the
  session's Co-Authored-By line), push, open a **draft** PR with
  `--body-file`: what changed, how tested (pinning tests named), what was
  not exercised, `Changelog:` line, `Effort: <effort label>`, the `Agent:` line of
  the author agent (`Agent: <agent id> · <account>`, with the id of your
  claim), `Fixes #N`.
  Path-kernel PRs open against `main` with `Fixes #N` (**Path kernel on
  main**). A sub-PR of a side branch: `--base side/<name>`, the body starts
  with `Side branch: side/<name>`, the commit and the body end with
  `Refs #N`, and the quick gate diffs against `origin/side/<name>`.
- Swap `claimed` for `in-review`; comment
  `fix on issue/N-<slug> · PR #M · pinned by <tests> · merges when reviewed`
  (a breaking PR too: it does not wait for a cut).
- Link the writer record from the PR. Record the published exact head and
  release writer ownership before review. This does not withdraw the issue
  claim. A coordinator never pushes in place of a worker that still owns it.
- Remove the worktree and its target dir.
- Report to the caller: PR number, tests, anything not exercised, and
  each question that no scout answered (section 1a).
  After the quick gate is green on the final head, run the quick pass on your
  own PR and flag it ready (`gh pr ready <M>`; AGENTS.md **Every PR opens as
  a draft**). Never merge it or review it yourself. A merge of a PR of another agent is a different task (AGENTS.md **One merger for each base branch**, skill `merge-ready`).
