## #7775 - V2 2D Contour: the outside contour

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans the outside of the
picked walls (Outside, and Auto that the picks read as Outside), climb only.
Cutter compensation on an outside contour stays refused by name. Conventional
milling followed in the second part (`7775-v2-contour-conventional.md`).

- **Kernel, the finish stage.** The laps are the wall loops of the
  cutter-centre area, never a loop on the stock outline
  (`PlanarRegion::stock_edge`). An inside region has no such loop, so the
  inside contour does not change. For an outside region the part is a hole
  of the area: one lap round it, clockwise.
- **Kernel, the contour recipe.** `RECIPE_CONTOUR_OUTSIDE` is gone: the
  recipe takes `MaterialSide::Outside`. The region stage builds the area
  (stock minus the part grown by the tool radius) and refuses by name with
  no stock (`NEEDS_STOCK`).
- **The direction.** Clockwise round the part keeps the part on the right
  of travel, which is climb with M3 (G41 side, tool left of the part; Smid,
  CNC Programming Handbook, 2003). That is the rule the finish stage
  already uses for an island. The note of `4895-a9-contour-recipe.md`
  ("the wrong way for climb") read it the other way. It is corrected there,
  and question 4 of that file is answered by this one.
- **The leads.** The leads turn into the area, here into the band round the
  part, and must lie in what the passes cleared, as on the inside. The
  finish rule "in cleared material" holds because V2 contours only after a
  roughing (`V2_NOT_ROUGHED` otherwise).
- **Motion.** `contour_v2` takes a `ContourJob`: the walls, the stock
  outline and the passes. For an outside contour a pass counts where it
  cuts outside the walls and inside the stock. A move that leaves the
  stock proves nothing and is left out, as a move above the level is.
- **App.** `v2::contour` resolves Auto from the picks: Inside, Outside, or
  the picks' own reason when they do not decide. An outside contour without
  stock is refused by name. `generate` hands the stock outline, sliced from
  the stock facets in the frame of the walls (the rotated WCS too), on the
  one V2 line; `generate.rs` gets no new line.

**Laws.**
- Kernel: `contour_recipe_an_outside_contour_laps_the_part_wall_clockwise`
  (one lap, an island, at the tool radius, clockwise arcs, the leads off the
  part) and `contour_recipe_an_outside_contour_without_stock_is_refused_by_name`.
  With the finish lapping each loop again, the first goes red (the stock
  corner).
- Motion: `a_roughed_round_part_gets_a_clockwise_lap_round_it_on_each_level`.
- App: `planner_compare::outside`, a round boss on a round plate in round
  stock, roughed by a 2D Pocket of the floor: no gouge and no rest at the
  wall on the old planner and on V2, no gouge cell in the simulation; and
  the adapter's refusals (no stock, undecided Auto).

**Limits.** A roughing with a sharp corner (a square pocket ring) gives a
swept area whose edge leaves the cuts at the corner, refused by name
(`V2_NOT_ROUGHED`); that is the corner gap of #7776, not of the side. A
pass that runs past the stock outline counts only inside it. A part nearer
to the stock edge than the tool radius is refused by name
(`RECIPE_CONTOUR_NARROW`): the wall and the stock outline are then one loop of
the tool-centre area, and a lap of it ran along the stock edge and left up to
8.2 mm of wall uncut with no note (audit of `d4a8a5abdc`). The check is in the
recipe: a wall loop with a vertex on the stock outline. Two picked parts
nearer to each other than the tool diameter get one lap round the pair: the
walls in the gap stay uncut, with no note yet (#8495; no gouge).

**Considered and dropped.**
- Lapping the stock outline as well: it cuts nothing of the part and its
  lead would leave the stock.
- Grown room (cuts allowed outside the stock): the finish then judges
  cuts it cannot place; the stricter rule refuses by name.
- Conventional milling in this change: the leads turn left in the finish
  stage, so a reversed lap needs leads that turn right and a G42 span; it
  is the second half of #7775.

**Refresh with #7776 (corner places).** #7776 gives the finish the convex
corner places of the clearing region of the inside. The V2 contour now reads
the region on the job's side (outside: with the stock in the bounds) and
drops each place whose vertex is on the stock outline
(`PlanarRegion::stock_edge`): the outside lap never runs there, and the
finish refuses a place that stands at no corner of a lap. Pinned by the
square-stock outside test (`contour_v2_side_tests.rs`), which is refused at
the stock corner without the filter. Dropped: a place for each stock corner
(no lap reaches it).

**Rework of the review of `9809be4f60`.** V2 plans the Linear lead since
#8182, so the seeded outside contour gets to the refusal "needs the wall
roughed first". That refusal now ends with the switch to turn off too, as
each other refusal of the V2 contour does; the text is one constant. The
ui test `a_generate_with_v2_on_refuses_by_name_and_off_generates_again`
asserts both. Dropped: a seeded option that V2 still refuses, because the
missing switch in the text was a real gap for the user. The `side` row of
`v2-parity.md` stays "partly planned": In control and Wear are refused on
an outside contour.
