## #4895 - Step b5: the recipe of 2D Adaptive (Trochoidal) on the fronts

**Decided.** (The maintainer's answer on #4895, 2026-12-18: "take b5 as a
DRAFT on #7639 (default OFF; new numbers wait for the maintainer). b4 waits
for his lift number. Record the choice in your decision file.")

- Step b5 is row b5 of section 7.3 of `docs/design/path-kernel-k0-rev3.md`:
  "none: the recipe of 2D Adaptive (Trochoidal) on the fronts", laws control 3
  and control 4. It is one new module,
  `crates/pathkernel/src/recipe_trochoidal.rs`, and three law files,
  `crates/pathkernel/tests/laws/trochoidal_recipe*.rs`. No shared stage
  changes (7.5). The only edit outside the new module is the visibility of
  four items of the spiral recipe (`recipe_spiral::carry` module, `Carry`
  with `take`, `close` and a new `note`, `first_cut`, `centred`): `pub(crate)`
  so that both recipes carry a verdict the same way. No behaviour of a8 moves.
- **The chain** (2.2, "Edge-walking fronts"): the inputs are checked first,
  then region (1) at the leave, seed (6s), boundary field (1a) with the cap,
  the opening spiral (2), the helix entry (6), the distance field (1b), the
  branch order (4) and the hairpin strokes (3h). The recipe has no geometry
  of its own; the law proves it: the fronts, the order and the strokes of
  control 4 equal the stages run by hand on the same region and S.
- **The opening** is the confined morphing spiral of control 4 (6.4): the
  boundary field with the cap, the spiral, and the same first cut and
  "helix centred on S" check as a8 (`RECIPE_ENTRY_OFF_SEED`). The cap is an
  input of the recipe; none means 2.5 x the tool diameter (Q10,
  `4895-spiral-cap.md`: 20 for D8). `SPIRAL_NOT_STAR` is not asked of an
  opening (the capped disc is meant to leave the rest to the fronts); a jump
  of the field is refused by the spiral (`FIELD_JUMP`). The recipe gives each
  such refusal the fix "try another entry point; a later stage can still
  refuse it".
- **The first front** passed to b1 is the cap plus one step (21.6 for
  control 4, the number of 6.4). b1 left this choice to b5 (`4895-b1-distance-field.md`).
- **Each verdict carried** as in a8: a refusal of any stage refuses the
  recipe by name with the stage; notes, fallbacks and gaps are kept.
  Refusals of the recipe itself: `RECIPE_PLANNER_OLD`, the shared
  `STEP_ABOVE_DIAMETER`, and `RECIPE_BAD_CAP`.
- **The verdict is incomplete or noted.** The capped opening leaves gaps
  (the fronts finish them, as the a4 law says) and no stage checks that the
  fronts cover them, so a plan with a gap is `Incomplete`, with the gaps
  of the opening. Each plan also carries one note (`NOT_PLANNED`) that names
  what it does not hold. Dropped: a `Done` verdict that hides this.
- **The flag: default off**, as a8: only `PlannerEngine::New` runs it; the
  default, `Old`, refuses by name. No app wiring; the app refuses 2D Adaptive
  under `CAMCRAFT_PLANNER=new` as on main; the old planner is byte-identical
  (no file it reads changed); posting stays held and experimental (the output
  is not a `plan::Plan`).

**The smaller reading (what is not in the plan).** The design names, for the
fronts, link, finish and fit after the hairpin. They are not chained, each
for a reason that needs the maintainer:

- the lift and the plunge between the branches (link, b4): b4 waits for the
  maintainer's lift number; none is invented here;
- the finish: its input is a swept region and clearing cuts as polylines;
  the swept region of the fronts is not defined by any file (for the spiral
  it is the disc of the closing lap), and a guess would make the finish read
  a floor that nobody checked;
- the fit of the strokes: the strokes are arcs already, but the finish and
  the involute biarcs are not turned into the output of a7 here;
- the load reading of the strokes (`LOAD_OVER`): the stage reads a stock,
  and no stock follows the strokes yet.

**Readings (release, head of this PR).**

- Control 4 (S X29.1395 Y-11.8237, helix D6 3 deg, cap 20, step 1.6): 11
  opening turns, step per turn at most 1.545; 41 fronts from 21.6, two
  branches each; 82 strokes (as b3). The verdict is incomplete, with the gaps
  of the opening. The whole law file runs in about 9 s in release.
- Control 3 (the T pocket, S X0 Y28, round R2, cap 20): refused by the
  distance stage, `FRONTS_NOT_REACHED`, at X10.8 Y20.0 ("plan each piece of
  the clearing region from its own entry point"). The recipe carries it with
  the stage named; the law pins it. The T has one outer loop, so this is not
  a second piece: the point is on the flattened round of the concave corner
  of the stem and the bar (a b1 finding: its shortest path map does not
  reach that wall point). No shared stage is changed here.
- Slot pockets 100 x 18, 24 and 40 (convex, S in the middle) run through the
  whole chain (32, 32 and 36 strokes); the law runs the 100 x 40 one.

**Waits for the maintainer.** PR #7643 merged on 2026-12-21 (merge
1f73fb26afe97e900f43f79221c794f289a05b93). The questions below stay open.
No new number is set by this recipe beyond the ones below.

1. Control 3 is not green: the T pocket is refused by b1 (`FRONTS_NOT_REACHED`
   at X10.8 Y20.0). Is that a b1 fix (a new issue for the distance stage, as
   7.5 says "a stage gap found later gets its own issue"), or a different
   reading of the T region? Recommended: a b1 issue; this PR does not change
   the stage.
2. The lift between the branches (b4): not planned, no number.
3. The 82 strokes of control 4 against design 6.4's 40 + 40 with 2 shortened
   (open since b3, number 5 of `4895-b3-hairpin.md`): carried, not settled.
4. The largest g of control 4, 86.738 against the 84.0 of 6.4 (open since b1,
   number 2 of `4895-b1-distance-field.md`): carried, not settled. The recipe
   passes the first front 21.6 and takes the last front from the field.
5. The first front is the cap plus one step (21.6 = 20 + 1.6): the number of
   6.4 for control 4; for another cap it follows the rule. Dropped: the cap
   itself (b1 would put a front on the edge of the opening; control 3's text
   says "from the radius of the opening" and does not give the step).
6. The swept region of the fronts and the finish of the fronts (control 4's
   finish: R46 CCW and R19 CW with R5 leads; control 3's: that of control 2):
   the recipe does not plan them. What is the swept region of the fronts?
7. Coverage: no stage checks that the fronts cover what the capped opening
   leaves; the plan is `Incomplete` for that reason. Where does the check
   live (the finish, a floor check of the harness)?
8. The cap default 2.5 x D, the 3600 rays and the tolerance 0.001 of the laws
   are numbers of earlier decisions (Q10, a8, the law tolerance of 4.1).
9. The opening start angle, the corner round, the tolerance and the entry
   stage are required inputs of the recipe, as in a8; the laws give 0, 0 (2
   for the T), 0.001 and a8's entry heights.
10. A square pocket 46 x 46, with S in the centre (tool D8, leave 0.2,
    step 1.6, cap 20), passes each earlier stage. The hairpin stage then
    refuses the plan with `HAIRPIN_NO_ROOM` through the recipe: the fronts
    stay only in the four corners. The review of PR #7643 found this pocket.
    It is a usual pocket. Should the stage plan it, or is the refusal the
    limit for straight walls? Needs the maintainer. No law pins this pocket.

**Not covered.** The hairpin refusals through the recipe (`HAIRPIN_NO_ROOM`
and the others): question 10 names one usual pocket that the review found,
and no law pins it. The hairpin laws force the other refusals by data.
More than two branches.
The comparison harness and the floor checks of 6 (they need the app wiring).
Conventional milling. Control 3 end to end (refused). An island inside the
cap is refused (`FIELD_JUMP`). A usual pocket shows it: 100 x 80, island D6
at X12 Y0, S at X0 Y0. The fronts start at cap + step, so they do not walk
the stock behind that island. The fix tells the user to try another
entry point. In the round pocket of control 4 that gives a plan (X22 Y-6 is
refused, X24 Y-8 plans; pinned). In the 100 x 80 pocket none of the 14 entry
points that the review of PR #7996 tried gave a plan, so the text says that a
later stage can still refuse it. Dropped: the advice "a smaller cap". None of
the caps that the review tried gave a plan: a smaller cap only moves the
refusal to a later stage. A wall step (an L-shaped pocket) is a
`FIELD_JUMP` too and gets the same text.

**Mutations** (each turned a law red, then was reverted): listed in the PR body.

**Cost to change later.** Low. One module and its laws; no caller.
