## #8471 - with tabs, Blend turns rounds the contour ring one time for all levels

**Chosen.** A 2D Contour with tabs and Blend turns rounds the corners of its
ring before the levels are cut (`machining2d/tab_round.rs`). Each level, each
ride over a tab and each tab window reads that one ring. A corner that the
fillet law refuses stays sharp on each level.
The rounded ring keeps the points that the walls have; only a corner arc gets
points of its own.
The level links count the laps of a stay-down ramp on the rounded ring too
(`tab_round::plan`). Where that ring needs too many laps, the level retracts
and says so.

**Why.** Each cut rounded its own corners. A tabbed level starts and ends at
its tabs, and the ride over a tab followed the ring as it was drawn, so some
corners stayed sharp there. The whole levels had left stock in these corners,
and the tool cut all of it at once: 8.95 mm on the ride and 12 mm on the
tabbed level, for a stepdown of 4 mm. With one ring no level enters a corner
that the level above did not cut.

**Dropped.**
- To round the ride only: the first and last corner of a tabbed cut, where a
  tab stands in the corner, stays sharp.
- To refuse tabs with Blend turns: a safe path exists.
- To sample the whole rounded ring in steps of 0.05 mm (the first form of this
  change): each cut fits its arcs again, and on a wall with a radius of 200 mm
  such steps are too flat for the fit. The wall came out as thousands of short
  lines. Found in the pre-check of PR #8487.
- To count the ramp laps on the sharp ring, as before: the rounded ring is
  shorter, so the ramp of a level link was 2.144 degrees at a limit of 2.046
  degrees. To count them again when the ramp is posted: too late to retract.
- To cut the corner stock in steps: more moves for stock that Blend turns
  leaves on purpose.

**Moved readings.** A 2D Contour with tabs and Blend turns: the corner at the
seam is now rounded too, and the tab windows are measured on the shorter
rounded ring. Such a cache reads Stale once (`stamp_8471`). A contour without
tabs, or without Blend turns, does not change.

**Not covered.** The ramp between levels with Keep down and Blend turns, with
no tabs (#8330).

**Cost to change later.** Low: one file and its calls.
