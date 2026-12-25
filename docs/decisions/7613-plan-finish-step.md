## #7613 - The plan format gets a finish step and the converter writes the fit arcs

**Decided.**

- This issue changes two shared stages, as its text says (one issue, the
  plan type and the converter that reads it): `plan::Plan` of
  `camcraft-pathkernel` (`crates/pathkernel/src/plan.rs`, `plan/finish.rs`)
  and the converter of `camcraft-motion` (`crates/motion/src/kernel_emit/`).
  No recipe, no fit or finish stage, no app code changes. The load read of
  the stay-down links (`load/links.rs`) gets one match arm (it does not walk
  a finish lap: the lap is exempt from the load limit, design 4.5 / 5).
- **The plan.** One new step `Step::Finish(FinishStep)` (`Step` is already
  `#[non_exhaustive]`). A `FinishStep` is one finish lap: a lead in, the
  lap and a lead out, each a `FinishRun`: the points the finish stage
  proved (`PlanePoint`, the depth of a lead out is its rise) and the fit
  arcs (`FitArc`) that replace them. The constructors refuse by name:
  `BAD_FINISH_RUN` (fewer than two points, no arc, arcs that do not run
  from the first point to the last, two arcs that do not meet, each within
  the kernel tolerance in place and depth) and `FINISH_RUNS_APART` (the lead
  in must end where the lap starts, and the lap where the lead out starts).
  One finish lap is one step, so a plan with islands holds one step for each
  lap, in the order of the finish stage.
- **The step law.** A finish lap takes the place of a cut in the transition
  table: it needs readiness (an entry or a stay-down link just before it),
  consumes it, and ends at depth (a link or an exit must follow). A finish
  lap without that is refused by `FINISH_WITHOUT_ENTRY`; a plan that ends
  after one by `NO_EXIT`, as for a cut. A plan may hold a finish lap right
  after an entry, with no clearing cut (a wall finish only).
- **The converter.** `Pen::finish_lap` (`pen/finish_lap.rs`): each run is
  checked first, then each arc is one G2/G3 move at the cut feed. The checks
  are the exact bounds of step a7 (`entry_arcs.rs`, not copied): (1) the
  proved points of a run run along its arcs within `ENTRY_FIT_TOL` = 0.005
  (each point on its arc, forward, every arc end reached, sagitta plus point
  error within the tolerance); (2) each move as the path reads it (lattice
  centre, radius, sweep, Z linear in the sweep) is within 0.005 of its exact
  arc. A failure of either is `FINISH_ARC_FIT`; an arc the path would write
  as a line (under the 0.001 arc floor) is `FINISH_ARC_CHORD`. A lap whose
  first point is not where the tool stands is `STEP_OFF_TOOL`, one with the
  tool not down `STEP_NOT_DOWN` (the rules of each other step). Each point,
  centre and arc end is checked at its true place (#4559). All runs are
  checked before the first move of the lap is written, and a refusal gives
  no toolpath: the converter never falls back to chords.
- `Emitted` gets `finishes` (the count) and `finish_moves` (the move range of
  each lap, as `cut_moves` for the cuts).
- The feed of a finish lap is the cut feed for each arc, the helical lead
  out too (it rises by the lift over a short arc).
- Laws: `crates/pathkernel/tests/laws/plan_finish.rs` (the step law and the
  constructor refusals), `crates/motion/src/kernel_emit/finish_tests.rs`
  (the converter, each refusal by name), and
  `crates/motion/tests/kernel_laws/k7_finish_lap.rs` (the finish lap of the
  real spiral recipe on control 1 through the plan and the converter).

**Why.** #7613 asks for it: the recipe (a8) returns the finish and its fit
arcs in its own result type, and the plan could hold neither.

**Old planner and default.** `kernel_emit` and `plan::Plan` have no caller
in the old planner; nothing of the old route reads the new step. No
recipe builds the step yet (the app wiring is out of scope), the kernel route
stays behind `CAMCRAFT_PLANNER=new`, no default flip, posting stays held
(`check_engine` is unchanged).

**Moved readings.** None expected: no stage of an operation at step 3 or
later builds a `Step::Finish`; the one match that the new variant touches
(`load/links.rs`) leaves each existing plan's reading as it was.

**Dropped.**

- A `Finish` stage in the plan for the straight-wall lap split (round runs
  against straight runs of the fit stage): out of scope; a lap with a
  straight wall stays refused by the fit stage by name.
- The `plunge` point of a finish lap (a lap that the tool cannot reach at
  depth): not held; the lead in starts where the tool stands (a stay-down
  link or the entry proves it).
- A ramp-feed for the rising lead out: no number exists for it, so the
  lap uses the cut feed (see "Waits for the maintainer").
- A fallback to chords for a run that cannot be written as arcs: refused by
  name instead (the same as the entry arcs of a7).
- Making a recipe return the step: the recipe's own result type stays as it
  is; its use of the step is a recipe issue.
- Reading the kernel arcs as the fit's ground truth in the plan: the plan
  holds the arcs the fit stage made and the points it proved; the
  converter's bound is to the proved points, as in a7.

**Waits for the maintainer.** No new number: 0.005 is `FIT_TOL` of the fit
stage and the design's fit tolerance; the 0.001 arc floor is the path's. Open
questions, with the recommended answer:

1. The feed of the rising lead out. Recommended: the cut feed (as now): the
   rise is the lift (0.5 in the controls) over a quarter of a turn or less.
   The other option is the ramp feed.
2. A finish lap directly after an entry, with no clearing cut. Recommended:
   allowed (a wall finish only), as the table above.
3. Whether the plan should check the depth of each run against the level
   (a finish lap at the floor). Recommended: not in the plan (a cut is not
   checked either); the recipe holds that law.

**Cost to change later.** The step is one variant, two small types and one
row of the transition table; the converter part is one function and two
refusal names. A different feed or a chord fallback is one line in
`pen/finish_lap.rs`.
