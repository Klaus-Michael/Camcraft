## #8330 - The stay-down ramp of a 2D Contour runs along the rounded ring

**Decided:** The ramp and the helix between two levels (`contour_link::push_stay`) run along the segments of the pass (`walk`) when Blend turns rounded a corner of it. The new module `contour_stay_ramp` holds this. The corner arcs become helical G2/G3 moves (an arc with a Z word), as the wall-side ramp already posts them.

- The rounded ring is shorter than the sharp one. A ramp thus counts its laps again on the rounded length and takes more laps where the angle needs them. A helix keeps its laps: the pitch gives them.
- With tabs, the ring comes to the ramp already rounded (#8471), and `plan_links` counts the laps on that ring. A pin here (`the_ramp_on_a_tabbed_rounded_ring_holds_the_ramp_angle`) keeps the two rules together: with the laps of the sharp ring, that ramp was 2.144 degrees at a limit of 2.046 degrees.
- Where the rounded ring needs more than 64 laps, the level does not stay down. It retracts and enters again from above, and a `level link:` note says so.
- A ring with no rounded corner keeps its ramp on the polyline. Its moves do not change.

**Why:** The level above cut the rounded path, so stock stands in each inside corner from the stock top. The ramp on the sharp ring cut this stock almost two stepdowns deep, at the cutting feed (7.03 mm at a stepdown of 4 mm on the frame of the issue), and no warning named it.

**Considered and dropped:**

- A refusal of Keep down with Blend turns: the correct path exists, and the default link Auto also uses this descent.
- A ramp on the sharp ring with a slower feed: the axial depth stays over the stepdown.
- Short chords in place of the corner arcs: more blocks, and the chords leave the path that the level above cut.
- The rounded path for each ring with Blend turns on: it changes the moves of parts that have no fault (a block, a round part).

**Stamp:** A saved Auto or Keep down contour with Blend turns reads Stale one time (`stamp_8330`), so the old deep ramp is not posted from a saved path. This also marks a ring without an inside corner, because the parameters do not show the ring. A contour without Blend turns, or with a Clearance or Retract link, keeps its stamp.

**Cost to change later:** One module and one call in `push_stay`, and one scoped salt. No stored field, no project format and no parameter changes.
