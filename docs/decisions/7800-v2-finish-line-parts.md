## #7800 - the finish step of a plan carries line parts

**Decided.** A V2 2D Adaptive lap with straight walls is refused by the fit
of the spiral recipe (`fit_round` takes round runs only). The lap fit that
splits a lap into arcs and line moves exists (`fit::fit_lap`, #7776, used by
V2 Contour), but the finish step of the kernel plan (`plan::FinishRun`) and
the converter's finish lap carried arcs only. This PR is the shared-stage
part of #7800: the plan and the converter take line parts. No recipe
changes, so no path changes; the recipe that uses it (the spiral recipe's
lap fit, for 2D Adaptive) is a later PR (**Path kernel on main**: a recipe
PR changes no shared stage).

- `FinishRun` holds `FitPart`s. `FinishRun::new(pts, arcs)` stays (each arc
  one part), and `FinishRun::with_parts(pts, parts)` takes line parts. A
  line part has no depth of its own, so a run with a line part must be flat:
  each point at the depth of the first, else `FINISH_LINE_NOT_FLAT`. The
  join checks of `new` hold for each part (a line's ends at the run's
  depth). The accessor `arcs()` became `parts()`, so that no reader can skip
  a line part in silence.
- The converter writes each line part as one G1 move at the cut feed, at
  the depth of its run. A run of arcs only is checked as before (each
  proved point along the arcs within 0.005 mm). A run with a line part is
  split at the end of each part (a part of `fit_lap` ends on a point of the
  run): the points of an arc part along that arc, the points of a line part
  on that line, each within 0.005 mm. A point off its arc, an arc part that
  ends on no point of the run, or points after an arc as the last part are
  refused by the arc's name (`FINISH_ARC_FIT`); the same for a line part by
  the line's name (`FINISH_LINE_FIT`). Dropped: one
  check of the whole run against a polyline of the parts, which does not
  say which part a point belongs to.
- The line check ignores the order of the points along the line; the arc
  check does not. That is safe because each point is measured to the
  **segment** of the part, not to the endless line, and the G1 runs from
  the end of the part before to the end of this one. A retrace inside the
  segment (chords 0, 8, 2, 10 along it) is one forward G1 over the same
  segment, which cuts nothing the proved moves did not and leaves nothing
  out. An excursion past either end is off the segment and refused
  (`FINISH_LINE_FIT`). Stage 8 does make such a line: `fit_lap` tests only
  that the points are straight, so chords 0, 12, 10 give one line from 0
  to 10 that would drop the 2 mm out to 12.
- The flat check reads every point of the run, not only its ends: the line
  check is in the plane only, so it is the one guard of depth inside a line
  part (`fit_lap` makes one line of a wall with a raised point).

**Laws.** pathkernel `plan_finish::a_flat_run_takes_line_parts_that_join_its_arcs`
(a last point and a point inside the run over the depth) and
`a_line_part_over_a_lowered_point_is_refused_by_name` (the check reads both ways);
motion `kernel_emit::finish_tests::a_finish_lap_with_straight_walls_becomes_one_g1_move_for_each_line_part`,
`a_line_part_off_its_proved_points_is_refused_by_name`,
`a_part_that_ends_on_no_proved_point_is_refused_by_name`,
`an_arc_part_off_its_proved_points_among_lines_is_refused_by_name`,
`an_arc_part_that_ends_on_no_proved_point_is_refused_by_name`,
`proved_points_after_the_last_part_are_refused_by_name`,
`proved_points_after_a_last_arc_part_are_refused_by_its_name`,
`a_line_part_within_the_fit_tolerance_of_its_points_is_written` and
`the_line_moves_of_a_lap_over_the_floor_are_at_its_depth`; on the parts
`fit_lap` makes, motion `kernel_emit::finish_line_tests::a_line_part_that_does_not_cover_its_proved_points_is_refused_by_name`
(chords out 2 mm past the end of the line, or 3 mm before its start) and
`a_line_part_over_a_raised_proved_point_is_refused_by_name` (and its
lowered twin, `a_line_part_over_a_lowered_proved_point_is_refused_by_name`). The refusal
row of the line check is at 0.006, just over the tolerance. The laws of
#7613 run unchanged on round laps, and assert that a round lap has no line
part.

**Comparisons** (**Path kernel on main**, a stage PR): no recipe makes a line
part yet, so each path of each operation at step 3 or later is the same; the
planner comparison suites and the kernel laws are in the gates of the PR,
and no reading moved.

**Cost to change later.** Low: two files of the plan and the converter.
