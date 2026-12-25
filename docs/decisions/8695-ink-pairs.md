## #8695 - Ink pairs that were too near each other after the selection and rapid colours

**Decided.** Every pair of the table of the review is in the gate (`must_distinguish`,
`must_distinguish_on_ground`, `every_pair_of_the_ink_table_clears_the_floor`) and holds the
floor of 20 (CIEDE2000, as the eye of the mode sees it), or differs by form.

- **Kept:** the selection blues (`sel_face`, `sel_edge`) and the rapid ink (near-white on the dark
  ground, near-black on the light ground, grey for protan and deutan on the light ground).
- **Moved (colour-vision sets and the faded rapid):** the open boundary, the include boundary
  and the direction arrow of protan/deutan and tritan on both grounds, and the faded rapid of
  the operations that are not selected (`rapid_others`) on both grounds. The values are in
  `theme/verdict.rs`; the numbers of the pairs are in the pull request.
  The faded rapid is a pale sand on the dark ground and a brown on the light ground, in
  every mode: the faded blue was 14 from a selected part, and the light-ground blue of protan and
  deutan was 5 to 8 from the selection.
- **By form, not by ink: the rapid against the part's own edges and wire.** No ink keeps a
  near-white or near-black rapid 20 units from the grey wire (13.5 on the dark ground, 12 to
  14 on the light ground) or from the shaded edge (7.4 on the light ground, 1.7 for tritan). The
  rapid is a dashed line, all of it: the wide-line shader cuts the dashes in pixels (a dash is 4
  line widths and a gap 3, from the start of the segment; the start cap is part of the first
  dash, so a short segment keeps one dash and a segment seen end-on stays a dot). The flag is the
  sign bit of the red channel of the move's ink (`viewport::dashed`; negating a float is exact, so
  the ink reads back the same to the bit with `ink_of`), which `segment_bytes` writes as a start
  alpha of 254. The CPU lists stay one segment for each move, so the vertex budget and the cache
  do not change. The key card's sample is dashed too. The rapids of the other operations are
  dashed the same way. *Dropped:* to change the wire and the edge inks (they are the part's own
  look and every mode shares them); dashes made on the CPU (a move of 20,000 rapids would be many
  times the vertices); a halo.
- **Limit:** the refusal ghost of a refused post draws its own lines and stays solid.
- **Floor against the ground:** the faded rapid is the ink at 0.45 of itself over the dark
  ground (`ground_ink::dimmed`), so even white cannot read 3:1 there (2.6:1 at best on the kit's
  dark ground). The gate holds it at 2:1 on the dark ground and 3:1 on the light ground; the
  include boundary, the open boundary and the arrow hold 3:1 on both. *Dropped:* to raise the
  0.45 (it is the order of the paths of #7557).

**Three small points of the review:** the comments of `theme/verdict.rs` no longer speak of a
blue rapid; the stock comment in `colorvision.rs` says 0.70 for selected stock;
`the_selection_contrast_table` asserts the floors it prints (the plain stock tint and the
selected face against the not-judged grey are named exceptions).

**Cost to change later:** the inks are rows of one table; the dash is three constants.
