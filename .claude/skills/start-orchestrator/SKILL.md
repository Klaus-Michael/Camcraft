---
name: start-orchestrator
description: Start the CamCraft agent team from a clean session, as a short checklist - first coor (the broker monitor and leases), then the 60-minute nudge of the main session, then the coordinator with its context scouts and issue workers, and the relay to a second session (skill second-session). Keeps the token-saving rules of the start (heavy reads go through a context scout, a cheaper Claude model for a smaller effort, any model as the fallback). The standing orders are in AGENTS.md and in the coordinator agent file. Use at the start of a session when the maintainer says "start the orchestrator", "start the team", or "work the issues", and after a restart of the main session.
---

# start-orchestrator - start the agent team

Read first: `docs/process/roles.md` (AGENTS.md **Process layers**).

The rules are in AGENTS.md: "Autonomous Work Law", "Agent roles", "Who
acts", "Issue Law", "Pull Request Law". If this skill and AGENTS.md
disagree, AGENTS.md is correct. This skill is only the start checklist. Run
the `agent-startup` skill first (AGENTS.md **Startup**): it has the eleven
start steps of each agent and the session roster. This skill then starts
the team. The standing orders are rules of AGENTS.md, and the coordinator's
own steps are in `.claude/agents/coordinator.md`.

The main session keeps the user. It does not orchestrate. It starts the
coordinator, relays, and asks the maintainer through the question dialog.

## Token rules of the start

These rules save tokens. They are cost rules, not trust rules.

- **Heavy reads go through a context scout** (AGENTS.md **Heavy reads go
  through a scout**). This applies to the main session too. If no
  coordinator runs, start a `context-scout` yourself before a long read.
- **A cheaper Claude model for a smaller effort.** The scouts have their
  model in their agent file. The worker `issue-worker` has no model line:
  the dispatcher passes the "Cost hint" of the effort table of AGENTS.md
  ("Every issue is weighted by effort") as the `model` of the Agent call.
- **Fallback.** If the model is not available (a 404), or the session runs
  no Claude model, run the agent without the model line and say so in the
  claim comment (for the coordinator: in its first report).
- The model choice is a hint for Claude models only. Never refuse, rank or
  label a session or a review for its model or its vendor. A review counts
  by its evidence (AGENTS.md **Review tier**).
- One or two lines for each event. No tables unless asked. Say nothing when
  nothing changed.

## 1. Before you start

1. `git fetch origin` and read `git log origin/main -5`. Do not pull in a
   checkout that another session uses.
2. Read `.claude/tmp/coordinator-handover.md` if it exists. It is
   machine-local and can be old. Check each fact at GitHub before you use it.
3. `ListAgents`. Never start a second coordinator, and never start one
   while the old one is alive. With the coordinator group, each account of
   the member record has one coordinator (AGENTS.md **Coordinator group**;
   skill `coordinator-group`): never start a second one for your account.
4. `gh run list --workflow post-merge.yml --limit 3`. Say if main is red
   and which issue tracks it (AGENTS.md **Red main hold**).
5. Check the free disk space. One `target/` is 10-20 GB.
6. Declare the capacity of this session and host (skill
   `self-assess-compute`).

## 2. coor first

The `coor` skill ([coor](../coor/SKILL.md)) has the commands, the monitor
and the queues. Do this before the team starts.

1. Run `coor --version` and `coor doctor` with the settings folder of this
   session. Use one folder for each agent on a machine.
2. If `coor` is absent or a check fails, tell the user one time, use the
   GitHub rules and go to step 3 of this skill. Never install or build
   `coor` without the maintainer's word. For installation only, the exception
   is the admin `UPDATE` procedure (`coor` skill, section 1; AGENTS.md
   **Orders over coor**, Update).
3. Start one filtered background monitor and the filtered wait (coor skill,
   section 3). Never run two monitors on one settings folder: this includes
   the monitor step of the `second-session` skill.
4. Check that `coor who` lists this session.
5. If `coor queue review list` answers, AGENTS.md **Review slots** and
   **Merge queue** apply. Take no legacy `review` lease then: it blocks all
   the queue slots. If it does not answer, one review runs at a time.

Who runs `coor`: the main session runs the monitor and holds the issue
leases from the `LEASE <key>` and `RELEASE <key>` lines of the coordinator,
and answers each `LEASE` line with the result. It takes the lease
`coordinator:main` for its coordinator from the line `LEASE
coordinator:main`, and announces it on the channel with one line `LEASE
coordinator:main`. It takes a build lease from a line `LEASE
file:build/<host>/<n>`. The coordinator runs only
`coor queue` commands and `coor lease renew`, and no monitor. Workers and
scouts run no `coor` command.

- `coor` 0.1.1: if a queue command says that a lease belongs to a different
  agent, pass `--agent-id <name as coor who lists it>`.
- In broker mode `agent`, the broker does not read GitHub. The agent checks
  the red-main issue, the head, the base and the change requests itself.
- Send each session that you start the sections "Reach the maintainer",
  "Setup of a session" and "Admin orders" of the `coor` skill. An order is
  one direct message under 200 characters, in the words of AGENTS.md
  **Orders over coor**.

## 3. Monitors: the 60-minute nudge

The team runs on events. One gap stays: a worker that died without a
notice, or a run that never ends. `coor` does not close it, because a
monitor renews the leases of a dead agent too. The stall check itself is
step 6 of `.claude/agents/coordinator.md`. The main session only wakes it.

1. `ToolSearch select:CronList,CronCreate,CronDelete`, then `CronList`.
2. If a loop whose prompt starts with `HEARTBEAT start-orchestrator`
   exists, keep it. Never create a second one.
3. Else `CronCreate`, every 60 minutes, session-only, with this prompt:

   `HEARTBEAT start-orchestrator. ListAgents. If the coordinator is not
   running, start it (start-orchestrator, section 4). Else SendMessage it
   one line: "stall check". If coor is in use, start again a monitor or a
   wait that ended. List the open `ASK:` comments (one line for each) and
   show them to the user. Give each long read to a context scout. Answer in one
   line. No tables.`

4. The loop lives only as long as the main session. This is the one loop of
   this skill. Run this section again at each start.

## 4. Roles: start the coordinator

Start one agent of type `coordinator`. Its agent file sets its model. If
that model gives a 404, start it without the model and say so. Its brief
has:

- the handover file path, if it exists, and the line "check each fact at
  GitHub";
- the limit on local builds of the setup record (without a record it is 1;
  AGENTS.md **Scouts do not count as builds**), the builds of a second
  session included, and the capacity that this host declared;
- the `coor` state of section 2 (in use or not, queue or no queue) and the
  settings folder for its `coor queue` commands;
- [the ownership guard](../issue-claims/references/ownership.md): before
  dispatch of a writer or reviewer, the coordinator checks the public claim,
  the owner records and the exact head. It records one named worker, reads
  the record back, and passes the record URL, the base and the starting
  exact head. A live owner means stand down. Keep the existing claim
  lifetimes and explicit releases;
- the rule that a maintainer decision goes to the maintainer session as
  one line that starts with `ASK:`; the main session of a different account
  relays it. The coordinator continues with other work (AGENTS.md **ASK,
  one time, without a stop**);
- the agent id of the coordinator, and the rule that it names one agent id
  in the brief of each worker and each reviewer (AGENTS.md **Each record
  names its agent**).

The coordinator starts and restarts its own four `context-scout` agents
(`scout-1` to `scout-4`) and its own `issue-worker` agents.

## 5. Relay to a second session

The `second-session` skill sets up, changes and stops a second session, and
it has the line formats. This skill does not start one. Run that skill if
the maintainer wants one.

- The coordinator cannot message a second session. The main session relays.
- The team does not wait for a second session. If none takes reviews, the
  coordinator dispatches the `PR-reviewer` agent (`review-prs` skill). Its
  review with the evidence rows of its level is a counted review (**Review
  tier**), from each model. The agent is read-only: it changes no branch
  and no label of a different owner. It runs the commands of its evidence
  level in its own worktree, inside the build limit.
- A review request and its relay carry the ownership record URL, the base
  and the exact head. This applies to a second session and to a read-only
  review, a delta review included. The dispatcher checks collaborator
  authority under the guard. A contributor pre-check claims no reviewer
  ownership. The reviewer reads the record before its work, reads the owner
  and the head again before a verdict or a label, and does its release at
  the end, also when the review is skipped or fails. Verify the result and
  the release before the next dispatch. If the main session dispatches
  directly, it does these same guard steps.

## 6. Where the standing orders are

Each standing order of the maintainer is a rule now. Do not repeat one in a
brief: name the rule.

| Order | Home |
|---|---|
| Post-merge hold, small batches, never merge a held PR, never `--admin` | AGENTS.md "Merge law" |
| Take over after 1 hour; the 90-minute `P1` / `P2` claim | AGENTS.md **Take over**, **A claim must be live** |
| Delta review; the second review of a `P1` PR under the safety floor | AGENTS.md **A clean merge of main keeps its review**, **Review tier** |
| Screenshots in a UI PR; no build of a PR branch for the maintainer | AGENTS.md "Pull Request Law", **Scouts do not count as builds** |
| Process bump after a merge batch; `in-review` at the merge | AGENTS.md **Process changes bump `PROCESS_VERSION` and are announced**, **When a PR merges** |
| The maintainer's own project files (#1749) | AGENTS.md **Private files** |
| Do not wait for a second session; decide alone when the two sides are kept; the stall check; the handover file | `.claude/agents/coordinator.md` |
