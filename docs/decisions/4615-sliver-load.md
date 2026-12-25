## #4615 - Path kernel: sub-cells keep a sliver between two cuts

**Decided.** Each raster cell of the load law (`crates/pathkernel/src/load/law.rs`)
holds 8 x 8 sub-cells in one `u64`. `Stock::clear` clears each sub-cell
whose centre is in the tool disc, one sub-cell row at a time across the
chord of the disc (`sqrt` only). The read tests the sub-cell that holds the
read point. The reader's stock still sets whole cells. The cos and sin of
each whole degree come from a fixed rotation table (`*`, `+`, `-` only),
also for ae/D = (1 - cos phi) / 2.

**Why.** A sliver narrower than one cell falls between the cell centres and
both cuts clear it. The centre rule at the sub-cell level keeps a sliver
wider than one sub-cell (h / 8, D / 320 at the default cell) and stays
unbiased: it is the same rule as before, at a finer step. The issue rejects
the conservative rule (clear only cells fully in the disc) for its bias of
about 0.7 cell on each read. IEEE `sqrt` and the rotation table give the same
raster and the same ae/D on each platform. `hypot`, `sin` and `cos` of `libm`
do not (#4606). This port is the fix of commit `f3d603dfe6` on current
`main`. It does not add the boundary marks of #4555.

**Dropped.**
- A "partly cleared" bit for each cell: it cannot tell if two discs together
  cover a cell. A read of it biases each rim read upwards.
- A finer cell (`CELLS_PER_R` 160): 64 times the cells and the clear cost.
- A sub-cell sample of the reader's stock: 64 reader calls for each cell.

**Cost to change.** The raster is 8 bytes for each cell (32 MB at `MAX_CELLS`).
A sliver narrower than one sub-cell is still lost (#4636). More sub-cells need
a wider word or more words for each cell.
