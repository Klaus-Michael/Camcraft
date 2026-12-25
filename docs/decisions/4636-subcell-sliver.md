## #4636 - Path kernel: a sliver of any width between two cuts reads load

**Decided.** Three changes in the load law (`crates/pathkernel/src/load/law.rs`),
on top of the sub-cells of #4615.
1. `Stock::clear` clears a sub-cell only when the whole sub-cell is in the
   tool disc. The disc is convex, so the shorter of its chords on the two
   edges of a sub-cell row holds the whole sub-cells (`sqrt` only).
2. `Stock::engagement` still reads one point for each degree of the front
   arc. Where two points in turn see no material, it also reads each sub-cell
   that the segment between them touches. Material there counts as one degree.
3. The cell side keeps the cell count at most `MAX_CELLS` (4e6), with the
   margin cell and the rounding up of each side included. So one raster holds
   at most 32 MB (`MAX_RASTER_BYTES`). A caller that reads its raster one time
   (`LoadControl::None`, the link read) gives the raster away, and no copy is
   made. The modes that read one raster many times hold one copy more.

**Why.** Two gaps lost a sliver. With the centre rule of #4615, a sliver
narrower than one sub-cell (h / 8) can lie between the sub-cell centres, and
the two cuts clear it. The audit of PR #8221 found the second gap: the points
of the read are about 0.018 mm apart (r = 1 mm), so a kept sliver narrower
than that can lie between two points (73 of 81 reads were zero). Each of the
two changes alone leaves reads at zero load. With both, each place outside
all discs keeps its sub-cell, and the edge cannot pass over it.

The read can be too high by at most one sub-cell at the rim of a cut (D / 320
at the default cell), and not too low. #4615 rejected this rule at the cell
level for a bias of about 0.7 cell. At the sub-cell level the bias is 8 times
smaller. The segment read adds a degree only between two empty points, so it
changes no read of a contact arc that the points see.

The old cell side `max(r / 20, sqrt(w t / MAX_CELLS))` did not count the margin
cell and the rounding up, so a long and thin box went above `MAX_CELLS`.

**Source.** Changes 1 and 3 are a port of commits `35d4b11882` and
`84cc415962` of `side/path-kernel` (PR #4997). Change 2 is new.

**Dropped.**
- "Unknown engagement" for a sliver below the raster step: the raster now
  keeps the sliver, so the read can say that material is there.
- More points on the arc: the gap gets smaller and does not close.
- More sub-cells (16 x 16): 4 times the memory, and the same two gaps at a
  smaller width.
- A read with no copy for the modes that read one raster many times: an undo
  log of a full pass is about as large as the copy.

**Moved readings.** Measured with #4555 (PR #8204) and #4615 (PR #8221) in the
tree. The cause is change 1: with change 2 off, the readings are the same.
- `k3_load`, disc Outside with constant engagement: [348, 122, 0] to
  [350, 122, 0]. The unnamed count stays 0 and the worst angle stays.
- `link_load`, places above the limit: "disc, material round it" Inside 10 to
  11 and Outside 201 to 202, "dog bone, material round it" Inside 10 to 11.
  The full-width approach stays the one place on the dog bone.

Each other K3 and link reading keeps its value.

**Cost to change.** Local to `law.rs`. A reader's stock that is narrower than
one cell is a different gap (#4555, PR #8204).
