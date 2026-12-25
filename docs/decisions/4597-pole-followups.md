## #4597 - Beside the pole: the tilt is solved for the held turn; a move with no tip time is timed by the rotary ceiling

Two follow-ups to the rotary-chain solver's pole cases (section 3 of the #4597 record, now in `RECOMMENDED.md`).
Nothing calls the solver yet, so neither changes posted output.

**The tilt is solved for the turn that is held.** Through the pole (`ρ ≤ pole tolerance`) the turn rotary is held: it
keeps the modal angle, or, with no modal pose or a modal turn outside travel, the nearest angle in its travel. The
held turn is now moved into travel first, and the first angle (the tilt) is solved for that held turn, so the tool
axis error stays at most `ρ`. Why: `solve_pose` solved the tilt for the modal angle and only then moved the turn into
travel, so the posed tool axis could be off by up to about twice the pole tolerance. Test:
`beside_the_pole_the_tilt_is_solved_for_the_held_turn_inside_travel` (C travel (170, 190), no modal pose, an axis
0.9e-3 rad off the pole: 1.79e-3 rad off before, within 0.9e-3 after).

**A held turn that leaves the tool axis off the pole tolerance is refused** (takeover of #5879, review blocker).
When the held turn is moved into travel, the tilt cannot always correct the miss: the tilt cannot turn the axis
along its own rotation axis. Example: a tilted spindle on a B/C table, C travel (170, 360), B travel
(0.005, 0.015), `pole_sin_tol` 1e-3: the held C is 170 and the best B leaves the axis 1.79e-3 rad off. Before each
pole pose is accepted, `solve_pose` compares the forward tool axis with the requested axis. A miss above
`asin(pole_sin_tol)` refuses the pose with `UnreachableOrientation` on the turn axis, which names the held angle,
the miss and the bound. The pose is never posted and does not become the modal pose. Chosen: the refusal, because
it is the safe minimum. Dropped for now: a search for another held angle in travel (for example C 360, the same
physical angle as the hold 0), which can find an exact pose; it changes which turn is chosen and needs its own
tie-break rules. Test: `a_held_turn_whose_tool_axis_misses_the_pole_tolerance_is_refused`.

**Near the pole, a move with no tip time is timed by the rotary ceiling.** The near-pole rate check uses the tip
time of the block (`tip length / F`). A move with no tip length (a pure reorientation) and a rapid have no tip time.
Their block time is the rotary bound of 3.10, so the post slows them to the ceiling, and they are not refused for
rate. With no ceiling stated, they are refused, as each move beside the pole is. This was already the rule; the code
comment and this record now say so. Test: `a_move_with_no_tip_time_beside_the_pole_is_timed_by_the_rotary_ceiling` (its rapid moves the tip 10 mm,
so the rule is not limited to a stationary tip).

Cost to change later: both live in `crates/post/src/kinematics/chain_solve.rs` and `segment.rs`, and each has one
pinning test.
