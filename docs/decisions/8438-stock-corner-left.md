# docs/decisions - 8438

## #8438 - A stock corner is the material that is left

**What was decided.** One reader, `app::stock_corner`, is what a stock
corner is measured from. A setup's own stock stays
`model::stock_world_aabb_for`. A setup that takes what an earlier setup
leaves (`StockSource::FromPrevious`) never reads its own block (which
may be an un-updated `CopiedStock` clone): uncut and cut alike, it
reads `held_stock::rough` and then `Held::whole`: the axis-aligned box
of the material still standing, in that setup's frame. A film thinner
than `held_stock::TOL` (0.02 mm) is not material. `holding_bounds` is
not used: it keeps that skin and the raw sides. `held` (the jaw fit)
is not the reader: it refuses a body whose side faces are known only to
one grid cell, and that cell is the column sim after a cut. `rough`
keeps the cell and still names a walk the sim will not do.
`box_or_block` is not used: an unknown carry must not become the raw
block.

When the stock sim cannot say what is left, the refusal is the sim's own
words and the raw block is not used. The Work zero page, its footer, the
Setups box panel and the Issues card share one cache on `State`, keyed by
the command history and the document edit revision, so a frame does not
run the program sim. A stored work zero off that material box, or at a
point of the box where a cut or hole removed all material, is one Review
row in Issues with the distance to remaining material (and a `note` from
`set_wcs`), its fix opens the work-offset page, and `setup_origin` does
not call a corner without material a stock corner.

The PR body uses `Agent: m3-grok · mkinney`. The 2026-12-14 grok cap asked
for a line `Agent: grok`. The kit line is the later rule for this agent,
and a second Agent line would be a second claim. This file records the
conflict. `Fleet-bug: yes` is on the PR.

**Why.** A faced top at Z18 was still read as the raw top Z20, so the next
face posted `Z-3.` instead of `Z-1.`. A contour that ends on the stock
bottom leaves a skin of no thickness, and that skin kept the raw corner
inside the incoming box. The operator touches the corner that is really
there. Measured on main `8384d13`, and still the bug at this branch's
base `535755d4`. The pinning test was not executed against that unmodified
tree: the reader was written before the test was registered.

**What was considered and dropped.**
- *Changing `stock_world_aabb_for` for every caller* - dropped. Callers
  that want the raw envelope (a setup's own stock, an uncut block) stay.
- *Using `holding_bounds`* - dropped. It widens side faces and keeps a
  zero-thickness skin, so a cut-away corner stays inside the box.
- *Using `held` for the corner* - dropped. It refuses the one-cell body
  the column sim leaves, so the corner the operator touches would be a
  refusal. The vise fit still uses `held`. `rough` is the same stock
  without that refusal.
- *Using `Body::positive_bounds` at 1e-6 mm* - dropped once `held_stock`
  landed on main (#8400). Two readers of the material that is left would
  be a second source of truth. The film law is now `held_stock::TOL`.
  The unused functions were removed in the quick-pass fix.
- *Comparing the volume to the box volume to detect "nothing cut"* -
  dropped. A cylinder's volume is not its box, and a hole in the middle
  does not move the outer corner.
- *Running the sim on every frame of the Work zero page* - dropped. The
  page, the footer and the Issues card read the cached box.

**What it would cost to change later.** The call sites are the Work zero
grid (`interact::anchor_reference`), `set_wcs`'s stock point, `OriginAt::StockBox`,
the Setups box panel, the origin words, a hole pattern's default top, and
the V-carve bottom guard. The film cutoff is `held_stock::TOL`.
