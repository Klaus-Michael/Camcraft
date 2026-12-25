## #8964 - A coordinator group with a deciding council

**What was decided.** The process gets a coordinator group: one coordinator
for each account that the member record names, with one lead (the holder of
the lease `coordinator:main`) and a recorded backup order. While the group
is on, it stands in for the maintainer in each rule that names him
(`docs/process/roles.md` **Council stands in**). The members vote with the
council function of `coor`, and one `Council:` result line on GitHub counts
where the rules ask for the maintainer's word.
No class of decision waits for the maintainer.

The maintainer ordered the change on 2026-12-25. His words:

- "We can draft the use a group of coordinators that uses council to
  determine on decisions that normally would end up here and block the
  fleet. So we wanna get rid of me."
- "so mkinney and quintin can run a coordinator"
- "nothing should stay with me" (about 10:47Z, his answer to the question
  what stays with him in PR #8966)
- "one note on #8966 the council should be the coor council function not
  GitHub" (about 11:21Z)
- "well where on github would that be posted? I would tell you.. your my
  maintainer" (about the lines that the rules asked him to write)

**Why.** Each decision of the maintainer waited for one person, and the
fleet stopped when the maintainer session stopped. A rough count from
GitHub: 107 `ASK:` comments since 2026-12-18, 43 with a later `Maintainer:`
line, and a median wait between 2 and 65 hours by class.

**Choices taken (the recommended option each time).**

- One member and one vote for each account. The vote is a reply on `coor`:
  the broker sets the `from` id from the token of the sender, so a vote
  proves the agent, and only an id of the member record counts.
- The votes run through `coor council seek / reply / status / settle`, on
  the maintainer's word. The function as it is today knows no members, no
  majority and no class, so the rules sit on top of it: the caller counts
  only the member replies, does not settle before the end, and the
  `SETTLED` line is not the decision. A member sends its answer also to
  `all` (`ACK vote`), because a reply goes to the seeker only. No option
  of `coor` was made up: the missing ones are listed in the PR as requests
  for the `coor` project.
- GitHub gets one `Council:` line for each call, the result, because a PR
  and a merge need a record that lasts. The acting agent checks it against
  the broker. When the broker cannot show the votes, the line does not
  count. The broker shows a council only in the last 2000 messages of the
  channel, so for each `yes`, of each row, a member of a different account
  checks in the first hour and posts `Council checked:`.
- An owner writes no line on GitHub. The owner tells its own main session
  in plain words; that session writes the exact line on the council issue
  and sends the `coor` line. Writing by hand is the second way.
- Two kinds of count: a majority for a question that loosens nothing, and
  all votes with evidence for each question that loosens a check, a
  tolerance, a refusal, a hold or a rule. A class without a row is "all
  votes, 24 hours".
- A loosening of a check, a tolerance or a refusal of the product also
  needs a counted clean review and a separate review audit on that head.
- A member account that wrote the PR has no vote, and then each other
  member must say `yes`.
- A time limit of 60 minutes (20 for a red main). Without a decision the
  strict answer applies and is final until a new fact. No item "waits for
  the maintainer".
- A waiting time of 24 hours between the decision and its effect for the
  hardest classes: a loosening of a check, a tolerance or a refusal of the
  product; a hold of the maintainer from before the start; the rules,
  members and switch of the group; a loosening of a review, audit, gate,
  test, hold or record rule; CI triggers, permissions, runner labels and
  money; access and repository settings. It is a brake, not a
  question: each owner of a member account can stop the decision with one
  comment, and nobody has to answer.
- Fixed prohibitions that no vote can permit (**Council cannot permit**):
  a silent unsafe output; code, text or an asset from HSMWorks; a
  publication of the private files or of a secret; a force-push; a bypass,
  a removal or a weaker protection of `main`; a loosening of the sections
  "Prime Directive" and "Clean-Room Protocol"; and, in one general form,
  each change that loosens a brake of the group. Each rule of the section
  of the group is a brake. A change that makes one stricter is allowed
  (all votes, 24 hours). Only a person who owns the repository can make
  those texts looser, by hand. The reviews showed that three votes could
  else empty the prohibitions from the side, or remove the off switch.
- A different merge during a red `main` is not of the council: the fix
  comes first (**Red main hold**). An early end of the **Post-merge hold**
  is only for a run without a `FAIL` row that the log shows as a runner
  fault.
- One place for the state: the council issue. Its number is in a `Council
  issue:` comment of the account `NeoTech` on #681, so a second issue with
  the same title changes nothing. Each reader reads each page. A state
  that cannot be read is off. The members are in a record of their own
  (`Council members:`), not in the roster record, and a new member list
  counts only by a `Council:` line of the class "members".
- The agent that acts on a line did not seek the council and did not post
  the line. A review and an audit that a row asks for are from different
  accounts. A reader counts the 24 hours from `createdAt` of the `Council
  wait:` comment, not from the time that the caller wrote.
- After a "lead change" line, only the named member ends that case, with
  its own `Lead:` comment. A removed lead cannot take the lead back.
- A merge of `main` of class SAME or MECHANICAL makes no conflict. For a
  merge of class DELTA by a second member account, an agent of the
  author's account makes the merge again in a new PR.
- The coordinator does not work on code: its folder is a sparse clone with
  the rules only, and it cannot push. A start script in the skill folder
  starts it under `coor wrap`. A login is made on the machine that uses
  it (`coor join --role worker`), and is never sent from one person to
  another.
- A `Maintainer:` line that is newer than the start line overrides the
  council. A hold or a line of his from before the start is a decision of
  the time before the group, and the council can decide it again (all
  votes, 24 hours).
- Acts that need the login of a person (**A person carries it out**) are
  decided by the council and done by an owner who has the access. The
  repository showed on 2026-12-25: it belongs to a user account, the
  account `NeoTech` has the admin role, and the accounts `mkinney` and
  `qsmits` have the write role. Thus only the owner of `NeoTech` can change
  a setting, a secret, a variable, the branch protection, a runner
  registration or the access of an account. Who is an admin of the broker
  is unknown from the repository.
- The dry run starts with one `Maintainer:` line (`council start`), which
  the maintainer session writes on his word. The
  group switches on by itself after 48 hours, 10 calls and a passed
  failover test, by a call of the class "switch" with its waiting time.
  At least 5 of the 10 calls must have a `yes` or a `no`. The classes
  "switch", "lead change" and "members" are real in the dry run. A `yes` of the council where the maintainer answered `no` starts
  the count again.
  The merge of the PR and the start line are the last acts that need the
  maintainer. He keeps the possibility: a `Maintainer:` line overrides, and
  `council off` works.
- A lead that is silent but still holds the lease is replaced by a call of
  the class "lead change", in which only the silent lead has no vote. A
  newer "lead change" line comes before the lease in the sender check.
  Only an admin of the broker can release the lease `coordinator:main` of a
  different agent, so the new lead works without the lease.
- The rules that name the maintainer keep their text. One general rule
  (**Council stands in**) covers them, with a pointer in the places where a
  reader would miss it.
- `.claude/PROCESS_VERSION` is not changed in the PR: the merger bumps it
  (**Process changes bump `PROCESS_VERSION` and are announced**).

**Considered and dropped.**

- The first head of the PR kept a list of classes with the maintainer
  (secrets, money, licence, the rules of the group, each loosening of a
  safety rule, his holds, a major cut). Dropped on his word "nothing should
  stay with me". What remains is the fixed prohibitions and the acts that
  need a login.
- A group of 3 or 5 agents from two accounts: dropped after his word that
  each account can run a coordinator.
- Substitutes for a member in conflict: dropped. With one member for each
  account there is no second provable voter of that account.
- Votes as comments on GitHub (the heads before the fourth): dropped on
  the maintainer's word. A comment proves only an account.
- New options for `coor council` (a member filter, a quorum, replies to
  all): not made up here. They are requests for the `coor` project.
- A switch to "on" that needs a `Maintainer:` line: dropped, because the
  dry run must not need him.

**Risk, in plain words.** With the group on, three agents (or two, when the
third account wrote the PR) can merge a change that makes a check of the
product weaker, or change their own rules, and no person has seen it. The
brakes that remain: the review and the audit of each PR, the gates and the
post-merge run, the evidence in each vote, the 24 hours for the hardest
classes, the stop of each owner, the fixed prohibitions, and the off
switch.

**Cost to change later.** The rules are in one section of
`docs/process/roles.md` and one skill. The other files only cite them by
name. One `Maintainer:` line (`council off`) or one `Council stop: all`
ends the group at once, without a PR. If `coor council` gets a member
filter, a quorum and a lasting record, the `ACK vote` line and the
`Council checked:` comment can go. A removal of the section needs one
process PR.
