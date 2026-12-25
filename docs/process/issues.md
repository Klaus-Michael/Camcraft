# Issues - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Issue Law - work is tracked as GitHub issues

The work list is the open GitHub issues of the repository, read and written
with `gh`. The old `ROADMAP.md` and `DONE.md` at the repository root are retired; read them only for history
(`git show v0.14.0:ROADMAP.md`, `git show v0.8.1:DONE.md`). The roadmap of
areas is `docs/roadmap/roadmap.toml` (**Roadmap place**). Decisions go to
`docs/decisions/`. Shipped changes go to `CHANGELOG.md` at the cut.

- **Use the gh-issues skill.** Load it before any work that reads or changes
  an issue. Tell a subagent that does issue work to load it too.
- **Pick.** List the open issues without `claimed`, `blocked`, `in-review`,
  `needs-research` and `P?`:
  `gh issue list --state open --search "-label:claimed -label:blocked -label:in-review -label:needs-research -label:\"P?\""`.
  Remove each issue that has a live claim comment (**A claim comment is a
  claim**). Then sort the rest in this order:
  1. Any open `P1` or `P2` issue, of any area. Safety defects and a broken main come first.
  2. The issues of the active roadmap area, in milestone order, then in list order of `docs/roadmap/roadmap.toml`.
  3. An issue that is not on the roadmap yet: lowest priority number first, then the oldest. At the same number, a bug that a user reported comes before owed work. It comes after the active area.

  A worker with no free issue in the active area takes an in-review merge or the fix of a blocked PR of any area. Then it takes milestone 1 of the next area. The next area starts only when `docs/roadmap/roadmap.toml` shows it as `active` (the 80 percent rule).
- **Priorities: `P1`..`P9`, lower is picked first.**

  | Label | Means |
  |---|---|
  | `P1` | Unsafe or wrong output: a gouge or collision that passes, wrong posted G-code, a crash, data loss |
  | `P2` | Main is broken, or the last release has a regression with no workaround: main does not build, a gate on main is red, the app cannot open a project that it saved |
  | `P3` | Wrong behaviour that a user finds, with a workaround: a legal program refused, a misleading message, a dialog that cannot do what it says |
  | `P4` | Work that the maintainer asked for, for the next cut |
  | `P5` | The agent surface and the tooling follow what shipped: an MCP tool or skill row for a shipped command, a gate or process fix that blocks contributors |
  | `P6` | Accepted enhancements, not scheduled |
  | `P7` | Owed polish and small fixes: wording, layout, a missing test, a refusal that could say more |
  | `P8` | Larger ideas that need design or research before code |
  | `P9` | Someday: not picked while other work is free |

  - `P1`-`P3` are for defects only. "Wanted" is never a reason for them.
  - For a defect reachable only behind a path-kernel operation setting, with
    posting held (**Path kernel on main**): set `P3` if it blocks the switch
    of its operation, else `P7` (never `P1` or `P2`). A defect that changes the
    default output keeps the priority table above. A red test on `main` is
    still a red main (**Red main hold**).
  - A priority does not hold a release cut. The maintainer names what a cut
    includes (**The cut list**, "Commits and Releases"). An open `P1` or
    `P2` that is not on the list goes under "Known issues". A `P3` is worked
    before planned work.
  - Set `P4` only where the maintainer asked for the work in his own words.
    The issue quotes those words.
  - A follow-up found during work or review is `P7`, unless it is a defect.
    A defect is `P1`-`P3` by the table.
  - An agent that files an issue sets exactly one of `P1`..`P9`.
  - An issue without a priority is not triaged. It is not the lowest. The
    first agent that reads it for a pick sets its priority and its effort
    label before the sort. An issue without a roadmap place is not fully triaged either (**Roadmap place**).
  - If an issue has two priority labels, report it to the maintainer. Read
    it by the lower number until he decides.
- **Roadmap place.** Each issue gets a roadmap place when it is triaged.
  - The triager sets the `area:*` label. The label decides the roadmap area:
    - An `area:2d` issue about sheet, nesting or EDM goes to `sheet-edm`. Any other `area:2d` issue goes to `pathkernel-2d`.
    - An `area:post` issue for a control that has no post yet goes to `machine-breadth`. Any other `area:post` issue goes to `post-core`.
    - `area:ui` and `area:geometry` issues go to `workflow-ui`.
    - `area:3d` goes to `3d-milling`, `area:sim` to `sim-verify`, `area:mcp` to `mcp-agents`, `area:build` to `release-process`. `area:turning` goes to `turning` and `area:multiaxis` to `multiaxis`. The `labels` key of each area in `docs/roadmap/roadmap.toml` is the list.
  - The triager adds the issue number to one milestone of that area, or to its parked list, in `docs/roadmap/roadmap.toml`. Each area has milestones in the order of its work. Choose the one that fits the issue:
    - `S` (unsafe or wrong output): the milestone for safety defects.
    - User-blocking: the milestone for defects that stop a normal job.
    - Quality: the milestone for quality and convenience.
    - Path-kernel work: the kernel milestone of the area.
  - No new label is needed. The roadmap file carries the milestone.
  - The triager opens a `docs:` pull request that touches only `docs/roadmap/`. Any agent can open it. One counted review merges it. One pull request can place a batch of new issues.
  - Until that pull request merges, the issue is not on the roadmap. It keeps its priority label and is picked as an issue that is not on the roadmap.
  - The coordinator keeps the file current. It records status changes, closes and moves.
  - A move of an issue between areas, a change of the area order or a change of the 80 percent rule is the maintainer's decision. An agent sends one `ASK:` to the maintainer session (**ASK, one time, without a stop**).
  - An issue that is not on the roadmap is "not triaged", like an issue without a priority.
- **`P?` is paused, not prioritised.** The maintainer holds a `P?` issue
  (with the coordinator group on: **Council stands in**). No
  agent picks it, claims it, researches it, files sub-issues for it, or
  changes its labels. Agents can read it, link it, and comment facts on it.
  `P?` is used instead of a `P1`..`P9` label, never with one: report an issue
  that has the two. An agent never sets `P?` on a new issue.
- **Two lanes, two issues each.** Each host has its own two lanes. At most
  four issues are in work on one host: two in the bug lane and two in the
  enhancement lane. The host label is that of the limit on local builds
  ("Agent roles"). An issue uses a slot of the host of its claimant. This
  rule does not change the limit on local builds. An issue with
  `enhancement` and without `bug` is in the enhancement lane. All other
  issues are in the bug lane. An issue holds its slot from the claim until
  its PR is open. A review fix later uses the same issue and no new slot.
  The bug lane uses the Pick order. The enhancement lane order is: issues
  filed by a user (no `source:agent`) first, then the lower number, then the
  oldest. Fill a free slot immediately. Each slot has its own worktree and
  branch. Check the free disk space first: one `target/` is 10-20 GB.
  - **Kit migration lane** (#5975; maintainer's decision on #681,
    2026-12-06). A time-bound exception to the enhancement lane. A citation
    of **Two lanes, two issues each** includes this sub-rule.
    - Scope: the issues #5952-#5965 of the umbrella #4245 (SolidCraft kit
      migration) only. No other issue uses this lane.
    - The agents of the account `qsmits` can have at most 6 of these issues
      in work at one time. These issues do not use the two enhancement
      slots of the host.
    - The other limits do not change: each agent takes no work above the
      capacity that it declared (skill `self-assess-compute`), the limit on
      local builds of the host stays, and the review slots and the counted
      reviews of each PR stay.
    - Merge order: each migration PR that must merge after a different
      migration PR has the line `Merge after #N` in its body. A child never
      merges before its parent. A child that changes code of the parent
      stacks (**Overlapping issues stack**).
    - While the migration runs, no other enhancement work starts.
- **Start from the latest main, on a branch of its own.** One issue, one
  branch, `issue/N-<slug>`. No commit for an issue goes to `main`.
  - Main session: `git fetch origin && git switch main && git pull --ff-only
    origin main`, then `git switch -c issue/N-<slug>`.
  - Worktree agent: `git fetch origin && git worktree add --no-track -b
    issue/N-<slug> .claude/worktrees/issue-N origin/main`.
  - Worktrees are in the gitignored `.claude/worktrees/`, never outside the
    repository. Remove a worktree when its PR is pushed.
  - A sub-PR of a side branch starts from that branch (**Side branch**).

- **A fork syncs from upstream at each cut tag, not continuously.** Its
  process files are the exception: they sync at the start of each session.
  The `fork-sync` skill has the procedure. A repository with an `upstream`
  remote is a fork.

- **Process changes bump `PROCESS_VERSION` and are announced.**
  - A PR that changes a process file does not change
    `.claude/PROCESS_VERSION`. Its body has the line `Process change: yes`.
  - The reviewer requests a change if that line is missing, or if the PR
    edits `PROCESS_VERSION`.
  - A merge of `main` into a side branch inherits the process files,
    dependency changes (`Cargo.toml`, `Cargo.lock`, `vendor/`), `build.rs`,
    `.github/`, `scripts/`, `.cargo/` and `xtask/` changes of `main`. A file
    that is identical to the merged commit of `main` (the merge's `main`
    parent `<P>`, not the moving `origin/main`) is not an edit: it needs no
    `Process change: yes` and no `Loosened rules:`, it does not break the
    `PROCESS_VERSION` ban, and it does not by itself make the PR "read, not
    built" or `needs-maintainer`. This holds only if `<P>` is a commit of
    `main`: `git merge-base --is-ancestor <P> origin/main` exits 0. The
    reviewer names `<P>` and this check in its table. If the check fails,
    no file of the merge is exempt. The reviewer checks that each file is
    identical and reviews the hand-resolved delta of the merge and every
    follow-up commit on the sync PR.
  - The exemption changes the "read, not built" and `needs-maintainer` text
    of `docs/process/pull-requests.md` (`needs-maintainer`), of
    `docs/process/review.md` (**Outside PRs are reviewed with
    `/review-prs`**) and of `.claude/agents/PR-reviewer.md` (step 2 and Hard
    rules). The merge decision of `docs/process/merge.md` (high risk: new
    dependency, `build.rs`, scripts, `.github/`) does not change: a sync PR
    whose diff against its base shows such a file is still merged by the
    maintainer by hand.
  - A process PR that removes or loosens a rule of this file, or makes a
    check of an agent file, a skill or `xtask/` weaker, lists each such
    change under `Loosened rules:` in its body. It merges only with the
    maintainer's word. The same applies to a PR that, by a change in
    `.github/`, removes or weakens a check or a hold that a rule of this
    file uses. The reviewer makes its own list from the diff and
    requests a change if the body does not have each item.
  - The merger is the one writer. After a merge batch with one or more
    process PRs, it runs `cargo xtask process-bump` once, in a worktree off
    the new `main`. It opens the one-line PR `chore(process):
    PROCESS_VERSION <n>` and merges it as the last PR of that batch
    (**Post-merge hold**). That PR is MECHANICAL: the merger reads it, and
    it needs no agent review.
  - Then the merger comments on the pinned issue #681: `PROCESS_VERSION
    <n>` · PR #M (each process PR of the batch) · what changed · what a fork
    must do · reload: each running session reloads `AGENTS.md`,
    `docs/process/`, `.claude/agents/` and `.claude/skills/`, and a fork
    runs `fork-sync`.
  - At a cut, the release notes list the versions since the previous tag in
    a "Process changes" section.
- **Overlapping issues stack.** An issue that changes code of an open PR
  branches off that PR's branch, and its PR says "stacked on #M". Before the
  parent merges, retarget the child first (`gh pr edit <child> --base main`).
  Then merge the parent. Then the child takes `git merge origin/main`, is
  gated again and merges. Never merge the parent first: `--delete-branch`
  deletes the child's base branch and GitHub closes the child PR. An overlap
  that cannot stack waits for the parent to merge.
- **Side branch** (#4023, #4042). A side branch `side/<name>` collects the
  sub-PRs of one large change. Then one PR takes it to `main`. Only the
  maintainer permits a side branch. **Side branch** does not apply to
  path-kernel work (#4882, `RECOMMENDED.md` `## #4882`): new path-kernel
  issues and PRs go directly to `main` under **Path kernel on main**.
  `side/path-kernel` retires after its final merge PR to `main` and takes no
  new sub-PRs. Its earlier plan is in `RECOMMENDED.md` under `## #4024 - Path
  kernel K0`.
  - The branch is protected against a force-push and a deletion. It is
    never rebased. Each change goes to it through a sub-PR.
  - A sub-PR has one issue. Its worktree is made from `origin/side/<name>`,
    on a branch `issue/N-<slug>`. It opens as a draft with `--base
    side/<name>`.
  - The body of a sub-PR starts with `Side branch: side/<name>`. It ends
    with `Refs #N`, not `Fixes #N`: a merge into a side branch closes no
    issue.
  - A sub-PR gets the quick pass and the counted review as each other
    PR. It merges with a merge commit when its review is clean.
    `--delete-branch` deletes only the sub-PR's own branch.
  - The issue of a merged sub-PR keeps `in-review` until the switch PR of
    its kind merges, or until the issue's own work is complete on `main`.
    The merger comments `merged to side/<name> in PR #M; closes
    at the switch of its kind` on the issue.
  - `main` is merged into the side branch with `git merge`, through a sync
    PR into the side branch. Never rebase, never force-push. Do this after
    each merge batch on `main` that touches the code of the side branch,
    and at least each week. If the two sides changed the same logic, the
    sync stops and the maintainer decides (`resolve-conflicts` skill).
  - The gates are local: `post-merge.yml` covers `main` only. Each sub-PR
    runs its pinning tests, the quick gate of its diff against
    `origin/side/<name>`, the example catalog suites and the light lane.
    The head of the side branch gets one local batch gate after each sync,
    inside the build limit. A red batch is fixed on the side branch before
    the next sub-PR merges.
  - The lane and in-flight limits count a sub-PR as each other PR.
  - One PR takes `side/<name>` to `main`. It can come before the
    switches. It uses `Refs #N`, not `Fixes #N`. An issue closes with the
    switch PR of its kind or with its own work. The PR merges without
    `--delete-branch`. The maintainer's word for that PR says who merges
    it. For `side/path-kernel` it is the coordinator session (his answer
    of 2026-11-27). It merges when an independent review is clean on the
    head, and the batch gate, the heavy `motion` and `app` tests and the
    example catalog suites are green.
- **Path kernel on main** (#4882, `RECOMMENDED.md` `## #4882`). Path-kernel
  work lands on `main` through ordinary PRs (`issue/N-<slug>` off
  `origin/main`). **Side branch** does not apply to path-kernel work.
  - One runtime switch selects the path kernel for all operations (#4023,
    the maintainer's decision of 2026-12-22). It is off by default. The
    switch is a runtime setting, not a build option. It is the Settings
    control `DEBUGGING V2 PATHS`, and the variable `CAMCRAFT_PLANNER`, which
    overrides the control for CI and tests. No operation has a switch of its
    own. This holds until
    the first operation is ready to be on by default (step 5). Before that
    step, the maintainer decides how an operation gets its own default, and
    this rule changes first.
  - One list in the code names the operations on the switch. With the
    switch on, an operation of the list that the kernel cannot plan is
    refused by name (no silent fallback to the old planner). An operation
    that is not on the list keeps the old planner. The variable takes the
    name of a setting (`old` or `new`). An unknown setting name gives a
    warning, and the old planner runs.
  - Each path planned behind the switch is marked `"experimental"` in the
    status line and operation list; it can be shown and simulated, while
    posting is refused on app, script, CLI and MCP with the operation and
    the switch named until its switch PR.
  - Each operation keeps its own recipe file, test module, baseline files and
    known-fail markers. Shared lists (the operations on the switch, law registry) add one
    line per operation so PRs merge without conflicts.
  - Each operation moves through five steps in order:
    1. **Baseline**: record the old planner output for the example cases.
    2. **Recipe**: implement the kernel recipe behind the switch, with
       posting held.
    3. **Comparison and laws**: run the old-against-new comparison and kernel
       laws; fix each difference or record it in `docs/decisions/`.
    4. **Ready**: confirm zero open `P1`-`P3` defects for the operation.
    5. **Switched**: switch the default planner on the maintainer's word;
       remove the old planner in a later PR.
  - One issue changes one shared stage (`crates/pathkernel`, or the converter
    in `camcraft-motion`). A recipe PR changes no shared stage.
  - A PR that changes a shared stage runs the kernel laws and the comparison
    of every operation at step 3 (Comparison and laws) or later, and lists in
    its body each reading that moved (old and new) with the cause.
  - Priority behind the switch follows **Priorities: `P1`..`P9`, lower is
    picked first.**
- **Own blocked PRs first.** Before an agent claims or starts a new issue,
  it lists the open PRs of this agent (the PRs whose body has its `Agent:`
  line), and the PRs whose owner record (`Dispatcher:` line, `issue-claims` `references/ownership.md`) names the dispatcher of this agent, and whose owner agent has ended or released the record,
  that have `conflicts` or `needs-rework`. A PR of each other author agent
  stays under **Take over**. The account query is only
  a search: `gh pr list --state open --author @me --label conflicts`
  and `gh pr list --state open --author @me --label needs-rework`. It fixes
  each one, or sends a worker to fix it, before it picks a new issue. A PR
  whose issue has `claimed` is already in work and is skipped.
  - `conflicts`: merge `origin/main` into the branch (never rebase, never
    force-push), run the targeted gate and push (`resolve-conflicts`
    skill).
  - `needs-rework`: fix each review finding on the same branch with a plain
    push ("Pull Request Law").
  - The existing orders stay first: a `P1` or `P2` PR comes before other
    PRs.
  - **Waits on a different agent.** A PR does not block new work when all
    of these are true (maintainer, 2026-12-06, #681):
    - the PR waits only for the action of a different agent: a lease that
      a different agent holds, a missing review, or a parent PR that is not
      merged;
    - GitHub or `coor` records that wait (the lease holder, the review
      request or slot, the parent PR);
    - the wait started more than 30 minutes ago. The start is the UTC time
      of the record that names the wait: the `coor` lease or slot, the
      review request or the comment that asks for the review, or the PR
      body or comment that names the parent PR, as `coor` or GitHub shows
      it.

    This exception does not apply to a PR with an open change request, a
    failing gate of its own branch, or an open finding for its author. The
    agent sends one `coor` line for each PR that it skips: a line that
    names the PR and what it waits for. It does not send the line again
    for the same wait. When the wait ends, the PR comes first again.
- **Claim before any code.** Run `gh issue edit N --add-label claimed
  --add-assignee @me`, then comment `claimed: <session or agent name> · <UTC
  time> · worktree/branch <name> · plan: <one line>`. Do not work an issue
  that has `claimed`. There are two exceptions. One: the last claim comment
  is from an agent of the owner account, is more than 4 hours old, and the
  claimant made no later comment. Then comment "reclaimed from <old claimant>
  (stale)" and take the issue. Two: a contributor's claim that is withdrawn,
  released or stale (`issue-claims` skill). Never claim a `P?` issue.
- **A claim comment is a claim.** Only collaborators can set labels. Other
  persons claim an issue with a comment that starts with `claimed:` or
  `/claim`. Read the comments before you claim (`gh issue view N
  --comments`). A live claim comment by a person who is not the owner account
  means that the issue is taken, with or without the label.
  - **A claim must be live.** A contributor's claim is live while one of
    these is true: the claimant has an open PR for the issue; the claimant's
    branch for it has a commit in the last 48 hours; the claimant commented
    on the issue in the last 48 hours. If none is true, the claim is stale
    and cannot hold the issue.
  - A contributor's claim on a `P1` or `P2` issue with no branch and no PR
    after 90 minutes is taken over when the maintainer says so.
  - A claim that is withdrawn, released or stale has ended. An ended claim
    is never live again. Only a new claim line is a claim.
  - The `issue-claims` skill has the mirror, release and maintenance steps
    and the fixed comment texts.
- **Agent-opened issues say so.** Each issue that an agent opens has the
  `source:agent` label with its `P*`, `effort:*` and `area:*` labels. This
  includes a bug that the maintainer reported in chat. An issue that a human
  opens on GitHub never gets the label.
- **Every issue is weighted by effort.** Each issue has exactly one effort
  label. `P*` decides which issue is next. `effort:*` decides which agent
  works it.

  | Label | The work | Examples | Cost hint (Claude models only) |
  |---|---|---|---|
  | `effort:low` | mechanical, one file, no new logic | docs, labels, a test fixture or field fix, a string or layout change | `sonnet` |
  | `effort:medium` | one module or crate, a known pattern | a UI page change, an MCP tool for an existing command, a new machine file | `opus` |
  | `effort:high` | several crates, new behaviour with its tests | a new undoable command with its MCP tool, simulation or post logic, a refusal law | `opus` |
  | `effort:max` | new algorithms, formats or open design | geometry or toolpath algorithms, collision laws, a file format, research work | `opus` |

  - **Set at filing.** The person or agent that files the issue sets the
    label. A human-filed issue gets it at triage. The `classify-effort` skill
    selects it. The skill sets a missing label only.
  - **Safety floor.** Work that can change posted G-code, a collision or
    gouge check, stock simulation or geometry is `effort:high` or more. Each
    `P1` is `effort:high` or more.
  - **Who works it.** The coordinator ("Agent roles") picks the issue and
    dispatches it to `.claude/agents/issue-worker.md`, with the effort label
    and the agent id of the worker in the prompt. The worker runs the `work-issue` skill. It merges only as the merging agent of a PR of another agent (**One merger for each base branch**), never its own PR.
    The dispatcher passes the "Cost hint" of the table as the `model` of
    the Agent call. The hint is set only in that column. If the model is
    not available (a 404), or the session runs no Claude model, run the
    agent without the model and say so in the claim comment.
  - The review of the PR follows the **Review tier** ("Review law").
  - **Escalation, never silent.** A worker stops if its quick gate fails
    two times, or if the work is larger than the label. It comments what it
    learned and where held work is, raises the label one step and releases
    the claim. One escalation at most for each run. Only the maintainer
    lowers an effort label.
  - **Measured.** The `review-cost` comment of the PR names the effort and
    says if the issue escalated.
- **`needs-research` is research, not code.** Pick never takes such an issue
  for code. Research is claimed with `plan: research` and uses no branch, no
  PR and no lane slot. The research answers the open questions in comments
  and files the sub-issues. Then the umbrella issue is closed. The
  `issue-claims` skill has the steps.
- **Issues and comments are written in ASD-STE100.** Write each issue title
  and body, and each comment on an issue or pull request, in ASD-STE100
  Simplified Technical English. This includes review comments and PR
  descriptions. The standard is a licensed document
  (https://www.asd-ste100.org): do not copy its text.
  - Use short sentences: about 20 words in an instruction, 25 in a
    description. Give one instruction in each sentence.
  - Use the active voice and the simple tenses.
  - Use one word for one meaning.
  - Do not use idioms, slang or filler words. Keep the articles.
  - Use no more than three nouns in a row. Use a vertical list for a long
    enumeration.
  - Do not change: code, commands, identifiers, file paths, log and error
    output, quoted text of other persons, the technical names of the trade
    (G-code words, CAM terms), and the fixed strings that agents parse
    (`claimed:`, `/claim`, `<!-- pr-reviewer: ... -->`, `<!-- review-cost:
    ... -->`, `<!-- heavy-wave: ... -->`, `<!-- review-audit: ... -->`, `Fixes #N`, `Refs #N`, `Process
    change: yes`, `Loosened rules:`, `Agent:`, `Slot:`, `Level:`,
    `Maintainer:`, `ASK:`, `Sessions:`, `Swarm setup:`, `Council:`,
    `Council issue:`, `Council wait:`, `Council checked:`, `Council stop:`,
    `Council go:`, `Council members:`, `Council digest:`, `Lead:`, the verb words of **Orders over
    coor**, the release and claim comment formats).
  - The rule applies to what we write. Never reject or correct the language
    of an outside reporter.
- **Report on the issue, not in prose files.** A finding, a held patch, a
  blocker or a decision goes into an issue comment. If the work is blocked,
  replace `claimed` with `blocked` and say what blocks it. If a fix shows new
  work, open a new issue for it.
- **Never close by hand without a commit.** The exceptions are: a duplicate
  (link the original), work already done (name the commit), and a decided
  won't-do (label `wontfix`, give the reason). Each needs that comment.
- **User-reported bugs reopen, never re-file.** If the user still sees the
  bug in a build that has the fix, reopen the same issue with what the user
  saw. The claim starts again.
- **Giving up without a fix.** Remove `claimed`, comment what you learned,
  and leave the issue open. Name a pushed branch with held work in that
  comment. Delete an empty branch.
- **Changelog.** Each PR that changes behaviour has its row text in its body
  (`Changelog:` line). The row is written into `CHANGELOG.md` on the release
  branch at the cut, not on the issue branch. Docs-only and
  release-mechanics PRs need no row.
