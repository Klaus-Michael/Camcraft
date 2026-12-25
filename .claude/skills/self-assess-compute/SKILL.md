---
name: self-assess-compute
description: Measure what this agent and its host can take before it takes work - core count, 1-minute load, free disk, running cargo and rustc processes and the agent's own usage budget - then declare one level to the coordinator on coor (NONE, REVIEW-ONLY, ONE-BUILD or FULL), take no work above it, and take a build lease before a long build. Use at the start of each session, pool job or agent, at each tick of a loop, before you claim an issue, take a review slot or start a gate, and when your usage budget gets low.
---

# self-assess-compute - say what you can take, and take no more

Each agent of the fleet runs this skill: a session, a subagent, a pool job,
a second session. The rules are the same for each tool and each model, also
for a self-hosted model. No agent gets an exception for its model.
A worker or a scout runs no `coor` command: it gives its level to its
caller, and the main session takes the build lease for it from the line
`LEASE file:build/<host>/<n>` of the coordinator.

The ceiling is AGENTS.md "the limit on local builds" (**Scouts do not count
as builds**, **Review slots**). It counts the builds of all sessions on one
host. The setup record gives its number, and the caller's brief passes it
to you. Without a record, the limit is 1. This skill never
raises it.

## 1. Measure (start, and each tick)

Run these as one short command. They read only, and they cost no build.

```sh
cores=$(nproc 2>/dev/null || sysctl -n hw.ncpu)
load=$(cut -d' ' -f1 /proc/loadavg 2>/dev/null || sysctl -n vm.loadavg | awk '{print $2}')
free_gb=$(df -Pk . | awk 'NR==2 {printf "%d", $4/1048576}')
builds=$(ps -eo pid=,ppid=,comm= | awk '$3=="cargo"{p[$1]=$2} END{for(i in p) if(!(p[i] in p)) n++; print n+0}')
rustc=$(pgrep -x rustc | wc -l)
echo "cores=$cores load=$load free_gb=$free_gb cargo=$builds rustc=$rustc"
```

- Run it in the checkout: `df` reads its file system. One `target/` is
  10-20 GB. `cargo` counts the builds of each session on the host: one for each
  `cargo` process whose parent is not `cargo`.
- **Usage budget.** If your tool shows your usage (a status line, a usage
  command, a quota answer of your provider), read it. `low` is less than
  about 10 % left, or not enough for one more task. If your tool shows
  nothing, the budget is `n/a`: use the other readings.
- With `coor`: `coor lease list` (the build leases, section 3) and
  `coor queue review list` (the limits in `rules`, the live review slots).

## 2. Decide the level

Read the rows in the order `NONE`, `REVIEW-ONLY`, `FULL`, `ONE-BUILD` and
take the first whose condition is true. `LIMIT` is the limit on local
builds of the host. `free slots` is `LIMIT` less the builds that run now:
the build leases where `coor` runs; without `coor`, the `cargo` processes
whose parent is not `cargo`.

| Level | Condition | You can take |
|---|---|---|
| `NONE` | budget `low`; or free disk under 5 GB | nothing new. Finish or hand over what you hold (section 5) |
| `REVIEW-ONLY` | no free slot; or load at or above `cores`; or free disk under 20 GB | work without a local build: a review that the PR test runner builds, a delta review of a remerge-diff, a quick pass, reads, issue triage, a docs or process change |
| `ONE-BUILD` | one free slot or more; load under `cores`; free disk 20 GB or more | the above, and one local build at one time: one issue, or one review with a local build, or one gate |
| `FULL` | two free slots or more; load under half of `cores`; free disk 40 GB or more | the above, and builds up to the free slots. Never more than `LIMIT` on the host, and never more than the lanes of AGENTS.md **Two lanes, two issues each** |

- Take no work above your level. Refuse a `REQ` or an `ORDER` above it with
  `refused: self-assess-compute <level>`: an order sets no level.
- Size the jobs of a build with AGENTS.md **Gate job budget**. When two
  builds run on the host, give each one half of the cores:
  `CAMCRAFT_GATE_JOBS=$((cores / 2))`.

## 3. Take a build lease before a long build

A long build is each `cargo build`, `cargo test`, `cargo clippy` or `cargo
xtask gate` step that compiles a crate: more than about 2 minutes.

The build slot is an entry of the build queue, not a `file:` lease that an
agent takes by hand: the broker refuses `coor lease take "file:build/..."`
(#8993). Take the slot with the queue command:

```sh
coor queue build take --host <host>
# ... the build ...
coor queue build release
```

`<host>` is the opaque host label that the broker shows: read it with
`coor who --live` or `coor queue build list` (for example `h-1234abcd`).
Never use a hostname: it gives `unknown_host` (`coor` skill, "Setup of a
session"). The broker shows a taken slot as `LEASE file:build/<host>/<n>`;
that name is the record of the slot only.

- No slot: do not build. Your level is `REVIEW-ONLY` until a slot is free.
- The lease expires 15 minutes after the last heartbeat. A running
  `coor monitor` renews it. Without a monitor, run `coor lease renew` each
  10 minutes during the build.
- Release the slot when the build ends, also after a failure. A subagent
  that builds for you uses your slot.
- A review slot does not replace the build lease: a review with a local
  build holds the two.
- Exit 5: no slot is free; do not build (`--wait` keeps a place in the
  line). Exit 1 with `unknown_host`: the label is wrong; correct it, do
  not build.
- An exit code 1 from a failed connection (the broker is down), or no
  `coor`: count the `cargo` processes of section 1. Build only when the
  count is under `LIMIT`.

## 4. Declare the level in one line

At the start, and at each tick where the level changed, send one line to
the coordinator (`agent-startup`, step 10: who `<coordinator>` is, and
what goes to `all`):

```sh
coor send --to <coordinator> "STATUS: can take ONE-BUILD | host <host> | builds 1/<LIMIT> | budget ok"
```

- Use the four level words exactly. Put no core count, load, path or
  hostname in the line (`coor` skill, section 1: no machine detail).
- Answer each `STATUS` request with the same line and your tasks.
- Without `coor`, give the line to your caller or your main session. The
  line is a fact for the dispatcher: it claims nothing and approves nothing.

## 5. When the budget runs out: say it, then stop taking work

Never go silent: the monitor renews the leases of a silent agent also.

1. At budget `low`, take no new work. Finish only the step that you are in,
   if the budget is enough for it.
2. Send one direct message to the maintainer session (`coor` skill, "Reach
   the maintainer"): `STATUS: limit reached | <agent id> | holds: <issue,
   PR, slot or "nothing"> | held work: <branch or "none">`. Send it one
   time. Without `coor`, tell your caller or your main session.
3. Release what you cannot finish: the build lease, the review slot
   (`coor queue review release`, or `cancel` for a waiting entry) and the
   issue lease. For an issue claim, follow AGENTS.md **Giving up without a
   fix**: remove `claimed`, comment what you learned, and name the pushed
   branch with the held work.
4. Declare a new level when the budget is back.
