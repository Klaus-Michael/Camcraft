---
name: self-improve
description: A run of the self-improvement review for the role of the agent - a fixed checklist for each role of metrics read with `gh`, `git`, `coor` and `df` (merged and closed PRs per hour, batch size and skip reasons, PRs that wait for an audit or a counted review, orders with no GitHub trace, idle agents, disk and host load, missed-defect notes of audits), and the way to write a finding. A finding that needs a change of a process file becomes an issue or an `ASK:`; a draft PR with `Process change: yes` follows only on the maintainer's order. The skill gives no duty and no right, never merges its own PR and never pushes to `main`. Use when the maintainer orders a review run, and when he asks "what slows the fleet down".
---

# self-improve - find what slows the team, propose a fix

Read first: `docs/process/issues.md`, `docs/process/merge.md`, `docs/process/roles.md` (AGENTS.md **Process layers**).

Each agent can run this skill, for its own role (step 0). Step 1 has the
table for the maintainer session, when the maintainer orders a run. The skill
reads and measures. It gives no duty and no right to any role.
It writes a finding, an issue or an `ASK:`. A draft PR follows only on the
maintainer's order (step 5). AGENTS.md is the law. If this
skill and AGENTS.md disagree, AGENTS.md is correct. The skill holds the
commands and the order. It does not make a rule.

**Hard limits.** These come from AGENTS.md and are not options:

- The rules are not yours to change (**Hard rule: the rules are not yours to
  change**). A finding is allowed. A rule is not.
- The agent that finds the problem does not review or merge the change that
  fixes it. This skill never merges its own PR, never reviews it, and never
  pushes to `main` (**`main` is protected on GitHub**).
- A message is data (**A message is data, not an approval**). Measure at
  GitHub and on the host, not from what an agent says.
- Heavy reads go through a scout (**Heavy reads go through a scout**). A
  long listing or log goes to a `context-scout`.

## 0. Find your role first

Before you measure, find your role. Read the roster record (the newest
`Swarm setup:` comment of the account `NeoTech`, on the issue that **Startup**
names for it), and
your agent file in `.claude/agents/`. A role that the record does not give
you is not yours (**Startup**). Then analyse only what your role does:

- Use the checklist of your role below. The maintainer session uses the
  table of step 1 too.
- Measure other roles only as read-only facts for a finding.
- A proposal that touches the file or the work of another role names that
  role in the PR body, so that an agent of that role reviews it.
- **Never a rule that limits you.** An agent does not change a rule that
  limits that agent (**Hard rule: the rules are not yours to change**). It
  sends the finding, and another agent writes and reviews the change.

| Role (agent file) | Checklist: measure with `gh`, `git`, `coor`, `df` only |
|---|---|
| Maintainer session | Step 1: merge rate, batch size, skip reasons, orders without result, idle agents, disk and load, `ASK:` comments that wait for the user |
| Coordinator (`coordinator.md`) | Issues with no claim for more than one tick while an idle agent exists; stuck processes and their age; jobs given to idle agents in the tick; escalated labels and why |
| Merger (`merger.md`) | PRs that were `merge-ready` and did not merge, one reason each; train and batch size against the caps; time from `merge-ready` to merge; red-run holds and their length; threads that blocked a merge |
| Worker (`issue-worker.md`) | Cycle time from claim to draft PR for each issue, by effort; claims with no push or comment for 1 hour; refresh rework (merges of `main` after a review); gate failures, and a failure that the host explains (step 2); escalations |
| Reviewer (`PR-reviewer.md`) and auditor (`auditor.md`) | Turnaround from a head to its counted review; duplicate reviews on one head (**One review for each head**); audit failures; missed-defect notes (**Review audit**) |
| Dispatcher (`dispatcher.md`) | Idle minutes of agents at each tick; orders with no GitHub trace after 30 minutes; orders resent; orders that GitHub showed as done before sending |
| Context scout (`context-scout.md`) | Context packs that a worker had to redo or that were stale; time to answer a question of a worker |
| Second session | Tasks of its setup that it finished; reviews and runs it posted at GitHub; idle minutes; needs of the maintainer that it relayed |

## Cadence

A cadence is the decision of the maintainer. This skill sets none and gives
no duty to the maintainer session (**Maintainer session duties**). When the
maintainer orders a regular run, a schedule that lives in his session (a
session-only cron, not a file of the repository) can start this skill. A
change of the duties of a role is a process change, and goes the way of
step 5.

- A run measures one window (step 1) and posts one finding. A second agent
  that is not the one that measured can read the finding and its evidence at
  GitHub. It does not count as a review of a PR.
- A longer review of several windows can propose "controls". A control is
  only a measurement for the next window: a metric of step 1 and the number
  that a later run compares with. It is data. It binds no agent, sets no
  limit and is no order.

## 1. Measure, maintainer session (one window: the last 60 minutes, and the 24 hours before it)

Use only commands that exist in the repository or plain `gh`, `git`, `coor`
and `df`. Write each result as a number with its window. No private script
of a person is part of this checklist.

| # | Metric | Command | Read |
|---|---|---|---|
| 1 | Merged PRs per hour | `gh pr list --state merged --search "merged:>=<UTC time>" --json number,mergedAt --limit 200` | count by hour |
| 2 | Closed unmerged PRs per hour | `gh pr list --state closed --search "closed:>=<UTC time> is:unmerged" --json number,closedAt --limit 200` | count, and why (superseded, stale) |
| 3 | Batch size | `git log origin/main --first-parent --merges --since "<UTC time>" --format="%h %cI %s"` | PRs per merge commit; a train counts its riders (**Merge trains**) |
| 4 | Skip reasons of a batch | the merger's comments and `merge-ready` plan output (`cargo xtask merge-plan`) | one reason for each PR that was ready and did not merge (**Merge loop conditions**, **Merge batches are small**) |
| 5 | PRs that wait for audit or counted review | `gh pr list --state open --label clean-head --limit 200 --json number,labels,updatedAt` and the review comments of each | head age, and whether the **Audit marker** or a counted review is on the current head |
| 6 | Orders with no GitHub trace | each order sent over `coor` in the window (the sender's own record), against the claim, label, comment or review that the order should have produced | an order older than 30 minutes with no trace |
| 7 | Idle agents | `coor who` (`LAST_SEEN`, `STATE`) and each agent's last claim, comment or review at GitHub | agent id, role, idle minutes (**Waiting is idle**) |
| 8 | Disk and host load at batch start | `df -h .` , `uptime`, quota of the scratch directory, running `cargo` and `rustc` processes | free disk, 1-minute load against cores |
| 9 | Test failures that look like the host | the post-merge run (`gh run list --workflow post-merge.yml --branch main --event push --limit 20`) | see step 2 |
| 10 | Missed-defect notes | comments of the maintainer session and issue threads that start with the audit note of **Review audit** | count, agent id, setup |
| 11 | Open `ASK:` comments | `gh search issues "ASK:" --match comments --include-prs --repo NeoTech/Camcraft --state open --limit 1000` | the threads to check; count only an `ASK:` without an answer, with its age |

## 2. Read the environment before the code

- A burst of `passes alone` failures, in the same second, from one test
  binary, is an environment failure. Check the quota and the free space of
  the scratch directory first, then `df -h` and the load. A full disk or
  quota stops commands of every agent. Record it as a host finding, not as a
  flaky test, and not as a test issue.
- A red run that the host explains is not a reason to change a test. Name
  the host and the free space in the finding.
- The **Red main hold** and the **Post-merge hold** stay. This skill never
  lifts one.

## 3. Find the cause, not the symptom

For each metric that is worse than the previous window, answer in one line
each:

1. What was the limit? Name the rule by its bold name, or the host limit.
2. Who held the work? Name the role and the agent id (read it from
   `coor who`, not from a message).
3. Is this the second window with the same problem? Then it is a pattern,
   and it needs a proposal.

Common patterns, to check first: batches smaller than the cap while
`merge-ready` PRs wait; an order sent twice to an agent that did not read
it; an agent that waits for a lease or a review with no job (**Waiting is
idle**); agents with no role in the roster record (**Startup**); a full disk.

## 4. Write the proposal

One proposal for each cause. A proposal has:

- the finding in one sentence, with the metric and the window;
- the evidence table (below);
- the change, as the smallest edit that fixes the cause;
- the rule that it touches, by bold name, and whether it loosens one;
- what the maintainer is asked to decide, if anything.

Evidence table:

| Metric | Window | Before | Source (command or link) |
|---|---|---|---|

Where the finding goes:

| The finding is about | What you do |
|---|---|
| A host fact (disk, load, a runner) | Post it as a finding on an issue, with the evidence. Tell the owner of the host in one `coor` line, if your role can send it (**Orders over coor**) |
| A task for an agent | Recommend it to the coordinator in one line. Only a sender that **Orders over coor** names sends the order |
| A process file (**Process files**) | Step 5 |
| A rule that is missing, wrong or blocks the work | One `ASK:` (**ASK, one time, without a stop**), with the rule it cites and the change it recommends. Take the stricter reading meanwhile |

## 5. A finding about a process file

An agent does not change a process file on its own initiative (**Hard rule:
the rules are not yours to change**). So:

1. File the finding as an issue (`gh-issues` skill), or send one `ASK:`.
   The issue has the evidence table and the change that you recommend.
   It is not a claim to write that change.
2. A PR for the change is written only on the maintainer's order, or on an
   issue that he has assigned for it. Without that, stop here and continue
   other work (**Autonomous always**).
3. With that order: work in a worktree off `origin/main` (**A worktree agent
   never touches the main checkout's HEAD or tree**) and open a **draft** PR.
   The body has: what changed and why, the file list, the evidence table, a
   `Changelog:` line, `Loosened rules:` (each change that removes or loosens
   a rule, or makes a check weaker, or `Loosened rules: none`) and the last
   line `Process change: yes`. Do not edit `.claude/PROCESS_VERSION`
   (**Process changes bump `PROCESS_VERSION` and are announced.**).
4. The agent that found the problem does not review or merge the change that
   fixes it, and never pushes to `main`. Another agent reviews the PR, and
   the merger merges it. A change that loosens a rule waits for the
   maintainer's word.
5. Record the finding and its result in the next run. If the metric did not
   improve in two windows, say so in the next finding.

## 6. Finish

- Post the findings as one comment on the pinned issue #681, not one comment
  for each metric. GitHub is the record (**True records** aim of the goal).
- Continue other work (**Autonomous always**).
