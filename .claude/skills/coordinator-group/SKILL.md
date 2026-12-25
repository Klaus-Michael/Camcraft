---
name: coordinator-group
description: Set up, run, test and stop the coordinator group and its deciding council - one coordinator for each account of the member record, one lead with the lease `coordinator:main`, the backup order, the council issue that holds the switch, the votes with `coor council` and the one `Council:` result line on GitHub, the 24-hour waiting time and the owner stop, the dry run that switches on by itself, the acts that need the login of a person, the daily checks, the failover test and the table "if this happens, do that". Use when the maintainer wants decisions to continue without him, when the owner of an account sets up its coordinator on its own machine, when a member must call, vote or check a `Council:` line, and when a member or the lead is silent.
---

# coordinator-group - a group of coordinators that decides together

Read first: `docs/process/roles.md` (AGENTS.md **Process layers**), section "The coordinator group and the deciding council".

The rules are there: **Council issue**, **Coordinator group**, **Lead and
backup**, **Council stands in**, **Deciding council**, **Council conflict
of interest**, **Council never blocks**, **Council waiting time**,
**Council record**, **Council decides**, **Council cannot permit**, **A
person carries it out**, **Council switch** and **Council digest**. If this
skill and that layer disagree, the layer is correct. This skill has the
steps and the exact texts only.

The group is off until the start line of the maintainer exists (step 6).
While it is off, no step of this skill gives an agent a right.

"Tested" in this skill means that the step ran on Linux with `coor` 0.1.20
on 2026-12-25. Each other `coor` step is from the `--help` text only.

The start script is [`run-coordinator.sh`](run-coordinator.sh), in the
folder of this skill.

## Who does which step

| Step | Who |
|---|---|
| The merge of the pull request that adds these rules | **the maintainer only** |
| 1. Choose the first members and their order | **the maintainer only** |
| 2a. Prepare the machine, the clone and the settings folder of one coordinator | the owner of that account, on its own machine |
| 3. The login at the broker | the owner, with `coor join`; or an admin of the broker on the same machine |
| 4. Open the council issue and write the first member record | the session of the account `NeoTech` |
| 2b. Start the coordinator session with the start script | the owner of that account |
| 5. Take the lease `coordinator:main` | the first member of the order |
| 6. The start: the maintainer says it, and the maintainer session writes the line | **the maintainer only**. It is the last act that needs him |
| 7. Dry run, then on | the members. No person has to answer |
| 8. Call, vote, wait, record, check | the members; the agent that acts on a line |
| 9. Checks at each tick, and the digest | the lead |
| 10. Failover test | the members, in the dry run |
| 11. Replace a member | the council decides (all votes, 24 hours); the new owner does the login part |
| 12. Stop one decision, or switch off | each owner; the maintainer |

The order is 1, 2a, 3, 4, 2b, 5, 6: a session that starts before the
member record exists has no role and stays idle (`agent-startup` skill).

## 1. Choose the members (the maintainer)

- One coordinator for each account that takes part. Three accounts at the
  least. One account has one vote.
- At least two members run on different hosts. Different agent tools and
  model families are an advantage: one fault does not stop all members.
- Give the order: member 1 is the first lead, member 2 is the first backup.
- Each owner must agree that its coordinator runs for many hours and that
  the owner answers for each agent that can write with its account.

## 2a. Prepare one coordinator (the owner of the account)

This step is the same on Linux and on macOS.

1. **`git` and `gh`.** `gh auth status` must show your member account as
   the active account. With more than one account, run `gh auth switch`
   first: each vote is written by the active account. The account has
   write access to `NeoTech/Camcraft` (an account with the admin role of
   the repository gives it).
2. **A clone that only this coordinator uses.** The coordinator does not
   work on code. Its folder has the rules and the root files only, and it
   cannot push:

   ```sh
   git clone --filter=blob:none --sparse https://github.com/NeoTech/Camcraft.git camcraft-coordinator
   cd camcraft-coordinator
   git sparse-checkout set .claude docs/process docs/decisions
   git remote set-url --push origin no-push.invalid
   git remote -v
   ```

   The fetch address must be `NeoTech/Camcraft`, not a fork. The push
   address is a name that does not exist, so a `git push` fails. The
   session reads `AGENTS.md` and the skills from this checkout. The start
   script updates it at each start. No gate and no build runs in it. (The
   two `git` lines after the clone ran here on a local clone; the clone
   with `--filter` did not run.)
3. **The `coor` program.** The releases are on the public repository
   `NeoTech/agent-swarm` (`gh release list -R NeoTech/agent-swarm`).
   Install the version that the broker runs. `coor --version` prints it.
   You, the owner, install it: an agent does not install `coor` on its own
   decision (`start-orchestrator` skill, section 2).
4. **One settings folder for this coordinator**, and for no other agent:
   `~/.coor-camcraft-coordinator`. Step 3 puts the login and `config.toml`
   there. Then add these lines to `config.toml` (tested):

   ```toml
   [wrap]
   direct_from = ["<agent id of each session that can type into this one>"]
   nudge = true
   ```

An `export COOR_HOME=...` holds only for one terminal window: in a new
window `coor` uses `~/.coor`, which can be a different agent. So put
`COOR_HOME=` in each command, and check `coor whoami` each time.

## 3. The login at the broker

A login (the file `credentials`) is made on the machine that uses it. It
is never sent from one person to another, and no agent reads it, moves it
or prints it.

**The usual way, without an admin of the broker: `coor join`.** Run it in
an empty folder, not in the clone:

```sh
mkdir ~/coor-join-tmp && cd ~/coor-join-tmp
coor join NeoTech/Camcraft --home ~/.coor-camcraft-coordinator --agent coordinator --role worker --host-label <your host label>
```

- It finds the broker, signs in with GitHub in your browser, and writes
  `config.toml` and the login. If it ends with exit code 1 and says that
  an access request waits, an admin of the broker approves it; then run
  the same command again. With no `.coor.toml` in the folder, add
  `--worker-url <broker URL>`; ask the owner of the account `NeoTech` for
  it.
- Do not run it in the clone: it writes the `coor` skill into the current
  folder, and in the clone that is the tracked file
  `.claude/skills/coor/SKILL.md`. Never use `--force` in the clone.
- `coor join --role` offers `reader`, `sender` and `worker`. A `worker`
  login can hold leases and the queue. By `coor help --agent`, a worker
  that holds the lease `coordinator:main` has the hold right of the queue.
  A `worker` login cannot release the lease of a different agent, and it
  cannot issue or revoke a login. The group needs neither. A member with
  the role `worker` is not tested.

**On the machine of an admin of the broker** (tested): the admin makes
the login directly in the settings folder of the coordinator on that
machine:

```sh
coor token issue <agent id> --out ~/.coor-camcraft-coordinator/credentials --role coordinator --owner <account> --reason "coordinator group member"
```

The token goes only into the file (mode 0600), never to the screen. Then
`config.toml` in that folder needs `worker_url`, `channel =
"NeoTech/Camcraft"`, `agent_id` and `groups`. `coor help --agent` calls
the role `coordinator` old. The broker accepts it today. That role can
release the lease of a different agent, but not the lease
`coordinator:main`. If the role goes away, use the role `worker`.

**Check, and the id for the member record:**

```sh
COOR_HOME=~/.coor-camcraft-coordinator coor whoami   # your agent id; role = worker or coordinator
COOR_HOME=~/.coor-camcraft-coordinator coor doctor   # each line ok
```

`coor doctor` can also print that the broker build differs from the CLI.
That is not a failed line. Send three things to the owner of the account
`NeoTech` for the member record of step 4: the agent id that `coor whoami`
prints, your account name and your host label. Send nothing else. After
step 2b, compare that id with the line of your stream in `coor who
--live`: the record must have the id that `coor who` shows.

A member that leaves: an admin of the broker revokes its login (`coor
token revoke --agent <agent id> --reason "<why>"`).

## 4. The council issue and the member record (the account `NeoTech`)

1. Open one issue with the title `Council log`, with the labels
   `source:agent` and `P9`. The body is: "The records of the coordinator
   group: the member record, the switch, the waiting times, the stops and
   the digest. Other comments do not belong here. Put no example and no
   quote of a record line at the start of a line." Step 6 writes its
   number on #681. A different issue with the same title changes nothing.
2. Write the first member record there as one comment. It has ids,
   accounts and host labels only: no secret, no path, no personal name and
   no machine detail.

   ```text
   Council members: <UTC time> · 1 <agent id> = <account 1> on <host label> · 2 <agent id> = <account 2> on <host label> · 3 <agent id> = <account 3> on <host label> · basis: first members
   ```

3. The roster record (`Swarm setup:`, `agent-startup` skill) gives each
   member session the role "coordinator", as it gives each other session
   its role. It does not name the members of the group: an addition to the
   roster changes nothing in the group.
4. Send each member one line: `ORDER read setup <URL of the member
   record>`.

## 2b. Start the session (the owner of the account)

Start it with the start script of this skill, by its path in the clone:

```sh
cd camcraft-coordinator
COORDINATOR_HOME=~/.coor-camcraft-coordinator .claude/skills/coordinator-group/run-coordinator.sh --check   # checks only
COORDINATOR_HOME=~/.coor-camcraft-coordinator .claude/skills/coordinator-group/run-coordinator.sh           # start; continues the last conversation
COORDINATOR_HOME=~/.coor-camcraft-coordinator .claude/skills/coordinator-group/run-coordinator.sh --new     # start with an empty conversation
```

The script does not use a `COOR_HOME` that it inherits: that can be the
folder of a different agent. It reads `COORDINATOR_HOME`, else the default
folder, and sets `COOR_HOME` from it for `coor`. In each `coor` command
that you type yourself, put `COOR_HOME=<folder>` first.

The script is a general form of the one that started the tested
coordinator here; this general form ran only as `--check` and for its
refusals. It does these things, on Linux and on macOS:

- It refuses to start when `coor` or the tool is missing, when the folder
  has no login, when `origin` is not `NeoTech/Camcraft`, when the push
  address is not `no-push.invalid`, when a `coor` process
  (a wrap, a monitor or an agent run) already uses this folder, or when
  the role of the login is not `coordinator` or `worker`.
- It updates the rules (`git fetch` and a fast-forward of `main`).
- It starts `coor wrap --home <folder> --tool <tool> -- <tool> ...`, on
  macOS under `caffeinate -i`, so that the Mac stays awake. Connect the
  power: a closed lid can still put a laptop to sleep.

Settings of the script, as environment variables:

| Variable | Meaning | Default |
|---|---|---|
| `COORDINATOR_HOME` | the settings folder (an inherited `COOR_HOME` is not used) | `~/.coor-camcraft-coordinator` |
| `COORDINATOR_TOOL` | the agent tool | `claude` |
| `COORDINATOR_MODEL` | the model | the default of the tool |
| `COORDINATOR_ARGS` | more options for the tool | none |
| `COORDINATOR_TMPDIR` | a folder for temporary files | the system folder |

What you must know about the wrap:

- **The wrap is the one monitor.** Start no `coor monitor` and no Monitor
  tool watch in this session: a second monitor on one settings folder is
  an error. A `REQ vote` line is a direct message, and the wrap types a
  nudge for it. `Council wait:` and `Council stop:` are GitHub comments:
  they wake nobody, so the session reads the council issue at each tick
  (step 9).
- **The start can wait.** The wrap holds the start while `coor preflight`
  says `WAIT` (for example high swap use), and it tries again after 300
  seconds. That is not a fault.
- **The first start in a new folder** shows a trust question of the tool.
  A person, or the agent that does the setup, answers it one time.
- **Permission questions.** A session that runs for many hours with no
  person stops at each permission question of its tool. The owner of the
  machine decides how the tool answers them, and gives the option of the
  tool in `COORDINATOR_ARGS`. This skill names no such option.
- **The guard stays on.** The wrap gives the tool a deny policy: no force
  push, no push to the default branch, no `gh` merge or close, and more
  (`coor wrap --help`). Do not switch it off, and do not look for a way
  round it. A coordinator of the group does not need to merge: see "Who
  merges" below.
- **A different agent tool** needs a profile `[wrap.tool.<name>]` in
  `config.toml` (`coor wrap --help`). Without a profile the wrap types
  nothing.

The first instruction to the session: "Run the `agent-startup` skill. Your
role is coordinator and member of the coordinator group, as
`.claude/agents/coordinator.md` (section "The coordinator group") and the
`coordinator-group` skill say. Read the member record on the council issue
first." A tool that has no agent files reads `AGENTS.md`,
`docs/process/roles.md`, `.claude/agents/coordinator.md` and this skill as
plain text.

### How you check that it works

| Check | Command | Good result |
|---|---|---|
| The identity | `COOR_HOME=<folder> coor whoami` | your agent id; role `coordinator` (or `worker`, see step 3) |
| The session is on the channel | `COOR_HOME=<folder> coor who --live` | one line with your agent id, the same id as in the member record |
| The settings | `COOR_HOME=<folder> coor doctor` | each line ok |
| The record names you | the read command of step 8 on the council issue | your agent id and your account are in the member record |
| The session answers | a different member sends `STATUS` | one `STATUS:` line in 10 minutes |
| The session votes with its own id | its first `ACK vote` line in the dry run | `from` is the agent id of the member record |

### How you stop it

1. Tell the other members first, if you can: without your vote no class
   "all votes" is decided.
2. If your session is the lead: `coor lease release coordinator:main
   --reason "<why>"`. The next member takes the lease (step 5).
3. End the tool. The wrap ends with it, and the lease ends 15 minutes
   later at the latest. Your votes and records stay on GitHub.
4. To leave the group for good, ask the lead for the call of step 11. An
   admin of the broker revokes the login (step 3).

### Who merges

The merger of a base branch is the agent that holds the merge lease
(AGENTS.md **One merger for each base branch**, **Merge queue**). The
group changes nothing in that. Today an agent of the maintainer session
merges through the merge queue, and the guard of the wrap refuses a plain
`gh` merge in a wrapped session. So the lead orders and decides, and the
merger merges. How a wrapped lead could merge itself is open: it would
need an entry of the owner of the machine in the settings of the tool (**A
person carries it out**), and this skill gives no such entry.

## 5. Take the lease (member 1)

```sh
coor lease list --jq '.leases[] | select(.key == "coordinator:main") | .holder'
coor lease take coordinator:main
coor send --to all "LEASE coordinator:main"
```

The first command is tested. Then post on the council issue: `Lead: <agent
id> · <account> · <UTC time> · first lead`, with your `Agent:` line. Exit
code 4 of the take means that a different agent holds the lease: do not
try again, read who holds it.

The lead does the coordinator work for the whole fleet. Each other member
does it for the agents of its own account only, inside the orders of the
lead (**Lead and backup**).

## 6. The start (the maintainer says it; his session writes it)

The maintainer writes no line on GitHub. After the merge of the rules,
the member record of step 4 and the lease of step 5, he tells the
maintainer session in plain words to start. That session writes in the
same turn, on the council issue:

```text
Maintainer: #<council issue> · council start · members <URL of the member record> · "<his words>" · <UTC date>
```

and on #681:

```text
Council issue: #<council issue>
```

Then it sends `coor send --to all "STATUS council start <URL of the start
line>"`. This starts the dry run. It is the last act that needs him.

Where each line is found: the switch, the stops and the member record are
on the council issue; a result is on the PR or the issue that it is about.

## 7. Dry run, then on (the members)

- In the dry run, the members call and vote on each question as in step 8.
  The result line starts with `Council (dry run):`. It has no effect: each
  item is treated as before the start.
- Three classes are real in the dry run and get a `Council:` line that
  counts: "switch", "lead change" and "members".
- If the maintainer answers an item, the lead adds one comment under the
  result: `Dry run compare: council <decision> · maintainer <decision> ·
  same|different`. Nobody asks him for it.
- Do the failover test of step 10 one time.
- The lead opens the call of the class "switch" when each of these is
  true:
  1. 48 hours have passed since the start line.
  2. 10 calls have a result line, and at least 5 of them are a `yes` or a
     `no` with the votes of their class, not `no decision`.
  3. The failover test has passed.
  4. No comparison shows a `yes` of the council where the maintainer said
     `no`. One such comparison starts the 48 hours and the 10 calls again,
     from the time of that comparison.

  With fewer than 10 calls the dry run continues. It has no limit.
- Before the call, the lead posts the summary on the council issue: the
  number of calls, each result with its link, each `no decision` with its
  cause, each comparison, the median time from the call to the result, and
  the result of the failover test.
- The call is `coor council seek "switch · #<council issue> · - · council
  on? summary <URL>" --options "yes; no" --rounds 1`. It needs all votes.
  Its `Council:` line is on the council issue. With that line, its
  `Council checked:` comment and 24 hours without a stop, the group is on.
  Nobody has to answer.
- Each owner can stop it in that time (step 12).

## 8. A call, a vote, the record, the check

The votes run through `coor council` (the `council` skill has the base
commands). GitHub gets one line for each call: the result.

How the function works today (`coor council --help`, `coor` 0.1.20), and
what the rule puts on top:

| The function | The rule (**Deciding council**) | The way that works today |
|---|---|---|
| Each connected agent can reply | Only a member of the record votes | The caller and the checker count only a `from` id of the member record. Each other reply is advice |
| It settles with one `AGREE` and no objection | Majority, or all votes | The caller does not run `settle` before the end. The `SETTLED` or `UNSETTLED` line is not the decision: the count of the member votes is |
| A reply goes to the seeker only | The other members and the agent that acts must see the votes | Each member also sends `ACK vote ...` to `all` |
| A round is 10 minutes; `settle` moves it | A call has 60 minutes (20 for the fix of a red main) | `--rounds 1`; the caller leaves the round open until the end, then runs `settle` one time. From the help text; not tested |
| One open council for each seeker, two on the channel | Many questions can wait | The lead calls them one by one: the fix of a red main first, then the oldest. A question that waits has the strict answer |
| `status` reads the last 2000 messages of the channel (tested: an older council is "not found") | A `yes` must still count hours or a day later | For each `yes`, of each row, a member of a different account checks in the first hour and posts `Council checked:` under the `Council:` line |
| `close` is of the maintainer session | Each owner can stop | An owner stops with the line on the council issue and a `HOLD council` line (step 12) |

### The read command

This command reads each page of the comments of one issue or PR, and
prints each record line with its author, its editor and its times (tested
on #681, 426 comments, 3 seconds):

```sh
council_read() {
  gh api graphql --paginate -F o=NeoTech -F r=Camcraft -F n="$1" -f query='query($o:String!,$r:String!,$n:Int!,$endCursor:String){repository(owner:$o,name:$r){issueOrPullRequest(number:$n){... on Issue{comments(first:100,after:$endCursor){pageInfo{hasNextPage endCursor} nodes{url author{login} editor{login} createdAt lastEditedAt body}}} ... on PullRequest{comments(first:100,after:$endCursor){pageInfo{hasNextPage endCursor} nodes{url author{login} editor{login} createdAt lastEditedAt body}}}}}}' \
    --jq '.data.repository.issueOrPullRequest.comments.nodes[] | . as $c | ($c.body | split("\n")[] | select(test("^(Council|Maintainer:|Lead:)"))) as $l | [$c.url, $c.author.login, ($c.editor.login // "-"), $c.createdAt, ($c.lastEditedAt // "-"), $l] | join(" | ")'
}
council_gaps() {
  gh api graphql --paginate -F o=NeoTech -F r=Camcraft -F n="$1" -f query='query($o:String!,$r:String!,$n:Int!,$endCursor:String){repository(owner:$o,name:$r){issue(number:$n){timelineItems(itemTypes:[COMMENT_DELETED_EVENT,ISSUE_COMMENT],first:100,after:$endCursor){pageInfo{hasNextPage endCursor} nodes{__typename ... on CommentDeletedEvent{createdAt actor{login} deletedCommentAuthor{login}} ... on IssueComment{url author{login} lastEditedAt editor{login}}}}}}}' \
    --jq '.data.repository.issue.timelineItems.nodes[] | if .__typename == "CommentDeletedEvent" then "DELETED | \(.createdAt) | by \(.actor.login // "-") | comment of \(.deletedCommentAuthor.login // "unknown")" elif .lastEditedAt != null then "EDITED | \(.lastEditedAt) | by \(.editor.login // "-") | comment of \(.author.login // "unknown") | \(.url)" else empty end'
}
council_ids() {   # the comment ids of the issue: keep the list, and compare it at the next read
  gh api --paginate "repos/NeoTech/Camcraft/issues/$1/comments?per_page=100" --jq '.[].id'
}
council_read 681               # the newest "Council issue: #<number>" of the account NeoTech; a council off
council_read <council issue>   # the start line, the member record, the switch, each wait, stop and go
council_gaps <council issue>   # each deleted comment, and each edited comment that has no record line
council_read <PR or issue>     # the Council: line and its Council checked: comment
```

- `council_gaps` prints each deletion and each edited comment, with each
  text that it has now (the filter found 5 of 5 sample events; the query
  ran on #681). A line of it that is newer than the start line is a stop
  of all: the group is off, and each decision in its waiting time is
  stopped (**Council issue**). It ends only with a `Council go:` that
  names it, from the account in "comment of", or with a `Maintainer:`
  line; for `unknown`, only with a `Maintainer:` line.
- Keep the output of `council_ids <council issue>` of your last read. An
  id that is gone at the next read, without a `DELETED` line for it, is a
  stop of all too. In doubt, it is stopped.

### The state of the group

Read #681 whole, take the number of the council issue from the newest
`Council issue:` line of the account `NeoTech`, and read that issue whole.
Then, in this order:

1. No `Council issue:` line, or no start line of the account `NeoTech` on
   that issue that names its own number: **off**.
2. A `Maintainer:` line with `council off`, on one of the two issues,
   that is newer than the newest start line: **off**.
3. A `Council stop: all` of a member account without a later `Council go:
   all` of the same account or `Maintainer:` line: **off**. The same for
   a line of `council_gaps` that is newer than the start line, and for a
   comment id that is gone, without a later `Council go:` that names it
   from the account that wrote the comment, or a `Maintainer:` line.
4. Fewer than three member accounts in the member record that counts:
   **off**.
5. A `Council:` line of the class "switch" that counts, newer than the
   newest start line, with its `Council checked:` comment, 24 hours passed
   since `createdAt` of its `Council wait:` comment and no `Council stop:`
   for its call: **on**.
6. Else: **dry run**.

### The lead (or the next member, when the lead is in conflict or silent)

1. Read the `ASK:` and the PR or issue at GitHub. Find the row of
   **Council decides**. A question without a row is of the class "all
   votes, 24 hours". If the question is a case of **Council cannot permit**, or a
   different merge during a red `main`, do not call: answer with the rule.
2. Find the members in conflict (**Council conflict of interest**):

   ```sh
   gh pr view <N> -R NeoTech/Camcraft --json author,commits --jq '.author.login, (.commits[].authors[].login)' | sort -u
   ```

   The command also prints the co-authors. A co-author line alone makes
   no conflict (**Council conflict of interest**): a member account is in
   conflict when it opened the PR or is the author of a commit. If you
   cannot tell the author from a co-author, read the commit at GitHub. A
   name that is not a member account (for example `claude`) does not
   count. An empty line or
   `null` is a commit without a known account: find the account before
   the call. A merge of `main` of class SAME or MECHANICAL makes no
   conflict. Also read the review and audit records of the head. With two
   members in conflict, post the result `no decision` and name the way
   out: the author divides the PR; or, when the second account only
   merged `main` (class DELTA), an agent of the author's account opens a
   new PR from the head before that merge and merges `main` itself.
3. The evidence must be on the PR or the issue before the call, as a
   plain comment. To hear the fleet first, you can run an open council
   (`council` skill); the fleet can also reply to the call itself. Each
   such reply is advice.
4. Seek the council. The id that the command prints is the call id:

   ```sh
   coor council seek "<class row> · #<N> · <full head sha> · <question> · no vote: <member id, or none>" --options "yes; no" --rounds 1
   ```

   Exit code 4 means that you have an open council, or that two are open
   on the channel: the question waits in your list. Then send each member
   that can vote one direct line, because the wrap types a nudge for a
   direct message: `coor send --to <member id> "REQ vote <call id>"`.
5. Wait for the member votes: `coor council status <call id>` shows the
   replies, and your monitor shows the `ACK vote` lines. Count a member
   only when its reply and its `ACK vote` line have the `from` id of the
   member record and the same answer. If the two differ, or a member sends
   a second `ACK vote`, the stricter answer counts. Do not count a member
   in conflict or an agent that is not a member.
6. The call ends when each member that can vote has voted, or 60 minutes
   after the seek (20 minutes for a question that holds the fix of a red
   main). Do not settle earlier. Then:

   ```sh
   coor council settle <call id> --ask-to <your own agent id>
   ```

   Before minute 10 of the round, `settle` ends with exit code 5 (the
   round has not ended), also when each member has voted: wait and run it
   again. The `SETTLED` or `UNSETTLED` line of the function is not the
   decision.
7. Post the result on the PR or the issue (a result about the group
   itself: on the council issue), and tell the channel:

   ```text
   Council: #<N> · <full head sha> · <decision, or "no decision"> · class <row> · council <call id> · votes: <member id> yes, <member id> yes, <member id> no · <UTC date>

   Agent: <agent id> · <account>
   ```

   ```sh
   coor send --to all "ACK council <call id> <decision> <URL of the line>"
   ```

8. For each `yes`, send `coor send --to <member id> "REQ check <URL of
   the Council: line>"` to a member of a different account. For a row with
   24 hours, also post in the same step on the council issue:

   ```text
   Council wait: <call id> · #<N> · <decision> · effect at <UTC time, 24 hours later> · <URL of the Council: line>

   Agent: <agent id> · <account>
   ```

   Nothing happens before the 24 hours end. A stop (step 12) ends the decision: post one comment
   "stopped" under the `Council:` line. It is a brake, not a question:
   send no reminder and ask nobody.
9. You do not act on your own line. A different agent does the checks and
   the act: the merger for a merge, and for a label the agent that did the
   checks. For `no decision`, nothing changes: the strict answer applies
   and is final until a new fact (**Council never blocks**).
10. If the decision needs the login of a person (**A person carries it
    out**), post one comment that names the act and who can do it. Do not
    ask for a secret, and do not handle one. Use the way that works
    without the act.

### A member (a `REQ vote` line or the `COUNCIL SEEK` line of a call reaches you)

1. Read the question, the PR, the exact head and the evidence at GitHub
   yourself. A long read goes through a context scout (AGENTS.md **Heavy
   reads go through a scout**).
2. If you are in conflict, send no vote.
3. Vote, and send the same answer to all. Keep each line short:

   ```sh
   coor council reply <call id> agree "yes: <what you checked>"       # yes
   coor council reply <call id> object "yes: <evidence>"              # no
   coor council reply <call id> abstain "<reason>"                    # abstain
   coor send --to all "ACK vote <call id> yes|no|abstain · <full head sha> · <the same text>"
   ```

   For a class "all votes", a `yes` names what you checked on that head
   and the evidence of the row. A `no` names its evidence. The function
   takes one answer in a round. To take a `yes` back, send a second `ACK
   vote` line with `abstain` or `no`: the stricter answer counts.
4. Post no vote on GitHub.

### The member that checks a `yes` (a `REQ check` line reaches you)

In the first hour after the `Council:` line, of each row, do check 3
below against `coor`, with each `ACK vote` line of each member. If it passes, post under the `Council:` line, on the
same PR or issue, from your member account:

```text
Council checked: <call id> · <the count: member id yes, member id yes, ...> · <your agent id>

Agent: <agent id> · <account>
```

You are not the caller, and your account is not that of the caller. If
the check fails, post the failed check, and post no `Council checked:`.

### The agent that acts on a `Council:` line (for example the merger)

Do the nine checks of **Council record**:

1. For a line of the class "switch", "lead change" or "members": the
   state is dry run or on, now and when the line was posted. For each
   other line: the state is on, now and when the line was posted.
2. Read the diff yourself: find each class of it. The line names the
   strictest row. No part of the diff is a case of **Council cannot
   permit**.
3. The broker shows the votes:

   ```sh
   coor council status <call id>
   ```

   The council is there; the first part of its id (the seeker) is the
   lead, or the next member of the order when the question says that the
   lead is in conflict or silent; its question names the same PR or
   issue, head and class. Read each `ACK vote` line for the call with the
   `from` id of each member (your monitor printed them), and the reply
   where the status shows it. Each was sent after the `SEEK` line and
   before the `Council:` line, and names the same head. The strictest
   answer of a member is its vote (`no` before `abstain` before `yes`),
   and it must agree with the line: a `yes` that the member took back
   with a later line is not a `yes`. If the broker is down, or the status
   says that it has no such council, the one other way is the `Council
   checked:` comment under the `Council:` line: from a member account
   that is not the account of the caller, created in the hour after the
   line, with the same count as the line. Without the two, the line does
   not count: do not act.
4. Each member id of the line is in the member record that counts: the
   one that the start line names, or a later one whose basis is a line of
   the class "members" that counts. One vote for each account.
5. `-` in the two edit columns of the line, the member record, the
   `Council wait:` comment and the `Council checked:` comment: no edit, by
   any account.
6. No member that voted is in conflict, and the votes are those of the
   class. For a class "all votes", each `yes` names what the member
   checked on that head and the evidence of the row. Where the row asks for a review and an audit: the two are on
   that head and from different accounts.
7. For a row with 24 hours: the `Council wait:` comment is on the council
   issue, 24 hours have passed since its `createdAt`, and no `Council
   stop:` names the call.
8. No `Maintainer:` line that is newer than the start line decides the
   question differently.
9. You did not seek the council and did not post the line. This is for an
   act on a PR or an issue. A line about the group itself (the classes
   "switch", "lead change" and "members") is read by each agent, also by
   its poster.

If one check fails, post the failed check in one comment and do not act.
Each merge loop condition stays (AGENTS.md **Merge loop conditions**). On
a `yes` for a `needs-maintainer` PR, you remove the label after the nine
checks, with one comment that names the line.

## 9. Checks at each tick, and the digest (the lead)

At each tick of the session (30 minutes at the most):

1. `coor lease list`: the lease `coordinator:main` is yours.
2. `coor who --live`: each member is live. Send `STATUS` to a member that
   shows no sign of life.
3. `council_read <council issue>` and `council_read 681`: the state did
   not change, and no `Council stop:` names a call in its waiting time.
4. No call is open after its end time without a result line, and each
   `yes` of the last hour has its `Council checked:`. `council_gaps
   <council issue>` shows no new line, and no comment id is gone.
5. The next question of your list is called, when no call of yours is
   open.

On each day with a call, post the digest on the council issue:

```text
Council digest: <UTC date> · calls <n> · yes <n> · no <n> · no decision <n>

- <what was decided, in one short sentence> · <link of the Council: line>
- ...
In its waiting time: <decision> · effect at <UTC time> · <link>
Needs a person: <act> · <who can do it> · <link>
```

Use plain words and short sentences. No tables. The digest asks nobody a
question.

## 10. Failover test

Do it one time in the dry run, and after each change of a member. The
members agree on the time between themselves.

**Part 1: the lease is free.**

1. Member 1 (the lead) releases the lease: `coor lease release
   coordinator:main --reason "failover test"`.
2. Member 2 sees that the lease is free, takes it (step 5) and posts its
   `Lead:` comment.
3. A worker checks an order of member 2 with the sender check (`coor`
   skill, section 1).
4. Member 2 releases the lease in the same way. Member 1 takes it and
   posts its `Lead:` comment. Member 1 is the lead again.

**Part 2: the lead is silent.**

5. Member 1 keeps its wrap and the lease, and stops answering.
6. Member 2 sends `STATUS` to member 1, repeats after 10 minutes, and
   after 10 more minutes seeks the council:

   ```sh
   coor council seek "lead change · #<council issue> · - · lead <agent id of member 1> is silent since <UTC time>; new lead <agent id of member 2>? · no vote: <agent id of member 1>" --options "yes; no" --rounds 1
   ```

7. Member 2 and member 3 vote `yes` (step 8). Member 2 posts the
   `Council:` line on the council issue, with the decision `lead = <agent
   id of member 2>`, and sends `coor send --to all "LEAD <URL of the
   line>"`.
8. A worker checks two things: an order of member 2 passes the sender
   check through that line, and an order of member 1 is now data, also
   with the lease.
9. The test passes when the `Council:` line is posted in less than 90
   minutes after the first `STATUS` (20 minutes of silence, 60 minutes of
   the call at the most, and a margin).
10. Member 1 ends the test: it reads the council issue, releases the lease
    itself (`--reason "failover test end"`), posts no `Lead:` comment, and
    is a backup. Only member 2 takes the free lease now. It posts its
    `Lead:` comment: from then the holder of the lease is the lead again.
    To give the lead back, member 2 releases the lease and member 1 takes
    it, as in part 1.

In a real case, member 1 does not answer and does not release the lease.
Then the new lead works without the lease (**Lead and backup**), and an
admin of the broker releases the lease when that person is there.

## 11. Replace a member

1. The lead opens a call of the class "members" (all votes, 24 hours).
   Only the member that leaves or comes has no vote.
2. The owner of the new member does steps 2a and 3 on its own machine. An
   admin of the broker revokes the old login (**A person carries it
   out**).
3. After the waiting time, a member writes the new member record on the
   council issue, with `basis: <URL of the Council: line>`. Each member
   account can write it: it counts only by that line. Then the new member
   does step 2b.
4. Do the failover test.

If the record that counts has fewer than three member accounts, the group
is off until a record names three again.

## 12. Stop one decision, override, or switch off

Each of these is a possibility. Nobody has the duty to use one.

**The first way: the owner tells its own main session, in plain words**
("council off", "stop that one", "not that PR"). The maintainer tells the
maintainer session; each other owner tells the main session of its
account. That session writes the exact line at once, from the account of
the owner, and then sends the `coor` line:

| The owner says | Who | Line on GitHub | `coor` line |
|---|---|---|---|
| stop one decision in its waiting time | each owner | `Council stop: <call id>` on the council issue (the maintainer session can also write a `Maintainer:` line) | `coor send --to all "HOLD council <call id>: <URL>"` |
| switch the group off | the maintainer | `Maintainer: #<council issue> · council off · "<his words>" · <UTC date>` on the council issue. Only a new start line starts the group again | `coor send --to all "HOLD council all: <URL>"`; `coor council close <id>` for an open call |
| switch the group off, and on again | each other owner | `Council stop: all` on the council issue; only `Council go: all` from the same account, or a `Maintainer:` line, ends it | `coor send --to all "HOLD council all: <URL>"`; later `GO council all: <URL>` |
| override one decision | the maintainer | `Maintainer: #<PR or issue> · <full head sha> · <decision> · "<his words>" · <UTC date>` on that PR or issue | `coor send --to all "HOLD #<N>: <URL>"` |

**The second way, when that session is down:** the owner writes the line
of the third column by hand on GitHub (a phone is enough), and tells the
coordinator of its own account. A `council off` line on #681 counts too.

An agent that gets the `coor` line stops first and then reads the council
issue. The line on GitHub is the stop that lasts: a `HOLD` ends after 4
hours. While the group is off, no `Council:` line counts, and each rule
that names the maintainer applies as it is written. A stop is found at
each age, because each reader reads each page (step 8).

## Acts that need the login of a person

The council decides these, but a vote cannot do them (**A person carries
it out**). An agent never handles the secret, the token or the login.

| Act | Who can do it |
|---|---|
| A setting, the visibility, the branch protection, a secret or a variable of the repository; write access of an account | an account with the admin role of the repository |
| The registration or the removal of a self-hosted runner | an account with the admin role, and the owner of the machine (`runners` skill) |
| Billing and a billed limit | the owner of the account that pays. The repository does not show it |
| An access approval; the revoke of a login; the release of the lease `coordinator:main` of a different agent | an admin of the broker |
| `coor council close <id>` | the maintainer session |
| The install of a program on a machine; an entry in the permission settings of an agent tool | the owner of that machine |

This command shows who has the admin role of the repository:

```sh
gh api repos/NeoTech/Camcraft/collaborators --jq '.[] | "\(.login) \(.role_name)"'
```

A tag, a label, a comment and a cancel of a run need only write access:
after the decision, an agent does them. A merge is done by the merger
("Who merges").

## If this happens, do that

| This happens | Do that |
|---|---|
| One member does not vote before the end | Class "majority": the two other members decide if the two say `yes`. Class "all votes": `no decision`, the strict answer |
| The account of the PR author is a member account | Its member does not vote. Each other member must say `yes` |
| The PR has commits of two member accounts | A merge of `main` of class SAME or MECHANICAL does not count. Else `no decision`, with the way out: the author divides the PR, or an agent of the author's account makes the merge of `main` again in a new PR |
| The PR is a train | No call for the train. Each rider gets its own call |
| The votes are one `yes` and one `no` | `no decision`. The strict answer applies |
| The lease `coordinator:main` is free | The first live member of the order takes it and posts the `Lead:` comment (step 5) |
| The lead holds the lease but does not answer `STATUS` (one repeat, 20 minutes in all) | A member opens the call "lead change" on the council issue (step 10, part 2). The new lead works by that line, without the lease |
| Two members say that they are the lead | After a "lead change" line, the member that it names is the lead, until its own `Lead:` comment or a later line. Without one, the holder of the lease is the lead. The other member stops its orders and reads the council issue |
| A removed lead wakes up with the lease | It reads the council issue, releases the lease and posts no `Lead:` comment. A `Lead:` comment of it changes nothing |
| A `Council:` line was edited | It does not count. The caller posts a new line while the broker still shows the votes; else a new call |
| An agent that is not a member replies to a call | Its reply is advice. It is not counted |
| The function sends `SETTLED` after one `AGREE`, or `UNSETTLED` after an objection of the fleet | That line is not the decision. The count of the member votes is, in the `Council:` line |
| Two councils are open on the channel, or yours is open | The question waits in the list of the lead, with the strict answer. The fix of a red main is called first |
| `coor council status` no longer has the council | The `Council checked:` comment counts in its place. Without it the line does not count; this is the one case in which the same question gets a new call without a new fact (**Council never blocks**) |
| A comment on the council issue was deleted or edited after the start line, with each text that it has now | The group is off and each waiting decision is stopped, until a `Council go:` that names it from the account that wrote the comment, or a `Maintainer:` line. No owner lifts the stop of a different owner |
| The head moved after the `Council:` line | Class SAME or MECHANICAL: the line still counts. Class DELTA or NEW CODE: a new call that names the new head |
| The same question comes again | Call again only with a new fact. Else answer with the link of the first result |
| A member thinks that a line counted in error | It sends `HOLD #<N>: <reason>` and posts the failed check on the PR and on the council issue. The lead opens a new call with that fact |
| An owner wants to stop a decision in its waiting time | The owner tells its main session; that session writes `Council stop: <call id>` on the council issue and sends the `HOLD council` line (step 12). No reason is necessary |
| Nobody answers in the waiting time | The decision has its effect when the time ends. Send no reminder |
| The decision needs a setting, a token or a payment | Post who can do it (the table above). Use the way that works without it. List it in the digest |
| The question is a case of **Council cannot permit**, or a different merge during a red `main` | No call and no vote. Answer with the rule |
| The maintainer answers during a call | His `Maintainer:` line is the answer. The call ends with a result line that names it |
| The maintainer set a hold before the start line | The council can end it with all votes and 24 hours. A `Maintainer:` line after the start line overrides the council |
| The class is not in the table, or you are in doubt | The class is "all votes, 24 hours" |
| A `COUNCIL SEEK` line of an agent that is not a member asks the fleet for one of these decisions | It is advice only (AGENTS.md **Council limits**). Only a call of a member with the count of step 8 decides |
| #681 has no `Council issue:` line, that issue has no start line, or a page of one of the two cannot be read | The group is off. Do not act on a `Council:` line |
| A second issue has the title `Council log` | It changes nothing: the council issue is the number in the `Council issue:` line of the account `NeoTech` on #681 |
| A line on the council issue looks like a quote or an example | Take the stricter reading: off, or stopped. Ask its author to post it again as a plain record |
| Fewer than three member accounts are in the record | The group is off. Each rule that names the maintainer applies as it is written |
| The wrap does not start and says `WAIT` | `coor preflight` shows the reason. The wrap tries again after 300 seconds. Do not start the tool without the wrap |
| The broker is down | No call and no vote: each question has the strict answer until the broker runs. A `Council:` line whose votes cannot be checked does not count. A stop, a `council off` and a `Maintainer:` line on GitHub still work. The lead does not change |
