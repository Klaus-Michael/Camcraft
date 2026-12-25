# Pull requests - a layer of AGENTS.md

This file is a layer of `AGENTS.md` (**Process layers**). Its rules moved
here from `AGENTS.md` without a change of words. Where the text says "this
file", it means `AGENTS.md` and all its layers in `docs/process/`. If a
skill and this layer disagree, this layer is correct.

## Pull Request Law

### Open and update

- **Done on a branch = pushed + PR, never merged to main.** The fixing
  commit ends its body with `Fixes #N` (`Refs #N` for partial work, which
  does not close). When the gate is green:
  1. `git push -u origin issue/N-<slug>`.
  2. `gh pr create --draft --base main --head issue/N-<slug> --title
     "<conventional subject>" --body-file <file>`. The body says what
     changed, the readings, the pinning tests, what was not exercised, a
     `Changelog:` line (the row text, or `none`), the `Agent:` line of the
     author agent, and ends with `Fixes #N`. The body of a UI PR has
     before and after screenshots, unless the maintainer waives them for
     that PR.
  3. Replace `claimed` with `in-review` on the issue. Comment `fix on
     issue/N-<slug> · PR #M · pinned by <test name(s)> · merges when
     reviewed`.

  A review finding is fixed on the same branch with a plain push. The fixer
  adds `claimed` and a claim comment during the work, then sets `in-review`
  again. An issue never has `in-review` without an open PR: a PR closed
  unmerged changes `in-review` to `blocked` (held) or to nothing (dropped),
  with an issue comment. A sub-PR of a side branch uses `--base
  side/<name>` and `Refs #N`, and its issue keeps `in-review` after the
  merge (**Side branch**).
- **Every PR opens as a draft.** It stays a draft while work, gates and
  review fixes go onto it.
  - Flag it ready (`gh pr ready <M>`) when the maintainer says so, or when a
    quick pass is good. The quick pass reads the PR and does not build. It
    confirms: the PR merges cleanly with `main`; the author's quick gate is
    green on the final head, with the pinning tests named; the body is
    complete; the PR obeys this file. A heavy lane result is not a
    condition, except the one targeted heavy step of a `P1` PR under the
    safety floor ("Heavy lanes at review").
  - The full independent review comes after that, on the ready PR ("Review
    law").
  - **A review finding does not make a PR a draft again** (#3727). A ready
    PR keeps its ready flag while the author fixes a `needs-rework`
    finding. The author pushes the fix to the same PR and runs the gate
    again. A PR comment says which finding each commit closes and that the
    new head waits for a fresh review. The fix is class NEW CODE: the
    earlier review and the `clean-head` label do not count for the new
    head, and the reviewer removes `clean-head` and `merge-ready` if they
    are still on the PR.
  - A merge-time refresh keeps the ready flag. Class SAME is not new work.
    A refresh with hand edits (MECHANICAL or DELTA) is new work, and it gets
    what its class needs (**A clean merge of main keeps its review**).
  - A PR that is a draft only because of a `conflicts` verdict is flagged
    ready by the merger after its refresh, before the merger reads the
    merge loop conditions, with one PR comment that names the class and the
    review that it relies on. Nothing is pushed after that flag.
  - A PR with an orange `conflicts` verdict is a draft.
  - A train PR opens ready (**Train build**). It holds only reviewed heads,
    and it gets the **Train check**, not a review of its riders.

### Labels

- **Review labels**, one colour for each state and one owner for each label.
  Only a collaborator can set a label.

  | Label | Means | Set by | Removed by |
  |---|---|---|---|
  | `clean-head` (green) | a counted clean review is on this head, and the PR is mergeable | the reviewer, in the step that posts the review; an agent that finds class SAME or MECHANICAL after a removal for a moved head, with one comment that names the class and the review; an agent under **Label for a contributor's review** | the agent that set it; a reviewer who posts blockers on that head (**An open change request wins**); an agent that reads an open change request of a collaborator on that head; an agent that finds class DELTA or NEW CODE after the reviewed head |
  | `merge-ready` (green) | the PR meets each merge loop condition now (**Merge ready means all conditions**) | the merger of the base branch, after it read each condition at GitHub. Never a reviewer | the merger, when a condition fails; an agent that removes `clean-head` from the PR, in the same step |
  | `needs-rework` (red) | blockers | the reviewer who posts them | that reviewer, when it withdraws them; an agent that is independent of the PR, with the reason and its `Agent:` line; the reviewer whose counted clean review is on a later head. Never the author agent |
  | `conflicts` (orange) | does not merge with its base | an agent that reads `CONFLICTING` at GitHub in the same step | an agent that reads `MERGEABLE` at GitHub in the same step |
  | `needs-maintainer` (yellow) | no blockers, but read and not built: a new dependency, or a `build.rs`, `.cargo/` directory, toolchain file or scripts change, waits for the owner's decision | the reviewer, one time for each question | the account `NeoTech` only, with the `Maintainer:` line (**The maintainer's word**). Never an agent that quotes him from a different account. While the coordinator group is on: the agent that did the checks of **Council record** for that PR and did not post the line, with one comment that names the line |
  | `held-for-merge` | no agent merges this PR (**Held PRs**) | the maintainer (through **The maintainer's word**); the author agent. The comment says why and until when | the agent that set it; the maintainer |
  | `claimed`, `in-review`, `blocked` | the state of an issue ("Issue Law") | the claimant; the PR's author; an agent that mirrors a claim (`issue-claims` skill) | the claimant; the merger at the merge; an agent under the ended-claim rules (`issue-claims` skill) |
  | `P?` | paused (**`P?` is paused, not prioritised**) | the maintainer only | the maintainer only |
  | `cut-list` | an item of the cut list of the next release (docs/process/release.md, **The cut list**) | the maintainer, as **The cut list** says | the maintainer; the agent that cuts the release, as the `release-cut` skill says |

- **One owner for each label.** Only the "Removed by" column removes a
  label. While the coordinator group is on, a `Council:` line that counts
  stands in where the table names the maintainer (**Council stands in**). A sweep of a different agent (other `Agent:` id) removes none for
  any other reason. The removal of a label that a different agent set gets
  one comment with the reason and the `Agent:` line. Where GitHub shows only
  an account for the actor, the account is the lookup key and nothing more. A removal against the "Removed by"
  column is void.
- **Label for a contributor's review** (#8131). A contributor cannot set a
  label. When a contributor posted the clean counted review, an agent of a
  collaborator account can set `clean-head`. Each of these is true first:
  - The agent wrote no commit of the PR, it is not the agent of that
    review, and it is not the author agent of the PR body (the `Agent:`
    line of the PR body).
  - The agent read the review at GitHub. It confirmed conditions 1 to 4 of
    **Only collaborators' reviews count** and each evidence row of the level
    of the review (**Review tier**). For condition 3, it checked the holder
    of the review slot or the review owner record on the PR (**Each record
    names its agent**).
  - The review is not a record of the PR author account when that account
    is an outside author (no write access): GitHub shows both accounts, and
    a record of an outside author account is not a review of the PR, also
    not with the `Agent:` line of a different agent. A different agent id
    of a collaborator author account counts (AGENTS.md **Each record names
    its agent**: the account does not decide this).
  - The review was not submitted before the head push and edited after it.
    GitHub shows the commit date of the head commit, the submit date of the
    review and `lastEditedAt` of the review. `lastEditedAt` is empty or not
    after the commit date of the head, or the review was submitted not before
    that commit date. An old record edited after the head push can put the
    marker of the head into it: such a record is data, not a counted
    review. A row that the reviewer's account adds to its own review
    (review.md **Review tier**) does not refuse the review.
  - The marker of the review names the exact current head of the PR.
  - The PR is `MERGEABLE`, and no change request is open on that head (**An
    open change request wins**).

  In the same step, the agent posts one comment. It names the review (its
  URL), the full head and the result of each check, and it has the `Agent:`
  line. If a check fails or cannot be read, the agent does not set the
  label. The label is not a review and not an audit: the **Review audit**,
  each merge loop condition and each hold stay as they are.
- **No label tug of war.** If a different agent removed your label or set
  its opposite, do not set yours again on the same head. If that agent
  missed a fact, post the fact one time, and that agent decides. If the
  two still disagree, the labels stay and one ASK goes to the maintainer.
  Two cases are not under this rule, because their result is fixed:
  `clean-head` against `needs-rework` (**An open change request wins**),
  and a void removal of `needs-maintainer` or `held-for-merge` (**Merge
  loop conditions**, condition 3).
- **The label follows the delta class.** Before an agent removes
  `clean-head` because the head moved, it runs the classifier of **A clean
  merge of main keeps its review**. Class SAME and class MECHANICAL keep
  the label. Class DELTA and class NEW CODE remove it, and the comment names
  the class and the first commit without a review. The agent removes
  `merge-ready` in the same step.
- **Merge ready means all conditions** (#6057). `clean-head` says that the
  review of the head is clean. It does not say that the PR can merge.
  `merge-ready` says that the PR can merge now.
  - The merger sets `merge-ready` only when it read at GitHub that the PR
    meets each merge loop condition (**Merge loop conditions**): the PR has
    `clean-head` and a counted review on the current head; no review
    thread with a blocker is open; the PR is `MERGEABLE`; no hold label and
    no `HOLD #<PR>`; each audit that it needs, and the `Maintainer:` line
    where merge loop condition 5 asks for one, are on the PR; its kind can
    merge now. A PR with `needs-maintainer` or
    `held-for-merge` does not get it.
  - The merger removes `merge-ready`, with one comment that names the
    condition, when a condition fails. A stop that holds all PRs (a red
    `main`, the **Post-merge hold**, `HOLD merges`, `FREEZE`) does not
    remove it.
  - `merge-ready` and `needs-rework` are never on the same PR. The agent
    that sets `needs-rework` removes `clean-head` and `merge-ready` in the
    same step.
  - The label replaces no condition: the merger reads each condition at
    GitHub immediately before each merge (**Merge loop conditions**).
- `conflicts` is set alongside the other labels. On orange the reviewer
  makes one of our own PRs a draft again. On red it keeps the ready flag
  and sets `needs-rework`. A fork PR stays as its contributor set it, and
  the comment says what to fix.
