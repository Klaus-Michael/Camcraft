## #4895 - Step c2: the zigzag rows guide with the load limit (stage 2)

**Decided.**

- Step c2 is row c2 of section 7.4 of `docs/design/path-kernel-k0-rev3.md`:
  "guide (2): zigzag rows with the load limit", law `rows_limit`. It stands
  on c1 (`4895-c1-rings-limit.md`) and copies its pattern. The stage
  function is `guide::rows_limit::rows_limit(region, opening, input)`. It
  returns `Verdict<LimitedRows>` or a named refusal of stage `Guide`. No
  other stage changes, no `Stage` value is added, nothing calls it (the c3
  recipe will), and the kernel stays behind `CAMCRAFT_PLANNER=new`; no
  default changes, posting stays held, no a1 to a9 or c1 interface changes.
  In c1 files only the visibility of `Opening`'s two fields, `opening_fits`
  and `opening_cuts` changed (`pub(super)`), so that the sibling module
  reads the same opening and the same checks; no behaviour changed.
- **Guide, not load** (as c1). The rows are returned as the cuts that a5
  reads (`LimitedRows::cuts`, two points each, in the direction of the
  cut); the construction reading is in the guide; no load code is added.
- The rows are the lines across the tool-centre area at the angle, clipped
  to it (the clip of the old row guide, with the same growth by a quarter
  of the tolerance and the keep-out grown by the tool radius removed
  again). Their spacing is `span / ceil(span / step)`: at most the step,
  and the two extreme rows lie on the boundary. A piece shorter than the
  tolerance is not a row (a note counts them).
- **Order and direction.** The first row is the row nearest to S (the
  opening) that has a piece; then the rows above it, then the rows below
  it. A row runs the other way than its neighbour (by the parity of its
  distance from the first row), so the rows are joined at their ends.
- **The construction reading** (5.2): each point of a row is read against
  what is cut before it: a row of a lower rank within the limit across
  (the spacing across, and the gap along the row), or outside the opening
  circle, whichever is nearer. Above `step x (1 + PLAN_TOL)` (the limit
  of a5) is `LOAD_OVER` with its place. A part of the first row above the
  limit (it has only the opening to lean on), and a piece with no point
  within the limit of anything cut before it, is `ROWS_NO_ENTRY` (design
  2.4: "no row has a legal entry"), with the place and a fix. A full-width
  slot is therefore never an entry.
- The reading is sampled one `h = step x PLAN_TOL / 2` apart, with `h / 2`
  added, as in c1: high, never low (`LimitedRows::resolution`). The
  neighbour rows are read exactly along the row (sorted pieces, binary
  search), at most four rows each side. The work is bounded: 4 000 000
  reads (`ROWS_TOO_LONG`, the bound of c1 and a5) and 100 000 rows
  (`TOO_MANY_ROWS`, the old row guide's name). The step is checked against
  the tool diameter as for the other guides; the opening by c1's
  `OPENING_OUTSIDE`; the input by `BAD_ROWS_INPUT`.
- The completeness guard of the other guides (0.1 mm2 of the tool-centre
  area that the tool discs along the rows and the cleared opening leave
  uncut: incomplete, with each gap named). Its incomplete path is tested
  on a set with its rows taken out.
- **No closing ring.** The design lists "one closing ring" in the output.
  The ring along the wall is the finish lap of stage 7, the one exempt
  cut (5.1); it is not a clearing cut and is not made here.
- The old row guide (`guide/rows.rs`, K2) is not changed. It stays the
  planner of the old kernel.

**How rows differ from the rings of c1.**

- Rows pass a sharp convex corner that the rings refuse (law: a diamond).
  Where the rows get shorter outward from the first row, each point has its
  foot on the row before it, one spacing away; a corner has no term of its
  own. The rings read `step x sqrt 2` at a corner and are refused.
- Rows are refused where a row is longer than the row before it (a
  widening of the area away from the first row): `LOAD_OVER` at the end
  of the longer row. This is the bulge of the rings in another form (a
  mouth, an arm, a step in the area). The order "from the row nearest to
  S" is what makes the rows shorter outward on a convex area.
- The entry is the hard limit. The first row is cut in virgin stock: all
  of it must lie within one step of the opening circle, so a row can be
  at most `2 (r0 + step x (1 + PLAN_TOL))` long (about 9.4 for r0 3 and
  step 1.6). A longer first row is `ROWS_NO_ENTRY`. A round pocket of
  radius 25, a slot 60 long cut along its length: refused. The law's
  positive control is a slot 17 wide cut across it. The rings lean on
  the helix in the same way (the deepest ring).

**Found while testing (not a bug of the stage).**

- **a5 reads the turn between two rows high** when the whole serpentine is
  its input: a jump between two cuts counts as path, and the path within
  one tool diameter behind a place is the same stroke, so the end of the
  row before is not counted as cut at the start of the next row. On the
  control slot, the start of row 19 reads 2.09 against 1.68
  (`LOAD_OVER`). Each row on its own, with the stock that the rows before
  it left, reads within the limit (the spacing, 1.56). The law has both
  readings. So the c3 recipe or the link stage must feed a5 so that the
  row turns do not refuse, or a5 needs a turn rule: an issue of its own
  (one issue changes one shared stage). It is not changed here.

**Why.**

- Decision 8 of #4895 and 5.1 to 5.4: the guide refuses a plan that breaks
  the limit; the rows never cut in full width where no opening is cleared
  (2.2).
- Prime Directive: a row that the stage cannot show within the limit is
  refused by name, never passed; a reading errs high.

**Dropped.**

- Cutting the first row as a named slot (5.2 "outside a named slot"): it
  would make the zigzag useful on any area, but it is the 100 % slot that
  the design forbids; see the open question 1.
- Starting from the longest row, or from the row that the opening reaches
  best: it needs a search over the rows; the row nearest to S is simple and
  pure. See the open question 3.
- A closing ring, the order stage's own order of the pieces, the link
  between rows and the entry: later stages (c3).
- Reusing c1's grid reading: the rows are straight and parallel, so the
  distance is read in closed form, with no grid.

**Open questions and new numbers (wait for the maintainer).** Each is a
reading that I took as the smaller, stricter one; none is a rule.

1. **The first row is a slot.** In virgin stock the first row cannot be
   within a step of anything but the opening, so zigzag rows pass only
   where the first row is shorter than about 9.4 mm (for r0 3). Every
   other area gets `ROWS_NO_ENTRY`, and "Zigzag" is then the last strategy
   that refuses the plan. Options: (a) keep it (recommended for now: it is
   safe, and it is what 2.2 says); (b) name the first row a slot (5.2) and
   cap its width by a number, or take a slot opening (a cleared strip) as a
   second kind of opening input; (c) let the rows start at a helix on each
   piece with a short first row. This needs a decision on 5.2 and 2.2, thus
   his word. 2D Pocket Zigzag and Face rest on it.
2. **The sampling `h = step x PLAN_TOL / 2`** is the number of c1 (not new
   here). No new number is added. The work bounds are reused (4 000 000
   reads, 100 000 rows).
3. **The first row** is the row nearest to S, and the order is up, then
   down (alternate direction by parity). The design does not name the first
   row or the order of the rows: the order stage (4) has its own law later.
4. **The closing ring** is not made (the finish lap, stage 7).
5. **The opening is an input of the guide** (c1's `Opening`, built by the
   c3 recipe from the a1 seed and helix), as c1. The keep-out in the area
   is not read again (the other guides read `center()` only).
6. **The row turn in a5** (above): who feeds or changes what is for the
   maintainer's decision or an own issue.
7. **Several pieces in a row** (an island or a keep-out cuts a row): each
   piece is read against the rows before it and the opening; a piece with
   nothing within one step is `ROWS_NO_ENTRY`. Pieces of one row do not
   lean on each other (the reading is high, never low).

**Not covered.** A plan with several pieces of the area (each needs its
own opening and seed, 2.4). The recipe, the order, link, entry and finish
for rows are c3; the app does not call the stage. The islands and keep-outs
are tested only by the clip, not by a law with an island.

**The tolerance is bounded.** `RowsInput::new` refuses a tolerance above
the plan tolerance (0.05), as `RingsInput::new` does after the review of
#7689. The tolerance is the margin of the coverage guard and the shortest
row that is kept, so a larger one could read uncut stock as cleared. Each
caller gives the plan tolerance or less. Dropped: a separate margin for
the guard, which adds an input that no caller needs.

**Moved readings.** None: no caller. The old planner and the a1 to a9 and
c1 laws are unchanged.

**Cost to change later.** Low. One module (`guide/rows_limit.rs`, its
`reading.rs`) and its law (`tests/laws/rows_limit*.rs`); no caller yet.
