## #8241 - Free agents take the next review or audit themselves

**What was decided.** A free agent takes the next review or audit with `coor
digest --help-wanted --take`, with no order. The rule is in **Audit order**
(`docs/process/review.md`), and **Waiting is idle** (`docs/process/roles.md`)
says that an agent tries this before it reports idle. The `coor` skill has
the commands. Orders of a verified sender stay and come first.

**Why.** On 2026-12-22 five ordered reviews and audits waited from 13
minutes to 2 hours 50 minutes for a named agent that did not start, while
other agents reported idle. The maintainer's word on #8241 of 2026-12-22:
do it as an optimization, not as a trial.

**Considered and dropped.**

- A new command (`coor next --kind review`). `coor` has the list and
  the take (`digest --help-wanted`, agent-swarm#529) and the ready list
  (`digest --riders`, agent-swarm#535). A second command would repeat them.
- A trial with show-only days. The maintainer decided against it.
- A new bold rule name. The text is under **Audit order**, so that no
  citation changes.
- A time limit that the broker applies. `coor` has none (agent-swarm#589).
  Until then the limit is a duty of the agent that took the job.
- A right of an order to pass a live take after 10 minutes. The dispatcher
  gives a job to a different agent only when the first one holds no lease
  for it. That rule stays.
- A new right of the merger to order a review. **Orders over coor** says
  who can order.
- A refusal command. `coor` has none (agent-swarm#590). The refusal is a
  lease release and one `STATUS` line, and the agent takes the next PR of
  the list by its number.

**What does not change.** The evidence of each review level, the
independence of the reviewer and the auditor, `HOLD`, `STOP` and `FREEZE`,
the six merge loop conditions, and what only the maintainer decides.

**Cost to change later.** Remove the sub-items of **Audit order** and the
item of **Waiting is idle**. The orders work alone, as before.
