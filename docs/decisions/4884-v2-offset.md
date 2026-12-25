## #4884 - 2D Offset on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, 2D Offset plans with the offset rings of the
  V2 2D Pocket (`pocket_v2`, Waterline). The old planner stays the default,
  and its arm is not edited. The post is held.
- **Why the rings.** The open question 1 of `4895-c3-pocket-recipes.md` asked
  what 2D Offset runs: offset curves with a count, or the rings. The accepted
  design gives it the base strategy "offset rings" (`path-kernel-k0-rev3.md`
  1.2). The old planner does the same: it clears the area with the Waterline
  rings, and the operation has no offset count. So no new kernel stage is
  needed. Dropped: a stage for a count of offset curves, which no field of
  the operation asks for.
- **No kernel change.** `PocketKind::Offset2d` of the kernel recipe still
  refuses by name; no caller asks it.
- **The refusals name 2D Offset**, also those of the shared ring planner.
- **Sharp inside corners.** An outline with a sharp inside corner (a rectangle)
  is refused by the kernel stages, as for the 2D Pocket
  (`7786-v2-pocket.md`).
- **The levels start at the true stock top**, as for the 2D Pocket (#7793).
- **Start side:** Auto only. Inside starts at the walls of the islands, and
  V2 plans no islands yet (#7791). Outside needs an entry at the outer
  boundary. Both are refused by name. The law "each start side cuts the same
  set of rings" (item 1 of the comment of 2026-12-22) comes with them.
- **Pass link** (item 4 of the same comment): V2 reads the link that the
  operation states and changes no stored value. A keep-down link that is not
  proved lifts with a named reason, as for the 2D Pocket (#7796).

**Open in this issue:** the start sides, the start and exit picks, and the
entries other than the helix.
