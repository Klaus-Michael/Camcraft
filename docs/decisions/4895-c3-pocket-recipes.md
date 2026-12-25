## #4895 - Step c3: the recipes of 2D Pocket (Waterline, Offset rings, Zigzag, Auto) and 2D Offset

**Decided.**

- Step c3 is row c3 of section 7.4 of `docs/design/path-kernel-k0-rev3.md`:
  "none: the recipes of 2D Pocket (Waterline, Offset rings, Zigzag, Auto) and
  2D Offset". It is a recipe PR: no shared stage changes (7.5), no a1 to a9,
  b or c1/c2 interface changes, no `Stage` value, no app wiring, no default
  flip, posting held. New: `crates/pathkernel/src/recipe_pocket.rs` (with
  `recipe_pocket/carry.rs`, `chain.rs`, `stock.rs`) and the laws
  `tests/laws/pocket_recipe.rs`, `pocket_recipe_rows.rs`. The carry is a copy
  of `recipe_spiral/carry.rs` (as a9 copied a8's) with two added methods
  (`note`, `gap`); `recipe_spiral::SpiralLeads` and `LapArcs` are reused as
  they are (both already `pub`).
- **Default OFF.** The recipe runs only on `PlannerEngine::New`; the old
  planner is refused by name (`RECIPE_PLANNER_OLD`), as a8.
- **The chain** (2.2, 4 stage rows of "Offset rings" and "Zigzag rows"):
  inputs, region at the leave and at leave 0, seed (6s), `Opening` (S and the
  helix radius: c1 open question 6), the guide with its construction reading
  (`rings_limit` c1 or `rows_limit` c2), the helix entry (6), the material
  reading (3, a5) on the stock after the entry, the link (5) from the flat
  circle to the first cut and from each cut to the next, and, for rings, the
  finish (7) and the fit (8). Each verdict is carried; a refusal of any stage
  refuses the recipe by name with the stage named.
- **Strategies.**
  - Offset rings and Waterline: the offset rings. The design (1.2) gives both
    the base strategy "offset rings"; the ring reference of 2.2 ("Part,
    Boundary, Band of K0") has no input in c1, so they are one recipe.
  - Zigzag: the zigzag rows at the angle of the operation.
  - Auto: `PocketStrategy::resolve` is the law of the motion crate and the
    kernel does not copy it (it is geometry: arcs fitted to the outer ring).
    The caller says what it picked (`Picked::Waterline` or
    `Picked::Zigzag { angle_deg }`); the recipe runs that and names it in a
    note "Auto resolved to ..." (1.2: "named in a note").
  - 2D Offset: **refused by name** (`RECIPE_OFFSET2D_NO_STAGE`). The only
    guide is the pocket's rings guide, which needs a helix opening and has no
    offset count and no open contour; no stage makes the offset curves of 2D
    Offset. It waits for a stage (an own issue) or for the maintainer's word
    on which reading of "offset rings" 2D Offset takes (question 1).
- **First cut of the entry.** The entry stage reads a first cut. As a8, the
  recipe gives it the tangent of the flat circle at the angle `start`, so the
  helix is centred on S, and checks it (`RECIPE_ENTRY_OFF_SEED`). The hop from
  the flat circle (a 64-gon of it, read by the link stage only) to the first
  ring or row is the link stage's.
- **Material reading.** The stock after the entry is a8's: no material within
  the helix radius plus the flat reach of the tool (radius less corner radius)
  of S; reads high, never low.
  - Rings: one a5 call on the rings (c1's law passes this).
  - Rows: one a5 call for each row, on the stock that the rows before it left
    (no material within the flat reach of a row made). This is the answer to
    the finding of c2 ("a5 reads the turn between two rows high"): no a5
    change; the recipe feeds a5 so that the row turn is not a read. The readings
    are merged: the largest, the reads added.
- **Link.** The link stage's own hop (`Stay` with its proved path, or `Lift`
  with its named reason) for each pair; the lifts are counted in one note
  ("N of M hop(s) lift: ..."). A lift is not a refusal: it is the link law.
- **Finish of the rings.** The swept region is the tool-centre area, which the
  ring at level 0 bounds (a6: "the area that the clearing tool centre swept");
  its edge lies on the clearing cuts, as the a6 check needs. No corner places
  (the rings refuse sharp corners, c1 question 1).
- **Finish of the rows: incomplete.** The edge of the tool-centre area is not
  on the rows (the sides between the row ends are not cut), so the a6 swept
  check cannot hold, and the closing ring was dropped by c2 as the finish lap.
  The plan is `Incomplete`: no finish and no arcs, one gap of the lap band
  (the tool-centre area at leave 0 less that at the leave), at the seed, and a
  note "the zigzag rows have no finish stage". With a leave of 0 there is no
  band to name: refused by name `RECIPE_ROWS_NO_FINISH`, never a plan
  without its finish.
- **Work bound.** The rows are read one by one against a grid of the rows
  made; at most `MAX_CUTS` = 20000 cuts (`RECIPE_TOO_MANY_CUTS`).
- The step check of 5.4 (step at most the tool diameter) refuses at stage
  `Recipe` with `guide::STEP_ABOVE_DIAMETER`, as a8.

**Inputs with no number in a file** are required inputs of the recipe and
the laws give them, as in a8: the helix angle position `start` (0), the
tolerance (0.001), the leads (probe sets of `finish_lap`: lead out R5, lift
0.5 from design 6), the entry heights (stock top 4, clearance 0.3, retract
10), the stock (solid).

**Laws.** `pocket_recipe` (rings end to end on control 1 with each stage
against the bound of its class: guide levels 0..=11 deepest first, the
helix and flat circle centred on S, the load reading within the limit, one
hop for each ring, the finish laps by `finish_lap::check_laps`, the fit by
`arc_fit::check`; Waterline = Offset rings = Auto(Waterline); the lifts note
and the retract policy; the old planner and 2D Offset refused by name; the
square refused by the guide; the step above the diameter) and
`pocket_recipe_rows` (the slot of `rows_limit`: 34 rows, the band gap, the
note, no finish; the load of each row on the stock left; Auto(Zigzag) = Zigzag
plus its note; the round pocket refused `ROWS_NO_ENTRY`; leave 0 refused
`RECIPE_ROWS_NO_FINISH`). Red first against a recipe that refused every
input (13 of 13 red), then green. Mutations of the own code, each turning
a law red, then reverted: see "Mutations".

**Comparisons.** The design's comparison of these recipes (4.1 on the old
planner's reading) has no number in the design or in a decision file for
rings or rows, and the maintainer's reference G-code is not used. So no
comparison with the old planner is run in this step; the readings below are
the recipe's own.

**Why.**

- 2.2 and 7.4: the recipe has no geometry of its own; it chains the stages.
- Prime Directive: a strategy with no stage is refused by name, never faked;
  a plan without its finish is incomplete with its gap, never subtly wrong.

**Dropped.**

- Running 2D Offset on the rings: it would make a clearing path where the
  operation asks for offset curves.
- Copying `PocketStrategy::resolve` into the kernel (a second copy of a law
  and a dependency on arcs fitting).
- Running a5 on the whole serpentine (it refuses the row turns, c2).
- Widening a5 with a turn rule, or c2/c1 files: not a recipe change.
- A finish of the rows from a swept region made of the row strips: the a6
  check would pass or not by an area that the rows do not sweep.
- A fallback from rings to rows (2.3): the fallback chain is the planner's,
  with `NO_STRATEGY_COVERS`; a recipe of one strategy does not choose.

**Open questions and new numbers (wait for the maintainer).**

1. **2D Offset.** Refused until a stage or his word on what it runs (offset
   curves, a count, open contours).
2. **Waterline = Offset rings.** One recipe (the design table gives the same
   base strategy). If Waterline needs its own ring reference (Part, Boundary,
   Band), that is an input of c1, not made.
3. **Auto's pick is an input.** The kernel does not decide it. If the pick
   should be made in the kernel, the arcs test of `ring_is_circular` is to
   be specified in the design first.
4. **The finish of the zigzag rows** waits for the closing ring (c2 dropped
   it), or a rule of a6 for a swept region that has the sides open: his word
   or an own issue.
5. **`MAX_CUTS` = 20000** is a new number (the rows guide allows 100000 rows;
   the recipe reads each against a grid).
6. **The flat reach for the cleared stock** is the radius less the corner
   radius (as a8's bored disc): a ball nose clears nothing in this reading,
   so every row after the first is refused `LOAD_OVER`. Reads high, never
   low; a better reading for a ball nose is a decision for a5.
7. **The 64-gon of the flat circle** (read by the link stage only): a new
   number, the chord sag is under 0.004 mm for r0 3.
8. **c1 and c2 questions carry over** (sharp corners and bulges refused by the
   rings; the first row of the rows must be within one step of the opening
   circle, so rows pass only a short first row; the a5 row turn, now fed by
   the recipe): the recipe passes their refusals through by name.

**Not covered.** A pocket with several pieces (one seed each, 2.4); the order
stage (4) beyond the c1/c2 order; the entry of the next level; a converter
to `plan::Plan`; no caller in the app.

**Moved readings.** None: no caller. The old planner and the a1 to a9, c1 and
c2 laws are unchanged.

**Cost to change later.** Low. One module and its two laws; no caller yet.
