## #8472 - a contour that a "Do not touch" item trims keeps its tabs

**Chosen.** On a tabbed level of the 2D Contour the ring is first cut at
its tabs, with the same tab fit as without an item. Then each cut between
two tabs is trimmed at the item. Before, the bare ring was trimmed, and its
open pieces ran through all the tabs. A piece of a tabbed level has no
lead-in and no lead-out: it starts and ends beside a tab or the item, where
the levels above left the stock at its full height (the rule of #8369), and
the tab fit did not measure a lead there. The notes of #8369 say so.

**Why.** The tabs hold the part. In the input of the issue the user asks
for 3 tabs and got none, and no note said so.

**Dropped.**
- To refuse the operation by name: a clamp beside a part with tabs is a
  usual job, and a safe path exists.
- To warn only: the part would still be cut loose.

**Moved readings.** A 2D Contour with tabs and a "Do not touch" item. A
cache made before reads Stale once. No committed example has both.

**With #8397.** A piece that runs over standing stock is cut one stepdown at
a time. On a tabbed level those passes run on the piece between two tabs, so
they do not cut a tab. `contour_avoid_ring_depth` pins the depth with tabs.

**Cost to change later.** Low: `tabbed_pieces` and `piece_leads` in
`machining2d/contour_avoid_piece.rs`.
