# Release - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Commits and Releases

Format ([Conventional Commits](https://github.com/qoomon/conventional-commits)):
`<type>(<optional scope>): <subject>`. Types: `feat`, `fix`, `perf`,
`refactor`, `test`, `docs`, `build`, `ci`, `chore`. A breaking change says
so: `feat!:` / `fix!:` or a `BREAKING CHANGE:` footer (an incompatible
project-file or post-output change, a removed parameter or command). The
body of the fixing commit ends with `Fixes #N`.

**Versioning is semantic: MAJOR.MINOR.PATCH, derived from the commits.** A
cut takes the highest bump of the commits of its range (**Cut range**).

| Commits of the range | Bump |
|---|---|
| a breaking change | MAJOR (while the major is 0: MINOR, and the release notes say "breaking" first) |
| a `feat` | MINOR |
| only `fix` / `perf` / `refactor` | no cut: ships in the next minor |
| only `docs` / `test` / `ci` / `build` / `chore` | no release |

**When to cut: only MAJOR and MINOR.** There are no patch cuts. A fix
merges to `main` when it is reviewed and gated, and ships in the next minor
or major release (a cut fix also ships in the cut that copies it, **Cut
fix**). Cut when merged `feat` work or breaking changes wait to
ship, not on a calendar. `release.yml` orchestrates the `build-*.yml` artifact workflows
(`build-linux.yml`, `build-macos.yml`, `build-windows.yml`, `build-aur.yml`,
`build-snap.yml`, `build-flatpak.yml`, `build-wasm.yml`, `build-site.yml`)
and publishes on `vX.Y.0` tags only. Each `build-*.yml` workflow can also
run alone by `workflow_dispatch` with `ref` and `runner` inputs.

**Fixes are tested in the background.** `post-merge.yml` runs the batch
tier on each push to `main`. A red run opens or updates the issue `main is
red (post-merge gate)`: `P2`, or `P1` when a wrong-output suite fails. The
next green run closes it. A red result does not revert the merge; the issue
is worked in the normal order. The main session does not start a gate for a
merge that the workflow covers. If the runner is down, the `gate` skill has
the local fallback: one batch gate for each merge batch, by a gate-runner
subagent, and the session does not wait for it, except under **Post-merge
hold**.

**Runner stops** (#3303). A runner stall is not a red main. The gate's
watchdog kills a step that writes no output for 15 minutes
(`CAMCRAFT_GATE_STALL_MIN`) and gives it a `STALL` row that names the step.
The step "Batch gate tier" stops at 75 minutes. Such a run opens no
`main is red` issue.
- A post-merge run with a `STALL` row or a step timeout, and no `FAIL`
  row: log it on #3303 (run, commit, runner, step) and re-run it one time.
- A second `STALL` of the same step at the same commit is a red main, not
  a runner stop: a commit that deadlocks a test stalls on each run. File it
  as a red main. Do not re-run it again.
- A gate job with no output at 50 minutes is a runner stop: log it on
  #3303. For a post-merge run, **Post-merge cancel** applies: ask the
  maintainer. For each other run, cancel only that run.
- A run that fails with no `FAIL` row and no `STALL` row is re-run one
  time.
- **Runner fault re-run** (#5369). A runner fault is proven when the log
  of the run shows a fault of the runner and no `FAIL` row of a test. The
  examples are a relative `CARGO_HOME`, a missing `cargo clippy` or
  `rustfmt`, and a git dependency that does not resolve.
  - Then the one re-run of the rules above runs on a different runner
    that passed the runner check (`runners` skill). The `runners` skill
    has the steps. The faulty runner gets the label `camcraft-post-merge`
    again only after it passes the check.
  - The re-run does not lift the **Red main hold**. A `main is red` issue
    that the run opened stays open, and the hold stays, until a post-merge
    run of that commit or of a later head of `main` is green.
  - Log the fault and the re-run on #3303 (run, commit, runner, fault).

**A cut goes split -> gate -> tag -> merge back** (#5684). A cut is a point
in time: `main` continues while the cut runs on its own branch. The
`release-cut` skill has the procedure. Its rules:

- **The cut list.** A cut does not clear all `P1` and `P2` issues. Before a
  cut starts, the maintainer decides which open issues and PRs the cut
  includes. That list is the cut list. If open issues or PRs carry the
  label `cut-list` (only a `cut-list` label set by the maintainer counts),
  those items are the cut list and the cut starts with no dialog. Otherwise,
  the agent proposes it one time, in the question dialog: each open `P1` and
  `P2` and each open breaking PR, with "in" or "out" recommended. The
  maintainer's answer is the list.
- **The cut line.** When the list is set, it is closed. Nothing is added to
  it: not a new `P1`, not a defect that a review of a listed PR finds in
  other code, not a PR that got `clean-head` or `merge-ready` later. Only the maintainer
  adds an item, in his own words.
  - An agent does not hold, delay or restart a cut for an item that is not
    on the list. An agent does not ask to add one. It files the issue, tells
    the maintainer in one line if it is a `P1`, and continues.
  - Each open `P1` or `P2` that is not on the list goes under "Known
    issues" in the release notes. Its fix ships in the next minor.
  - A listed item that is not ready when the others are merged is the
    maintainer's decision: wait for it, or remove it from the list. The
    agent asks one time.
  - Two things are always in a cut and need no list entry: a fix for a split
    point that does not build or whose gate is red, and a fix for a failure
    of the cut's own release gate.
- **Split point.** A cut names one commit of `main`: the split point. The
  branch `release/vX.Y.0` starts at that commit. Each listed PR that the cut
  waits for merged before it.
  - A PR that merges after the split ships in the next minor, unless it is a
    cut fix.
  - A breaking PR does not wait for a cut (**When PRs merge**).
  - The release branch gets two kinds of commits only: the release commits
    (decisions, release notes, changelog rows, the contributor manifest,
    snapshot goldens, the version bump) and the copies of cut fixes. Before
    the tag, no agent merges `main` or a different branch into it. It is
    never rebased and never force-pushed.
- **No cut freeze.** A cut holds no merge to `main`, no review, no worker,
  no post-merge run and no PR test run. No agent sends a `FREEZE`, sets the
  manual hold of the queue or skips a run because a cut runs. A red `main`
  holds `main` only (**Red main hold**). A red cut gate holds the cut only.
  Each other rule of a merge on `main` stays.
- **Cut fix: main first, then copy.** A fix that the cut needs is reviewed
  and merged to `main` under the rules of each merge on `main`. Then it is
  copied to the release branch with `git cherry-pick -x` (a merge commit:
  `git cherry-pick -x -m 1 <merge sha>`) and a plain push. The gate runs
  again on the new tip.
  - A copy that needs a hand edit keeps its `-x` line. A comment on the
    release PR names the hunk, and the review of the release PR reads it.
  - A fix that cannot merge to `main` first (for example, `main` no longer
    has the code) is the maintainer's decision. The agent asks one time.
- **Re-cut only for a fix.** The gated commit changes only when a PR is
  required to correct an error of the cut: a cut fix, or a correction of a
  release commit in the release PR. A runner fault or an unreliable test is
  a new gate run of the same commit. An unreliable test gets an issue.
- The release tier runs on the cut runner (`cut.yml` stage `gate`), or across
  the `camcraft-cut` / `camcraft-post-merge` lanes of `CUT_GATE_RUNNERS` when
  set (`docs/process/testing.md` **The cut runner**).
- **Local full rerun** (#2569). After a red cut gate, the author runs the
  red steps in full, locally, in release mode: `cargo xtask gate release
  --failed gate-logs/<run>` (the logs of the red run), or `--only "<step>"`.
  They must pass before the cut gate starts again. A local run never
  replaces the cut gate.
- **Tested branch tip.** The tag `vX.Y.0` is on the gated tip of the release
  branch. The tagged tree is exactly the gated tree. A push to the branch
  after the green gate needs a new gate run.
  - A second tag, `split/vX.Y.0`, marks the split point. Its name does not
    match the tag filter of `release.yml`, thus it starts no build.
  - `cut.yml` stage `tag` makes the two tags. It does not read the head of
    `main`. It refuses a release branch that is not at the gated tip, a
    merge commit after the split point, and a commit there that is neither
    a release commit nor a copy of a commit of `main`
    (`.github/scripts/cut-branch-check.sh`). It also refuses when no open PR
    of the release branch into `main` has the gated tip as its head, and when
    that PR has no counted clean review of the gated tip from a collaborator
    (`.github/scripts/cut-review-check.sh`). It reads the marker, the
    account, the verdict and the `Agent:` line of that review, not its
    evidence rows. It refuses too when a record of a collaborator on the
    gated tip is a change request, also when a later record of that tip is
    clean (**An open change request wins**).
- **The release PR.** The PR of `release/vX.Y.0` to `main` gets its counted
  review of the gated tip before the tag stage starts. From its opening to
  the tag it has `held-for-merge`, with a comment "until the tag vX.Y.0".
  No agent merges it before the tag.
  - `main` moves, thus the PR can conflict before the tag. That is normal.
    No agent refreshes it before the tag: **Own blocked PRs first** and
    **Take over** do not apply to it then. Its review covers the gated tip
    also when the PR conflicts.
- **Merge back.** After the tag, the release branch goes back to `main`
  through the release PR, with a merge commit, under the rules of each merge
  on `main`. The next cut does not start before this merge.
  - For a conflict, the release branch takes `git merge origin/main` (never
    a rebase). The tags stay where they are.
  - The merge back drops no file of `docs/decisions/` that `main` added or
    changed after the split point. In a conflict of such a file, keep the
    file of `main`. The next cut gathers it.
- **Cut range.** The release notes and the changelog rows of a cut cover the
  previous tag to the split point, plus the cut fixes. A commit that the
  previous cut copied (its `-x` line is between the previous split point and
  the previous tag) is not listed again.
- Cuts and tags stay with the maintainer. While the coordinator group is
  on, the council stands in for him, with all votes (**Council stands
  in**).

**Every cut tag is published.** A cut is not complete until its tag is on
GitHub, `release.yml` (through its `build-*.yml` workflows) has attached the
artifacts to a GitHub release, and the release branch is back on `main`
(**Merge back**). A tag that is only local
is an incomplete cut. Never move or push again an existing tag. A fix after
the tag merges to `main` and ships in the next minor. At the cut, comment
`shipped in vX.Y.Z` on each issue that a PR of the cut range closed.
