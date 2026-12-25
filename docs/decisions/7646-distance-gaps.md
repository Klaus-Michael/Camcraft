## #7646 - The three gaps of the distance stage (b1): control 3, g on a wall edge, g on a shadow ray

**Decided.** (A draft fix on #7643, default OFF behind `CAMCRAFT_PLANNER=new`.
Authority: the order of the maintainer session, "take #7646 as a draft fix on
#7643, default OFF, new numbers wait for the maintainer".)

- **Gap 1, control 3 (the T pocket).** Cause found: the clearing region of the
  T has a flattened round (R4.2 about each concave corner; X10.8 Y20.0 is the
  first vertex of the right one). S at X0 Y28 sees the whole round, so no
  shortest path bends at its vertices: none of them is a tangent of a path, and
  the tangent search of the stage (Dijkstra over the tangent visibility graph)
  never reaches them. The stage took "a reflex vertex with no path length" for
  "a piece of the clearing region that S does not reach" and refused. That
  reading was wrong: a second piece is already refused at the start (the outer
  loop that does not contain S). The stage now drops each reflex vertex that no
  tangent path reaches (no path bends there), and refuses only a dropped vertex
  that no kept root sees (a place the map does not reach). The T gives its
  fronts: the closed form `g = |p - S|` holds at 10 000 points within 0.001,
  34 fronts from 21.6 to the largest g 74.59 (the stem foot).
- **Gap 3 and 2, one cause.** The orientation tests of `tangent` and `visible`
  read a sign of a product that is zero in exact arithmetic (a neighbour on the
  line of a path, a vertex or a wall point on a segment): the rounding of the
  product decided. So S, or a vertex, "did not see" a point on a shadow ray or
  on a wall edge, and `g` gave a longer path (48.259 for the 37.6 of front 10 of
  control 4) or none (57 of the 181 467 sample points of the pieces of control
  4). A point within `TOUCH` = 1e-9 mm of a line now touches it; it does not
  cross it. `g` has a value on a wall edge, and is the true length on a
  shadow ray. Every piece point of control 4 (181 467) has `g` equal to its rho
  within 0.001.
- Control 4 keeps the closed form within 0.001 at 10 000 points, the grid
  checks and the 2 front laws of b1 (all green on this head).
- The b5 law of control 3 pinned the refusal by the distance stage. It is
  changed: with the fronts, the recipe now runs the opening, the entry, the
  distance field and the branch order, and the hairpin stage (b3) refuses the
  strokes by name, `HAIRPIN_NO_ROOM`, at X43.71 Y45.80 (the far corner of the
  bar). The law pins this refusal (the refusal is true: the hairpin stage
  names it; its cause is not found here, see open question 1).

**Why.** A stage fix with the least code: one tolerance in two predicates and
one pruning of roots. No interface of a1-a8, b2, b3 changes. The hairpin stage
keeps its own checks at the middle of a cell (a work-around of b3); they are
not removed here (b3 is not this issue).

**Dropped.**

- Treat a vertex that the map does not reach as a refusal, and name another
  cause: the cause is not a refusal; the map needs no such vertex.
- A larger tolerance (`KERNEL_TOL` 1e-6): it would let a path squeeze through a
  gap of 1e-6; 1e-9 is above the rounding (1e-13) and below any wall detail.
- Remove the checks of the hairpin stage for the shadow rays: out of this issue.
- A fix of the 2D Adaptive stroke count (82 against 40 + 40) and of the largest
  g of control 4 (86.738): the issue says they are open questions.

**Cost to change later.** Low: `TOUCH` is one constant, `drop_unused` one
function of `distance/walls.rs`.

**Readings that moved** (kernel not used by the app; the pathkernel laws and
`kernel_laws` are the readings): `g` at 57 wall points of control 4 (none ->
the value), at 15 points of its shadow rays (up to 90.66 for a rho of 71.2 ->
rho); control 3: `FRONTS_NOT_REACHED` of the stage -> the fronts, and the
recipe refusal of b5 moves from the Distance stage to the Hairpin stage
(`HAIRPIN_NO_ROOM`). The rest of the readings of control 4 do not move.

**Waits for the maintainer.**

1. Control 3 is still not green: the hairpin stage refuses its strokes
   (`HAIRPIN_NO_ROOM`, X43.71 Y45.80, the far corner of the bar, the cause
   is not found here). Is that a b3 fix (a new issue for the hairpin
   stage), or a rule of the corner of the T? Recommended: a b3 issue; this PR
   does not change the hairpin stage.
2. `TOUCH` = 1e-9 mm (`distance/walls.rs`): a new number. Recommended: keep.
3. The refusal for a dropped vertex that no kept root sees is not pinned by a
   law: no input of this PR reaches it (only a map error would). Is a unit law
   with a built `Walls` wanted? Recommended: no.
4. The lift between the branches (b4), the 82 against 40 + 40 strokes and the
   largest g 86.738 of control 4 stay open as in #7643.
