## #7798 - 2D Adaptive on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, 2D Adaptive (Spiral) plans with
  `spiral_recipe`, one call for each level of the old ladder
  (`cut_levels_for`). The old planners stay the default, and their arm is not
  edited.
- Each level is kernel steps: the helix, the morphing spiral with its closing
  lap, an exit, then each finish lap from a plunge in the disc that the
  closing lap cleared. `kernel_emit` writes the moves.
- **Trochoidal is refused by name.** `recipe_trochoidal` plans no link or
  lift between its strokes, no finish lap and no coverage check, and its
  verdict is incomplete. A path from it would cut in part. No stage composes
  the missing motion today, so nothing is emitted (#7799). Dropped: the
  strokes joined by a move that nothing proves.
- **The load.** The optimal load names the contact angle of a straight wall.
  The recipe bounds the radial step only, and a turn of small radius engages
  more of the cutter at the same step: with the step at load times diameter
  the first probe (D6, helix radius 1.5, load 30 %) read 91 degrees, a load
  of 51 %. So the step given to the recipe is the one that holds the angle on
  the innermost turn (`spiral_step`; 0.86 mm instead of 1.8 mm for that job),
  one step for the whole spiral. The moves are also read with
  `quality::measure` on a solid stock, as the old trochoidal planner does; a
  reading above the optimal load plus 10 % refuses the path. The closed
  form holds the load on a round first turn only: the pin read 34 % at the
  turn after the helix. So above the bound the spiral is planned again at
  0.8 times the step, at most 4 plans, and the path notes the smaller step;
  after the last plan the job is refused, and the refusal names the place
  of the worst contact (pins, after review 6433332861: `hold_load` is the
  loop, `a_load_above_the_bound_is_planned_again_smaller_then_refused` and
  `an_overload_is_refused_with_its_load_and_place` in the motion crate; the
  round-pocket app law asserts the note of the smaller step; no real pocket
  reached the last plan in the probes, the kernel's load check refuses first).
  Dropped: a test
  of the radial step only, which would hide the overload; a step that changes
  with the radius, which is a change of a shared stage.
- **The stock is never assumed cleared.** Stock above Top of Part is refused.
- One pocket outline with no island: the recipe has one seed.
- **Posting is held** (**Path kernel on main**), with the note and the gate
  of #7774.

- **The V2 arms leave `generate.rs`.** The reviews of #7785 and #7797 hold
  the **400-line files** rule for each head, so the split is made there
  (`generate/v2/contour.rs`, `generate/v2/pocket.rs`). This PR adds 2D
  Adaptive to `generate/v2/pocket.rs` (one more pattern in the Pocket arm)
  and its test module under `planner_compare.rs`. Dropped: the earlier
  `v2_job.rs` of this branch, which the split on #7785 and #7797 replaces.

**New numbers** (the operation has no field for them).

| Number | Value | Why |
|---|---|---|
| finish allowance | 0.2 mm | as #7786 |
| plan tolerance | 0.001 mm | the value of the a8 laws |
| entry chord tolerance | 0.005 mm (`FIT_TOL`) | as #7786 |
| spiral start angle | 0 | the a8 laws' control 1; no operation field |
| corner round | 0 | the a8 laws' control 1 |
| lead in and lead out | arc, radius = tool radius, quarter turn in, no lift, no overlap | as #7786 |
| helix start | 0.5 mm above Top of Part (less where the clearance plane is lower) | as #7786 |
| load margin of the measured moves | 10 % of the optimal load | the measuring grid reads 1.5 cells outside the cutter |

**Operation parameters, field by field.**

| Field | V2 |
|---|---|
| `method` | Spiral; Trochoidal refused |
| `troch` | not read: Trochoidal only |
| `optimal_load` | supported (the step, by `spiral_step`, and the load bound) |
| `stepover` | not read, as on the old planner |
| `stepdown`, `feed`, `plunge_feed` | supported; the helix runs at the plunge feed |
| `clearance_z`, `top_z`, `bottom_z` | supported |
| `retract_z` | not read: V2 makes no hop between cuts |
| `climb` | true supported; false refused |
| `entry` | Helix only; else refused |
| `helix_radius`, `links.ramp_angle` | supported |
| `stock_to_leave` | 0 only; else refused |
| `blend_turns` | false only; else refused |
| `blend_radius` | irrelevant without blends |
| `corner_relief` | off only; else refused |
| `rest` | off only; else refused |
| `tilt`, rotated WCS | refused |
| `pass_start` | Auto only; else refused |
| `picks` | refused when not empty |
| `links.*` | as the table of #7786 (`supported_links`) |
| Boundary settings, open boundary, 'Do not touch', DXF sketch | refused, read at the source (review 6433332861; `7786-v2-pocket.md`, "Refusals read at the source"): pins `v2_adaptive_refuses_boundary_settings_by_name`, `v2_adaptive_refuses_a_dxf_sketch_source_by_name` |
| tool | flat end mill only |
| stock above Top of Part | refused |
| two or more pocket outlines, islands | refused |

**Refused by the kernel stages**, by their own names: an outline with
straight walls (the finish fit), an outline that the spiral cannot cover from
its entry point, a sharp inside corner.

**Not covered.** The spiral is emitted as chords, not arcs (design 6 G-code
hygiene, open since a8). Gap issues of #4895 (`pathkernel.v2`): #7799
(Trochoidal), #7800 (outlines), #7801 (cut options), #7802 (job settings).

**Cost to change later.** Low: one motion module, one app function, one arm. The step law
costs about twice the turns of a step at load times diameter.

**Merge with #7797 and the stamp of #8181.** 2D Adaptive is in `V2_PLANNED`,
so under V2 the stamp waits for its V2 path. An Adaptive that V2 refuses by a
setting (Trochoidal, conventional, stock to leave) can have no V2 path, so
`settings_planned` keeps its v1 path current, as for 2D Pocket. The two kinds
now share one reader of the parameters (`of_params`) and one list of refusals
(`check`). `Solid` moved to `v2_shared` and answers `StockRead::boundary`
(#4555) for both.

**File sizes.** #7797 leaves `planner_compare.rs` at 402 lines (398 on main)
and adds 2 wiring lines to `operation/generate.rs`, a file far over 400 lines:
the V2 arm of the pocket kinds must stand in the match of the old arms, so that
the checks after it run on the V2 path too. #7797 stays a plain merge of main,
because its review is done. This change brings `planner_compare.rs` back to
398 lines and adds no line to `generate.rs` beyond those two.
