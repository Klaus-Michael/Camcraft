## #7775 - V2 2D Contour: conventional milling

**Decided.** Under DEBUGGING V2 PATHS, 2D Contour plans conventional milling
(Climb off) inside and outside the picked walls. Cutter compensation in the
control (In control, Wear) with conventional milling stays refused by name.

- **Kernel, the finish stage.** `FinishInput::conventional` runs each lap
  against its wall loop (the cutter-centre area on the right of the travel):
  inside a pocket clockwise, round a part counter-clockwise. The leads keep
  their shape and their sweep, and turn to the right: the lead arc's centre
  is on the right of the lap, at the same radius. The lead and the lap are
  then judged as for climb: each lead stays in the cutter-centre area and in
  cleared material, and the rest bound is read on the same loops.
- **Kernel, the recipe.** `ContourRecipe::direction` (`order::Direction`)
  selects it; the fit is the same (it reads the points).
- **Motion.** `contour_v2` passes `climb` as the direction. Conventional
  with In control or Wear is refused: "does not plan cutter compensation
  with conventional milling yet: choose In computer".

**Why.** Conventional milling is the same path round the wall the other way:
the material side swaps from the right of the travel to the left (with M3).
The finish stage already proves a lap and its leads against the cleared
material for one direction; reversing the loop and mirroring the lead side
keeps each of its judgements (the room, the rest bound, the cleared material)
unchanged.

**Dropped.**
- Mirroring the inputs (selection, bounds, cuts, corner places) and the
  plan back: more types to mirror than the two lines of the finish stage.
- Conventional with compensation in the control: it needs a G42 span (the
  tool on the right of the programmed wall), which no kernel or motion law
  proves yet; the stricter rule refuses by name.

**Laws.** Kernel `contour_recipe_a_conventional_contour_laps_each_wall_the_other_way_round`
(inside clockwise, outside counter-clockwise, the leads turn with the lap and
stay in cleared material); motion
`a_conventional_contour_laps_each_wall_the_other_way_round` (no gouge, the
turn sign); the refusal table names conventional with compensation.

**Refresh with #8051 `d4a8a5abdc`.** The leads of #8182 and the entries of
#8183 came in with it. Each lead goes through the one function that reads the
side from the signed sweep (`finish/lead.rs`, `side`), so a Tangential and a
Perpendicular lead turn with the lap too; the entries run in cleared material
and read no direction. The motion law now has these leads with each entry,
inside and outside.

**Refresh with `main` `7610d3063e` (#8051 merged).** No conflict and no hand
edit in code. The gap between two parts (#8495) is a limit of both directions.
