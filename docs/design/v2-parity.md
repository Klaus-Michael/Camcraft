# V2 parity: each parameter of each phase-1 kind on the V2 path planner

Part of #4023 and #4895. Issue #8186.

This file is the one inventory of the parameters of the phase-1 kinds
(`PHASE1_KINDS`, `crates/app/src/operation/planner_switch.rs:17-34`) and
their state on the V2 path planner (the path kernel, behind DEBUGGING V2
PATHS). The rows read the code on `main` at the date of the last change of
the file. An open pull request does not change a row until it merges.

The columns:

- **Old planner**: `yes` when a value of the parameter changes the path of
  the old planner, or is refused by name, under some setting of the kind
  (a field that the planner only copies, or only checks to be in range,
  is `no`). For `picks` the test checks the cell against the pick
  capability of the kind (`KindInfo::pick()`,
  `crates/app/src/operation/pick_kinds.rs`); for `stepover` and
  `optimal_load` against `PocketStrategy::steps_by_load()`. The section
  "How the old-planner column was checked" at the end has the evidence of
  each cell.
- **V2**: one of `planned` (V2 plans each value), `partly planned` (V2
  plans some values and refuses each other value by name), `refused by
  name` (V2 refuses each value that is not the default, by name),
  `ignored` (V2 does not read the parameter: the old planner reads it only
  with an option that V2 refuses by name, so while that option is off no
  value of it changes the path) or `not wired` (no V2 planner of the kind
  is on `main`).
- **What V2 does**: the values that V2 plans and the values that it refuses.
- **Law, test or code**: the code of the refusal (file and line, or its
  function, as `v2::face::check`) or a test that reads the parameter on V2,
  or `-` for a row that is `not wired`.
- **Issue**: the open issue that plans the rest. A row that V2 does not
  plan always names one.

The test `crates/app/tests/view_prefs/v2_parity.rs` (binary
`files_u_to_w`) reads this file. It fails when:

- a field of `OpParams::Contour`, `OpParams::Pocket`,
  `OpParams::Adaptive2D`, `OpParams::Offset2D` or `OpParams::TrochoidalSlot`
  (`crates/app/src/operation/types/params.rs`) has
  no row, or a row names no field. A new field of one of these five
  variants does not compile until its author names it in the test, and
  then it needs a row here;
- a row of the 2D Contour job inputs is missing or new: the test keeps
  the list of the inputs;
- a row has no state, or a record that is not a file and line range that
  exists, or a test or function that exists (`module::name`, a `fn name(`
  in that module's file);
- a row that V2 does not plan names no issue;
- the `picks` cell of the old planner does not match `KindInfo::pick()`,
  or a `stepover` or `optimal_load` cell does not match
  `PocketStrategy::steps_by_load()`, or a changed 2D Adaptive `stepover`
  changes the old path while its cell reads `no`;
- a phase-1 kind has no section, or a kind that has a V2 planner module in
  `crates/app/src/operation/generate/v2/` still reads `not wired`. The PR
  that adds such a module updates the section of its kind.

The test is in the `view_prefs` suite. The quick gate selects it when a
file of `crates/` changes; a change of this file alone runs it at the batch
gate and at the cut, not in the quick gate.

The paths of the code below are short forms: `app v2/contour.rs` is
`crates/app/src/operation/generate/v2/contour.rs`, and `motion
contour_v2.rs` is `crates/motion/src/machining2d/contour_v2.rs`. The tests
`planner_compare` and `planner_compare_frames` are in
`crates/app/tests/view_prefs/`, and `contour_v2_tests` is
`crates/motion/src/machining2d/contour_v2_tests.rs`.

## 2D Contour

V2 plans the inside and the outside (#7775) of picked closed walls that an
earlier pass roughed (#7774). The kind issue is #4886.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `floor_stock` | yes | refused by name | 0 only | app v2/contour.rs:150 | #7778 |
| `stock_to_leave` | yes | refused by name | 0 only | motion contour_v2.rs:88-90 | #7778 |
| `clearance_z` | yes | planned | the rapid plane of the job | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `retract_z` | yes | planned | the plane above each plunge | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `top_z` | yes | planned | the first level | `planner_compare::v2_contour_of_a_roughed_round_pocket_neither_gouges_nor_leaves_rest` | #4886 |
| `bottom_z` | yes | planned | the last level | `planner_compare::v2_contour_of_a_roughed_round_pocket_neither_gouges_nor_leaves_rest` | #4886 |
| `stepdown` | yes | planned | the level ladder | `contour_v2_tests::a_roughed_round_wall_gets_a_lap_to_the_wall_on_each_level` | #4886 |
| `feed` | yes | planned | the feed of the leads, the lap and the flat circle of a helix entry | motion contour_v2.rs:359-365, motion contour_v2_entry.rs:120-122 | #4886 |
| `plunge_feed` | yes | planned | the feed of each plunge and of each ramp and helix descent | motion contour_v2.rs:355, motion contour_v2_entry.rs:113-119 | #4886 |
| `climb` | yes | partly planned | climb and conventional (#7775); conventional with In control or Wear is refused by name | motion contour_v2.rs:85-87, `contour_v2_side_tests::a_conventional_contour_laps_each_wall_the_other_way_round` | #7775 |
| `side` | yes | partly planned | Inside, Outside, and Auto that the picks decide; an outside contour needs the stock of the setup and an earlier pass round the part, and In control or Wear on it is refused by name (#7775) | motion contour_v2.rs:82-84, app v2/contour.rs:191-198, `contour_v2_side_tests::a_roughed_round_part_gets_a_clockwise_lap_round_it_on_each_level` | #7775 |
| `lead` | yes | partly planned | Arc, Perpendicular, Tangential (#8182); None and Linear where they start in cleared material, refused by name where they start in the leave; under In control and Wear the Perpendicular only (#7779) | motion contour_v2.rs:107-120, `contour_v2_lead_tests::a_lead_that_starts_in_the_leave_or_leaves_cleared_material_is_refused_by_name` | #8310 |
| `tolerance` | yes | planned | the corner places and the fit of the lap | motion contour_v2.rs:253, 263 | #4886 |
| `tab_count` | yes | refused by name | 0 only | motion contour_v2.rs:91-93 | #7778 |
| `tab_width` | yes | ignored | read only with tabs, which are refused | motion contour_v2.rs:67, 91-93 | #7778 |
| `tab_height` | yes | ignored | read only with tabs, which are refused | motion contour_v2.rs:68, 91-93 | #7778 |
| `entry` | yes | partly planned | Plunge in cleared material; Ramp and Helix by the kernel entry stage onto the start of the lead in of the first lap of each level, each point of it in the material that the earlier passes cleared (#8183); Arc is refused | motion contour_v2.rs:96-98, motion contour_v2_entry.rs:42-70, `contour_v2_entry_tests::a_helix_and_a_ramp_entry_plan_on_a_roughed_round_wall_in_cleared_material`, `planner_compare_entry::the_ramp_and_the_helix_entry_plan_on_v1_and_on_v2_without_a_gouge` | #8324 |
| `helix_radius` | yes | planned | the radius of the Helix entry and transition; a helix that does not fit is refused by name, never a smaller one | motion contour_v2_entry.rs:52, `contour_v2_entry_tests::a_helix_wider_than_the_swept_room_is_refused_by_name` | - |
| `blend_turns` | yes | planned | each turn of the lap sharper than the blend radius rides one arc of it, in the lap area and in cleared material, after the finish stage (#8184), climb and conventional, inside and outside (the stock outline has no turn); off the turns the lap is the sharp lap, and its fit is no nearer the walls than the sharp fit; the corner rest is said in the words of v1; a blend that does not fit, or that reaches a seam, is refused by name; under In control and Wear the old planner's door refuses blends, as on v1 | motion contour_v2.rs:98-99, crates/pathkernel/src/finish/blend.rs:81-116, crates/pathkernel/src/recipe_contour/blend_fit.rs:26-40, `contour_v2_blend_tests::a_roughed_square_wall_blends_each_turn_inside_cleared_material_and_off_the_wall`, `planner_compare_square::a_contour_with_blends_plans_on_v1_and_on_v2_and_v2_passes_the_gouge_check` | - |
| `blend_radius` | yes | planned | the radius of each blend, at the old planner's door (none: the tool radius) | motion contour_v2.rs:71, 99, `contour_v2_blend_tests::a_roughed_square_wall_blends_each_turn_inside_cleared_material_and_off_the_wall` | - |
| `links` | yes | partly planned | the level and pass links and the stay-down limit (#7781); the Plunge, Ramp and Helix transitions (#8183, at the ramp angle and the helix pitch); the approach overlap and lead feed (#8310; the overlap is refused under In control and Wear by the old planner's door); the Arc transition and each other Lead in / Lead out approach setting that is not its default are refused | motion contour_v2.rs:123-133, motion contour_v2_entry.rs:59-65, `planner_compare_frames::v2_contour_plans_each_level_link_of_the_old_planner`, `contour_v2_entry_tests::the_helix_and_the_ramp_level_transitions_plan_on_two_levels`, `contour_v2_lead_tests::an_overlap_runs_the_lap_on_past_its_start_and_is_refused_under_compensation`, `contour_v2_lead_tests::the_leads_run_at_the_lead_feed_and_the_lap_at_the_cut_feed` | #8310, #8324 |
| `tilt` | yes | refused by name | none only | app v2/contour.rs:168-170 | #7928 |
| `chain_overrides` | yes | refused by name | none only | app v2/contour.rs:178-180 | #8185 |
| `finish` | yes | refused by name | none only | app v2/contour.rs:175-177 | #7778 |
| `finish_feed` | yes | refused by name | none only | app v2/contour.rs:175-177 | #7778 |
| `picks` | yes | refused by name | no start pick and no exit pick | motion contour_v2.rs:100-105 | #7537 |

Inputs of the job that are not fields of `OpParams::Contour`:

| Input | V2 | Code | Issue |
|---|---|---|---|
| A whole model or the stock as the source | refused by name | app v2/contour.rs:181-183, motion contour_v2.rs:78-80 | #7780 |
| Open chains | refused by name | app v2/contour.rs:185-187 | #7780 |
| A DXF sketch source | refused by name | app v2/contour.rs:152 | #7780 |
| Boundary settings | refused by name | app v2/contour.rs:153 | #7780 |
| 'Do not touch' items | refused by name | app v2/contour.rs:154 | #7780 |
| A tool that is not a flat end mill | refused by name | app v2/contour.rs:155 | #8185 |
| A rotated WCS | planned | `planner_compare_frames::v2_contour_under_a_rotated_wcs_comes_to_the_wall_in_the_setup_frame` | #4886 |
| Compensation In control or Wear | partly planned: with the Perpendicular lead only | `crates/motion/src/machining2d/contour_v2_comp.rs:68-77` | #8310 |
| Cleared material of the earlier passes | partly planned: a wall that no earlier pass cleared is refused | `contour_v2_tests::a_wall_that_no_earlier_pass_cleared_is_refused` | #7782 |

## 2D Pocket

V2 plans each closed pocket outline with its own entry: without islands
with the Offset rings or the Waterline, with islands by full circles along
the centre line (#7791); a helix entry and a finish lap (#7786). Each option
that it does not plan is refused by name. Each gap issue names the parameters
that it plans.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `floor_stock` | yes | planned | left on the floor by the resolved bottom | `planner_compare_pocket_stock::v2_pocket_leaves_the_stock_to_leave_and_the_floor_stock` | #7793 |
| `stepover` | yes | planned | the ring step of the Waterline, and of Auto that resolves to it; Offset rings step by `optimal_load` | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `stock_to_leave` | yes | planned | left on the wall: the walls move in by it; a pocket that it fills or splits is refused by name | `planner_compare_pocket_stock::v2_pocket_leaves_the_stock_to_leave_and_the_floor_stock` | #7793 |
| `clearance_z` | yes | planned | the rapid plane, and the air above each level for the helix | motion pocket_v2.rs:247, 283 | #7786 |
| `retract_z` | yes | planned | the hop plane of the Retract level and pass links (#7796) | `planner_compare_pocket_frames::v2_pocket_plans_the_retract_and_keep_down_links` | #7796 |
| `top_z` | yes | planned | the first level | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `bottom_z` | yes | planned | the last level | `planner_compare_pocket::v2_pocket_of_a_round_pocket_neither_gouges_nor_leaves_stock` | #7786 |
| `stepdown` | yes | planned | the level ladder | motion pocket_v2.rs:250 | #7786 |
| `feed` | yes | planned | the feed of the rings and the lap | motion pocket_v2.rs:284 | #7786 |
| `plunge_feed` | yes | planned | the feed of the helix | motion pocket_v2.rs:284 | #7786 |
| `climb` | yes | partly planned | climb; conventional is refused | motion pocket_v2.rs:67-69 | #7795 |
| `strategy` | yes | partly planned | Offset rings, Waterline, and Auto that resolves to them; Zigzag (also by Auto) and Adaptive are refused | motion pocket_v2.rs:102-116, app v2/pocket.rs:123-125 | #7790 |
| `entry` | yes | partly planned | Helix; Plunge and Ramp are refused | motion pocket_v2.rs:70-72 | #7794 |
| `helix_radius` | yes | planned | the radius of the helix entry | motion pocket_v2.rs:244 | #7794 |
| `links` | yes | partly planned | the ramp angle of the helix, each level and pass link (#7796), the Helix transition; cutter compensation, each other level transition, a helix pitch and each Lead in / Lead out approach setting that is not its default are refused | motion pocket_v2.rs:79-83, motion v2_links.rs:32-52, motion pocket_v2_links.rs:29-36, `planner_compare_pocket::v2_pocket_refuses_each_feature_it_does_not_plan_by_name` | #7792, #7796 |
| `optimal_load` | yes | planned | the ring step of the Offset rings (`PocketStrategy::steps_by_load`) | motion pocket_v2.rs:262 | #7786 |
| `blend_turns` | yes | refused by name | off only | motion pocket_v2.rs:73-75 | #7794 |
| `blend_radius` | yes | ignored | read only with blends, which are refused | motion pocket_v2.rs:64, 73-75 | #7794 |
| `rest` | yes | refused by name | none only | app v2/pocket.rs:184-186 | #7795 |
| `corner_relief` | yes | refused by name | the default only | motion pocket_v2.rs:76-78 | #7795 |
| `tilt` | yes | refused by name | none only | app v2/contour.rs:151, app v2/pocket.rs:181-183 | #7796, #7945 |
| `pass_start` | yes | refused by name | Auto only | app v2/pocket.rs:187-189 | #7794 |
| `picks` | no | refused by name | no start pick and no exit pick (the old planner takes none either, `PICK_OWED`) | app v2/pocket.rs:190-192 | #3325, #7794 |

Inputs of the job that are not fields, each refused by name: a DXF
sketch source, Boundary settings, 'Do not touch' items and a tool that is
not a flat end mill (app v2/contour.rs:152-155, #7945). Sharp inside
corners: #7792. The entry arcs as G2/G3: #7438.
A rotated WCS is planned (#7796,
`planner_compare_pocket_frames::v2_pocket_under_a_rotated_wcs_neither_gouges_nor_leaves_stock`).
Stock above Top of Part is planned: the levels start at the stock top (#7793,
`planner_compare_pocket_stock::v2_pocket_plans_its_levels_from_the_true_stock_top`).

## 2D Adaptive

V2 plans one closed, star-shaped pocket outline of arcs without islands with
the Spiral method, a helix entry and a finish lap (#7798). Each option that it
does not plan is refused by name. Each gap issue names the parameters that it
plans.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `stepover` | no | ignored | 2D Adaptive steps by `optimal_load` on either planner; `stepover` changes no path (`PocketStrategy::steps_by_load`) | motion adaptive_v2.rs:63 | #7798 |
| `stock_to_leave` | yes | refused by name | 0 only | motion adaptive_v2.rs:86-88 | #7801 |
| `clearance_z` | yes | planned | the rapid plane, and the air above each level for the helix | motion adaptive_v2.rs:255 | #7798 |
| `retract_z` | yes | ignored | V2 makes no retract hop between passes | motion adaptive_v2.rs:75 | #7802 |
| `top_z` | yes | planned | the first level | `planner_compare_adaptive::v2_adaptive_of_a_round_pocket_neither_gouges_nor_leaves_stock_nor_overloads` | #7798, #7801 |
| `bottom_z` | yes | planned | the last level | `planner_compare_adaptive::v2_adaptive_of_a_round_pocket_neither_gouges_nor_leaves_stock_nor_overloads` | #7798 |
| `stepdown` | yes | planned | the level ladder | motion adaptive_v2.rs:260 | #7798 |
| `feed` | yes | planned | the feed of the spiral and the lap | motion adaptive_v2.rs:311 | #7798 |
| `plunge_feed` | yes | planned | the feed of the helix | motion adaptive_v2.rs:311 | #7798 |
| `climb` | yes | partly planned | climb; conventional is refused | motion adaptive_v2.rs:83-85 | #7801 |
| `entry` | yes | partly planned | Helix; the other entries are refused | motion adaptive_v2.rs:89-91 | #7801 |
| `helix_radius` | yes | planned | the radius of the helix entry | motion adaptive_v2.rs:251 | #7801 |
| `links` | yes | partly planned | as for 2D Pocket: the ramp angle of the helix, the Clearance and Auto level link, the Clearance and Retract pass link; each other setting is refused | motion v2_links.rs:15-52, motion adaptive_v2.rs:98-100 | #7802 |
| `optimal_load` | yes | planned | the load that the spiral holds; the measured load of the moves is checked against it | `planner_compare_adaptive::v2_adaptive_of_a_round_pocket_neither_gouges_nor_leaves_stock_nor_overloads` | #7798 |
| `method` | yes | partly planned | Spiral; Trochoidal is refused | motion adaptive_v2.rs:229-232 | #7799 |
| `troch` | yes | ignored | read only with Trochoidal, which is refused | app v2/pocket.rs:61-62 | #7799 |
| `blend_turns` | yes | refused by name | off only | motion adaptive_v2.rs:92-94 | #7801 |
| `blend_radius` | yes | ignored | read only with blends, which are refused | motion adaptive_v2.rs:80 | #7801 |
| `rest` | yes | refused by name | none only | app v2/pocket.rs:184-186 | #7801 |
| `corner_relief` | yes | refused by name | the default only | motion adaptive_v2.rs:95-97 | #7801 |
| `tilt` | yes | refused by name | none only | app v2/pocket.rs:181-183 | #7802 |
| `pass_start` | yes | refused by name | Auto only | app v2/pocket.rs:187-189 | #7801 |
| `picks` | yes | refused by name | no start pick and no exit pick | app v2/pocket.rs:190-192 | #7801 |

Inputs of the job that are not fields: straight walls, outlines that are
not star-shaped, islands and several outlines (#7800), and a rotated WCS,
compensation, Boundary, the other sources and the tool kinds (#7802). The
old planner's fallback to offset rings is #7377.

## 2D Offset

V2 plans each closed outline, with or without islands, as the 2D Pocket
does (#7791): a helix entry, the clearing and a finish lap (#4884). Each
option that it does not plan is refused by name, in the name of 2D Offset. An
outline with a sharp inside corner (a rectangle) is refused by the kernel
stages, as for the 2D Pocket.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `stepover` | yes | planned | the ring step | `planner_compare_offset::v2_offset_of_a_round_area_neither_gouges_nor_leaves_stock_and_is_held` | #4884 |
| `stock_to_leave` | yes | planned | left on the wall: the walls move in by it; a pocket that it fills or splits is refused by name | `planner_compare_offset::v2_offset_leaves_the_stock_to_leave_on_the_wall` | #4884 |
| `clearance_z` | yes | planned | the rapid plane, and the air above each level for the helix | motion pocket_v2.rs:247, 283 | #4884 |
| `retract_z` | yes | planned | the hop plane of the Retract level and pass links (#7796) | `planner_compare_pocket_frames::v2_pocket_plans_the_retract_and_keep_down_links` | #4884 |
| `top_z` | yes | planned | the first level | `planner_compare_offset::v2_offset_plans_its_levels_from_the_true_stock_top` | #4884 |
| `bottom_z` | yes | planned | the last level | `planner_compare_offset::v2_offset_of_a_round_area_neither_gouges_nor_leaves_stock_and_is_held` | #4884 |
| `stepdown` | yes | planned | the level ladder | motion pocket_v2.rs:250 | #4884 |
| `feed` | yes | planned | the feed of the rings and the lap | motion pocket_v2.rs:284 | #4884 |
| `plunge_feed` | yes | planned | the feed of the helix | motion pocket_v2.rs:284 | #4884 |
| `climb` | yes | partly planned | climb; conventional is refused | `planner_compare_offset::v2_offset_refuses_each_feature_it_does_not_plan_by_name` | #7795 |
| `entry` | yes | partly planned | Helix; Plunge and Ramp are refused | `planner_compare_offset::v2_offset_refuses_each_feature_it_does_not_plan_by_name` | #7794 |
| `helix_radius` | yes | planned | the radius of the helix entry | motion pocket_v2.rs:244 | #4884 |
| `links` | yes | partly planned | the ramp angle of the helix, each level and pass link (#7796), the Helix transition; cutter compensation, each other level transition, a helix pitch and each Lead in / Lead out approach setting that is not its default are refused | motion pocket_v2.rs:79-83, motion v2_links.rs:32-52, motion pocket_v2_links.rs:29-36, `planner_compare_pocket::v2_pocket_refuses_each_feature_it_does_not_plan_by_name` | #7792, #7796 |
| `blend_turns` | yes | refused by name | off only | `planner_compare_offset::v2_offset_refuses_each_feature_it_does_not_plan_by_name` | #7794 |
| `blend_radius` | yes | ignored | read only with blends, which are refused | motion pocket_v2.rs:64, 73-75 | #7794 |
| `corner_relief` | yes | refused by name | the default only | motion pocket_v2.rs:76-78 | #7795 |
| `tilt` | yes | refused by name | none only | app v2/contour.rs:151, app v2/pocket.rs:181-183 | #7796, #7945 |
| `pass_start` | yes | refused by name | Auto only | `planner_compare_offset::v2_offset_refuses_each_feature_it_does_not_plan_by_name` | #4884 |
| `picks` | yes | refused by name | no start pick and no exit pick | app v2/pocket.rs:190-192 | #4884 |

Inputs of the job that are not fields: as for 2D Pocket. The start sides
Inside and Outside wait for islands (#7791) and an entry from the outside.

## Face

V2 plans a Face of a box stock (the Stock as the source, zigzag rows, flat end mill or face mill, one or several levels), entered from proved air beside the stock (#4885). The kind issue is #4885. One-way rows have no field and are not planned (a new field is an issue of its own).

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `floor_stock` | yes | planned | the final plane is Cut Z with the allowance; the last level is exact | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `stepover` | yes | planned | the step is held to the flat, the rows are spread evenly at or under it | `face_v2_tests::the_step_is_held_to_the_flat_and_a_lead_edge_to_its_height` | #4885 |
| `clearance_z` | yes | planned | every traverse and retract | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `cut_z` | yes | planned | the exact resolved final plane | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `top_z` | yes | planned | explicit and automatic first level | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `stepdown` | yes | planned | single and staged ladders; a level deeper than a lead edge is refused | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `feed` | yes | planned | rows and stay-down connectors | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `plunge_feed` | yes | planned | each descent (the converter feeds it from the clearance plane, #8782) | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `climb` | yes | planned | both first directions | `planner_compare_face_cases::the_matrix_of_valid_jobs_is_clean_by_the_measure` | #4885 |
| `blend_turns` | yes | refused by name | sharp turns only | `face_v2::supported` | #4885 |
| `blend_radius` | yes | ignored | read only with blends, which V2 refuses | `face_v2::supported` | #4885 |
| `holes` | yes | partly planned | Lift over on a box with no hole; the other two are refused | `face_v2::supported` | #4885 |
| `tilt` | yes | refused by name | upright only | `v2::face::check` | #4885 |
| `picks` | yes | partly planned | equal steps are planned; a start or exit pick is refused | `v2::face::check` | #4885 |

Inputs of the job that are not fields: a model outline, a picked face or chain, a DXF source, round bar stock, stock made from a model, stock carried from an earlier setup, Boundary settings, 'Do not touch' items, a rotated WCS, an earlier operation that cuts the stock and steel in the reach of the rows are refused by name (`v2::face::check`; the unit test `each_job_value_that_v2_does_not_plan_is_refused_by_name` of that file).

## Circular

V2 plans a flat round pocket or hole as one unbroken path of arcs for each level (#4888): in near the centre, a spiral out, one circle on the wall, away from it, one lift. The kind issue is #4888. A boss, spring passes and a helical wall have no field on the page and are not planned.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `center` | yes | planned | the typed centre, or the centre of the picked circle | `planner_compare_circular_cases::a_picked_round_floor_hands_its_circle_and_its_allowances_are_exact` | #4888 |
| `radius` | yes | planned | the typed radius, or the one of the picked circle; no room for the tool is refused | `planner_compare_circular_cases::a_picked_round_floor_hands_its_circle_and_its_allowances_are_exact` | #4888 |
| `vault` | yes | refused by name | flat floors only | `circular_v2_tests::each_setting_that_is_not_planned_is_refused_by_name` | #4888 |
| `pass_start` | yes | partly planned | Auto and Inside: always from the inside out; Outside is refused | `circular_v2_tests::each_setting_that_is_not_planned_is_refused_by_name` | #4888 |
| `stepover` | yes | planned | the radial step of a turn is at most the stepover; over the tool radius is refused | `circular_v2_tests::no_turn_takes_more_than_the_stepover_and_the_wall_circle_takes_its_allowance` | #4888 |
| `stock_to_leave` | yes | planned | the wall circle moves in by it | `planner_compare_circular_cases::a_picked_round_floor_hands_its_circle_and_its_allowances_are_exact` | #4888 |
| `clearance_z` | yes | planned | every traverse and lift; it must be above the top of the whole stock | `planner_compare_circular::the_seeded_circular_is_planned_and_beats_the_old_path_on_the_wall` | #4888 |
| `retract_z` | yes | ignored | no hop between rings exists; the value is checked as by the old planner | `circular_v2_tests::each_setting_that_is_not_planned_is_refused_by_name` | #4888 |
| `top_z` | yes | planned | the ladder starts at the higher one of Top of Part and the stock over the hole | `planner_compare_circular_cases::a_faced_block_starts_the_ladder_at_the_face` | #4888 |
| `bottom_z` | yes | planned | the last level is exact; under the bottom of the stock is refused | `planner_compare_circular_cases::a_picked_round_floor_hands_its_circle_and_its_allowances_are_exact` | #4888 |
| `stepdown` | yes | planned | no level is deeper than it or than the flute | `circular_v2_tests::the_shank_and_the_holder_are_read_against_the_raw_top` | #4888 |
| `feed` | yes | planned | each arc in the plane of a level | `planner_compare_circular::the_seeded_circular_is_planned_and_beats_the_old_path_on_the_wall` | #4888 |
| `plunge_feed` | yes | planned | the plunge and the helix | `planner_compare_circular::the_seeded_circular_is_planned_and_beats_the_old_path_on_the_wall` | #4888 |
| `climb` | yes | planned | off: the exact mirror | `circular_v2_tests::conventional_is_the_exact_mirror` | #4888 |
| `entry` | yes | partly planned | Plunge and Helix, near the centre; Ramp and Arc are refused | `circular_v2_tests::each_setting_that_is_not_planned_is_refused_by_name` | #4888 |
| `helix_radius` | yes | planned | never made smaller; a radius over the room is refused with the largest one that fits | `circular_v2_tests::the_short_form_and_a_helix_on_the_ring_have_no_spiral` | #4888 |
| `links` | yes | partly planned | the ramp angle is the helix angle, equal steps are planned; a typed pitch, another transition, a stay-down level link, a lead-out and compensation in the control are refused | `circular_v2_tests::each_setting_that_is_not_planned_is_refused_by_name` | #4888 |
| `tilt` | yes | refused by name | upright only | `v2::circular::setting_refusal` | #4888 |
| `picks` | yes | refused by name | it starts near the centre and leaves away from the wall | `planner_compare_circular_cases::each_setting_that_v2_circular_does_not_plan_is_refused_and_keeps_the_old_path` | #4888 |

Inputs of the job that are not fields: Stock, a whole model and picks are planned; stock of any shape is taken as solid up to its highest point. A DXF source, Boundary settings, 'Do not touch' items, a rotated WCS, a tool with no flat bottom or with a diameter that is not its swept one, a shank or a holder that would stand in the wall, a fixture in the reach of the tool and an unknown top or bottom of the stock are refused by name (the unit test `each_job_value_that_v2_does_not_plan_is_refused_by_name` of app v2/circular.rs). An operation ahead that lowered the stock over the hole lowers the first level; the shank and the holder are still read against the top of the whole stock.

## Bore

All parameters: not wired. Kind issue #4889.

## Thread

All parameters: not wired. Kind issue #4890.

## Trace

All parameters: not wired. Kind issue #4891.

## Engrave

All parameters: not wired. Kind issue #4892.

## 2D Chamfer

All parameters: not wired. Kind issue #4893.

## V-Carve

All parameters: not wired. Kind issue #4894.

## Slot

All parameters: not wired. Kind issue #4896.

## Trochoidal slot

V2 plans one straight slot from its end `a`: a helix, the strokes along the
slot, one climb lap on the walls (#4897). The contact angle, the walls and the
floor are read off the moves. Each option that it does not plan is refused by
name.

| Parameter | Old planner | V2 | What V2 does | Law, test or code | Issue |
|---|---|---|---|---|---|
| `a` | yes | planned | the end where the cut starts | `planner_compare_slot::v2_trochoidal_slot_clears_the_slot_within_the_limit_and_is_held` | #4897 |
| `b` | yes | planned | the other end of the straight slot | `planner_compare_slot::v2_trochoidal_slot_clears_the_slot_within_the_limit_and_is_held` | #4897 |
| `width` | yes | partly planned | each width in which the kernel finds a turn-back; a slot not much wider than the tool is refused | `trochoid_v2_tests::what_v2_does_not_plan_is_refused_by_name` | #4897 |
| `loop_width` | yes | refused by name | Auto only: the slot is cut to its walls | motion trochoid_v2.rs:88-90 | #4897 |
| `step` | yes | planned | the largest forward step; smaller where the engagement limit asks for it | `trochoid_v2_tests::a_coarse_step_is_cut_to_hold_the_limit_and_the_note_says_so` | #4897 |
| `max_engagement` | yes | planned | the limit of the measured contact angle | `trochoid_v2_tests::a_slot_is_cleared_to_its_walls_within_the_engagement_limit` | #4897 |
| `ret` | yes | planned | Microlift and Retract | `trochoid_v2_tests::the_returns_are_lifted_by_the_user_setting` | #4897 |
| `smoothing` | yes | ignored | the strokes round each turn by the forward step; a note of the path says so | motion trochoid_v2.rs:380-385 | #4897 |
| `stock_to_leave` | yes | planned | stays on the walls | `trochoid_v2_tests::each_level_is_cleared_and_stock_to_leave_stays_on_the_walls` | #4897 |
| `clearance_z` | yes | planned | the rapid plane between levels | motion trochoid_v2.rs:302 | #4897 |
| `retract_z` | yes | planned | the plane of the hops of one level | motion trochoid_v2.rs:297 | #4897 |
| `top_z` | yes | planned | the first level; stock over it is cut too | `planner_compare_slot::v2_trochoidal_slot_cuts_stock_over_top_of_part_and_follows_a_rotated_wcs` | #4897 |
| `bottom_z` | yes | planned | the last level | `planner_compare_slot::v2_trochoidal_slot_clears_the_slot_within_the_limit_and_is_held` | #4897 |
| `stepdown` | yes | planned | the level ladder | motion trochoid_v2.rs:319 | #4897 |
| `feed` | yes | planned | the feed of the strokes and the lap | motion trochoid_v2.rs:287 | #4897 |
| `return_feed` | yes | planned | the feed of a lifted return | motion trochoid_v2.rs:218 | #4897 |
| `plunge_feed` | yes | planned | the feed of the helix and of each move down | motion trochoid_v2.rs:287 | #4897 |
| `climb` | yes | partly planned | climb; conventional is refused | motion trochoid_v2.rs:85-87 | #4897 |
| `picks` | yes | refused by name | no start pick and no exit pick; the equal-steps ladder is planned | app v2/trochoid.rs:45-47 | #4897 |

Inputs of the job that are not fields: a curved centerline, a 3+2 tilt, a DXF
sketch, Boundary settings, 'Do not touch' items and a tool that is not a flat
end mill are refused by name. A rotated WCS is planned.

## Slot Undercut

All parameters: not wired. Kind issue #4898.

## 3D Pocket

All parameters: not wired. Kind issue #4887.

## How the old-planner column was checked

Each `yes` cell of 2D Contour, 2D Pocket and 2D Adaptive was checked on
`main` (2026-12-22) with a probe. The probe generates the old path of a
picked square pocket (and of a picked round pocket for `tolerance` and
2D Adaptive `stepover`) with one value and with a second value of the
field, and compares the moves. A field that is read only under another
option was probed with that option on:

| Kind | Fields | Setting of the probe |
|---|---|---|
| 2D Contour | `retract_z` | Retract level and pass links |
| 2D Contour | `tolerance` | the round pocket (the square one has no arc to fit) |
| 2D Contour | `tab_width`, `tab_height` | tabs on |
| 2D Contour | `helix_radius` | the Helix entry |
| 2D Contour | `blend_radius` | blends on |
| 2D Contour | `finish_feed` | the finish sequence on |
| 2D Pocket | `optimal_load` | the Offset rings strategy (`steps_by_load`) |
| 2D Pocket | `pass_start` | the Waterline strategy |
| 2D Pocket, 2D Adaptive | `helix_radius`, `blend_radius` | the Helix entry, blends on |
| 2D Adaptive | `retract_z` | Retract level and pass links |
| 2D Adaptive | `plunge_feed` | the Plunge entry |
| 2D Adaptive | `troch` | the Trochoidal method |

A value that the old planner refuses by name on the probe job counts as
read: 2D Contour `side` (Outside on a hole), `tilt` of the three kinds (a
tilted plane on a picked selection), `corner_relief` of 2D Pocket and 2D
Adaptive (the relief leaves the stock), and 2D Adaptive `rest` (an entered
previous tool; the previous-operations source plans). 2D Contour
`chain_overrides` is read by the sketch contour
(`crates/app/src/operation/contour_sketch_pick.rs:328-330`) and was not
probed. The `picks` cells follow `KindInfo::pick()`.

Result: each other field changed the path. 2D Adaptive `stepover` did
not: 2 against 3 and 0.5 against 50 give the same moves on the square
pocket with Spiral, 2 against 3 with Trochoidal, and 0.5 against 3 on the
round pocket. Its cell is `no`, and the test
`v2_parity_adaptive_stepover_changes_no_old_path` keeps it so.

