## #8553 - Keep down in a near-net casting: the lifted dive reads the stock solid

**Decided.** A lifted keep-down ring-to-ring dive (`contour_pass_floor::lifted_dive`)
is posted where this path cleared the full tool disc at the lead-in `e2` down to
one stepdown above the level (as before), or, with the setup's stock solid known,
where each part of that disc is so cleared or has none of the stock solid above
that height (`contour_dive_open::dive_open`). The grid cover is the one of
`plunge_law::disc_cleared`, with the stock as cast as a second witness: the path
only removes material, so where the casting never stood above the height there is
no stock to meet. `cut_above` is unchanged: the link between two bodies still
lifts, since the way between them can cross higher stock.

**Why.** In the issue's case (two stepped bodies in castings to Z 7, Outside, D6,
stepdown 3) the base rings start at Z 6 and the link lifts. At Z 6 the dive's disc
has 1 mm of casting and no cut; at Z 3 the disc stands partly over the level-6
sweep and partly over air past the casting. Neither the cut alone nor the solid
alone proves the disc; the two together do. The path is now posted, and a height
grid of the castings reads every move at most one stepdown deep
(`tests/contour2d/contour_keep_down_casting.rs`). A disc over stock that no cut
opened is still refused by name (`KEEP_DOWN_DIVE_REFUSAL`).

**Dropped.**
- A test of the ring's own first level (`rzi == 0`) in `cut_above` or
  `lifted_dive`: the stock start reads only the ring's touch area, a ring without
  a stock solid can start at its own slice with a lead outside the cut cover, and
  it does not hold at the lower levels (the Z 3 dive above).
- Proving the straight feed between bodies from the stock solid (a corridor test
  in `cut_above`): more geometry, and the issue asks to keep the lift. It also
  stays off the first-level line that #8596 changes.
- A predicate argument for `plunge_law::disc_cleared`: that file is over the
  400-line limit already; the new module keeps the law local to the contour.

**Cache stamp.** None. The change only drops a refusal note where the new proof
holds; every posted move is the same as before, so no cached `Ok` path changes.
A saved refusal of such a case stays a visible refusal until the user
regenerates: the safe direction, so the #3704 stale salt is not needed.

**Cost to change.** One module (`contour_dive_open.rs`) and one call; dropping it
brings back the refusal, never a deeper cut.
