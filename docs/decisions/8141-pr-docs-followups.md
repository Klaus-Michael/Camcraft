# 8141 - pull-requests.md follow-ups from #8138

## #8141 - name the condition 3 evidence check and keep the exact-head limit pending maintainer word

**What was decided.** In **Label for a contributor's review**
(`docs/process/pull-requests.md`), bullet 2 now states how the labeling
agent confirms condition 3 (independence): it checks the holder of the
review slot or the review owner record on the PR (**Each record names its
agent**). The exact-head limit (`The marker of the review names the exact
current head of the PR.`) stays unchanged.

**Why.** PR #8198 (#8139) already addressed the outside-author account check
and the edit-after-push check from `#8138` review comment `r5013939088`, but
it did not add the review slot holder or review owner record check that
merge loop condition 2 uses. Adding that check closes `r5013939088` and
tightens the rule without loosening any requirement.

Review comment `r5013939118` noted that the exact-head limit can strand a PR
when `main` merges cleanly (class SAME or MECHANICAL) after a contributor's
clean counted review and before `clean-head` is set, because **One review
for each head** stops a new review and the table's SAME or MECHANICAL entry
applies only after a removal. However, the exact-head limit directly
implements the maintainer's order of 2026-12-22 ("on the exact head"), and
`r5013939118` explicitly asked to keep the limit now and put the question to
the maintainer.

**What was considered and dropped.**

- Widening the exact-head bullet to accept class SAME or MECHANICAL merges
  after a contributor's counted review. Dropped because it loosens a process
  rule that follows the maintainer's order; only the maintainer can approve
  that widening.
- Leaving bullet 2 unchanged after #8198. Dropped because #8198 did not name
  the review slot holder or review owner record check requested in
  `r5013939088`.

**Cost to change later.** Low. If the maintainer approves allowing class
SAME or MECHANICAL merges before `clean-head` is first set on a
contributor's counted review, a small follow-up PR with a `Loosened rules:`
list updates the exact-head bullet and the `clean-head` row of the label
table.
