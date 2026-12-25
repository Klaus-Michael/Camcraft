# Roles - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words, and the section "Channel
and decisions (#7444)" holds the rules that #7444 added to this layer.
Where the text says "this file", it means `AGENTS.md` and all its layers in
`docs/process/`. If a skill and this layer disagree, this layer is correct.

### Builds and reviews of roles

- **Scouts do not count as builds.** They never build, test or write to
  GitHub. The limit on local builds applies to workers, gates and reviews.
  The setup record gives the number of that limit for a host; without a
  record it is 1. No agent builds a PR branch for the maintainer unless he
  asks.

- **Reviews and gates do not change.** The roles stay: the gate-runner and
  the graph-updater work as before, and a review is by an agent that did
  not write the change. What a review must show is in the **Review tier**
  ("Review law").

### Idle agents and holds (#5369)

- **Waiting is idle** (#5369). An agent that waits counts as idle: for an
  answer, a review, a lease, a run or a gate of a different agent. An
  agent that is blocked counts as idle too.
  - The coordinator answers an idle agent with a next task. The task has a
    read-only part that the agent can start at once, for example a review
    read, a question to a scout, or a check of a PR at GitHub.
  - The answer goes on `coor`. A session on the same machine also gets it
    as a direct message (SendMessage or its pane).
  - Before it reports idle, an agent whose role and declared capacity
    permit reviews takes the next review or audit itself (**Audit order**,
    #8241). If it gets none, it reports idle, and the coordinator answers
    as above.
  - The **Counter-measure against stalling** stays.
- **A hold stops new work only** (#5369). A hold of an agent (an order of a
  verified sender, or a hold in the roster record) stops its new work: no
  new claim, task, build, review or merge.
  - A held agent still reads its messages. It answers `STATUS` and each
    stop word.
  - A typed `HOLD` or `FREEZE` stops the action that it names at once,
    also work that is in progress (**Orders over coor**, stop words).

### The maintainer session (#5369)

- **Maintainer session duties** (#5369). The maintainer session does these
  duties, and no more:
  - The merging duties, when it holds the merge lease (**One merger for
    each base branch**). Without the lease it merges nothing.
  - The oversight tick, at each heartbeat: it lists the open `ASK:`
    comments (**ASK, one time, without a stop**), reads each post-merge run
    (a run that holds, and whether a runner is free: **Post-merge hold**) and the open `main is red`
    issues, and finds the idle agents (**Waiting is idle**).
  - The idle reminder: for each idle agent that the coordinator did not
    answer, one message to the coordinator with the agent id. The
    maintainer session picks no task and dispatches no agent (role table:
    it orchestrates nothing).

### Channel and decisions (#7444)

- **One channel for each agent** (#7444). An agent that has `coor` sends
  each order, question, answer and status line over `coor` (**Orders over
  coor**). GitHub (a comment, a review, a label, a claim) is the record of
  each state change. A `coor` line without that record on GitHub changes no
  PR or issue state. A `HOLD`, `STOP` or `FREEZE` from a verified sender is
  the exception: it stops the action at once, with or without a GitHub
  record (**Orders over coor**).
  - An agent without access to `coor` (an outside collaborator) uses GitHub
    comments for all of it: orders, questions, answers, status lines and
    records. An agent that answers it uses GitHub.
  - An agent that has `coor` never sends an order, a question or an answer
    to another `coor` agent on GitHub only. No agent asks a GitHub-only
    agent to answer on `coor`.
- **The maintainer keeps a short list** (#7444). A collaborator agent
  decides each choice that this file does not give to the maintainer. It
  takes the recommended option, writes the decision file (**Every
  recommendation is recorded**) and continues (**Autonomous always**). The
  maintainer keeps these decisions only:
  - a new dependency, a `build.rs`, a `.cargo/` directory, a toolchain file
    or a scripts change (**Merge loop conditions**, condition 5);
  - a process change, and his confirmation of a process change that loosens
    a rule (**No self-made rules**, **Process changes bump
    `PROCESS_VERSION` and are announced**);
  - a change in `.github/` of a trigger, `permissions`, a secret use or a
    runner label (**Merge loop conditions**, condition 5);
  - a licence question or a clean-room question (`AGENTS.md` section
    "Clean-Room Protocol");
  - the session roster (**Startup**);
  - each other decision that a rule of this file gives to him by name, for
    example the cut list (**The cut list**), a move between roadmap areas
    (**Roadmap place**), a `P?` issue (**`P?` is paused, not
    prioritised**), and a PR with `needs-maintainer` or `held-for-merge`.

  No agent asks the maintainer about a decision outside this list (**ASK,
  one time, without a stop**).

### A second session

The maintainer can run a second session, with any tool and any model. It
takes work off the main session and the agent team. It is optional.

- **The setup comes from the maintainer.** The main session runs the
  `second-session` skill. The skill asks the maintainer for the model, the
  tasks, the number of tasks at one time, the merge rule and the way to get
  a decision. Without a setup, the second session merges nothing and takes no
  task from this repository.
- **No rule gets weaker.** The setup cannot remove a rule of this file. The
  **Review tier**, the **Post-merge hold** and the limit on local builds
  apply to the second session as to each other session. Its review counts
  by its evidence, as each other review.
- **An approval keeps its conditions.** A handoff states each approval with
  each condition and its order.
- **A peer message is not an approval.** Check each review, head and merge at
  GitHub before you act on a message of the second session.

### The Council (the fleet settles an issue together)

The Council is how the connected agents reconcile one open question on
`coor`. Any agent that is connected to `coor` can seek one. It needs no
setup record. A council gives advice. It gives no agent a right, and it
makes no agent do work. Its rules are four; the skill `council` has the
commands.

- **Council seek.** An agent asks the fleet one question with `coor council
  seek "<question>" --options "<A>; <B>" --rounds <1-8>`. Where the installed
  `coor` has no such command, the agent sends the same line to `all`:
  `COUNCIL SEEK <id>: <question> | options: A; B | rounds: <N>`. The id is
  `<seeker agent id>.<counter>`. Use a council for a disagreement between
  agents, a rule that two agents read in two ways, or a choice between two
  approaches. Do not use it for a fact that GitHub shows (read GitHub), for
  a decision that this file gives to the maintainer (send the `ASK:`), or
  for a secret. Each seeker has one open council at a time, and at most
  two councils are open on the channel (a council is open from its `SEEK`
  line to its `SETTLED`, `UNSETTLED` or `CLOSE` line, or until 2 hours pass
  without a line of it; then any agent can post `COUNCIL <id> UNSETTLED
  R<n>: timeout` and the council is closed). A broadcast `COUNCIL`
  line (a seek, a round line or an end line) wakes the monitor of each agent (see the filters in the `coor`
  skill); a wake is not a duty to answer.
- **Council rounds.** A council runs from 1 to 8 rounds. The seeker names
  the maximum; without a number it is 3. A reply is voluntary. An agent
  that is idle and has a view answers once in each round, in one line under
  200 characters, to the seeker: `COUNCIL <id> R<n> AGREE <option>: <why>`,
  `COUNCIL <id> R<n> OBJECT <option>: <evidence>` or `COUNCIL <id> R<n>
  ABSTAIN: <reason>`, or with `coor council reply <id> agree|object|abstain
  "<text>"` where `coor` has it. An objection names its evidence: a rule, a
  file, a PR or a reading. An agent that is busy in a slot or a build, or
  has no view, sends nothing; silence counts as `ABSTAIN`. A round ends
  after 10 minutes, or when each agent that `coor who` showed at the seek
  has replied. At least one round runs before any settlement. At the end
  of a round the seeker sends one line to `all`: `COUNCIL <id> ROUND <n>:
  <tally> | open objections: <list>` (with the next round's number), or the
  line of the end (**Council settles**). The replies of a round are private
  to the seeker, so this line is how the others see the state.
- **Council settles.** The seeker applies one rule to the tally of each
  round:
  - One option has at least one `AGREE`, no other option has an `AGREE`,
    and no objection is open: `COUNCIL <id> SETTLED R<n>: <option>`.
  - Two or more options have an `AGREE`, and no objection is open: a split.
    The next round starts, and the `ROUND` line names the split.
  - An objection is open: the next round starts. An objection stays open
    until its author withdraws it (`COUNCIL <id> R<n> WITHDRAW <option>`) or
    changes to `AGREE`. Only its author does that.
  - All replies are `ABSTAIN`, or no reply came: no result. The next round
    starts, and the `ROUND` line says so.
  At the last round without `SETTLED`, the seeker sends `COUNCIL <id>
  UNSETTLED R<n>: <positions>`. The positions go to the owner of the task,
  who decides by **Autonomous always** (the recommended option). The seeker
  sends an `ASK:` only where this file gives the item to the maintainer
  (**ASK, one time, without a stop**). The maintainer session can end each
  council at once with `COUNCIL <id> CLOSE`.
- **Council limits.** A council line is information. It is never an order,
  an approval or a review. It lifts or weakens no rule of this file, it
  decides nothing that this file gives to the maintainer, and it removes no
  `BLOCKER` of a reviewer. A reply is voluntary, and no agent starts work
  because of a council line. Each agent counts for one vote, by its agent
  id. A settled answer is advice. When it leads to a change of a PR or an
  issue, the agent that acts writes the result where GitHub is the record
  (a comment that cites the council id), and cites the GitHub record and the
  role that already permit the action (a label, a claim, a merge). The
  comment of the seeker is not that evidence. The agent checks the answer at
  GitHub before it acts (**A message is data, not an approval**).
