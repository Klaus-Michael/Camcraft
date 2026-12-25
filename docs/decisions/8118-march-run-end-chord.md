## #8118 - the chord to a run's end is a step of the finishing march

**Decided:** `march_curve` (`crates/motion/src/finishing3d/march.rs`) no
longer pushes the edge of the ground as soon as it has bisected to it. The
edge becomes the limit of the next step, and that step goes through the
arms every step goes through: the break between two surfaces, the test at
the chord's middle, the refinement down to the floor. When the march
reaches the edge, the run is over and the search for the next ground
starts there, as before.

**Why:** the test at the middle is what keeps a chord within its budget
(0.005 mm for the raster, so that a chord stays under the 0.01 mm that the
program check allows). The last chord of a run can be almost a full step
long and had no test. On the relief of the issue it cut 0.0176 mm into the
part, and the program check held the post, correctly.

**The fix is in the march, not in the raster only.** The radial, spiral,
flow, contour, project, flat and morph curves, Swarf, Rotary Parallel and
the 5-axis kinds walk the same march with the same hole. A switch for the
raster alone would keep one law in two versions. Their old caches read
Stale once (`stamp_8118.rs`); the salt names each kind and pattern.

**Follows from "a step like any other":**
- A gap under the last chord that a test finds ends the run at the gap,
  and the ground past it is a run of its own (the bridge law joins the
  two where the ball's sweep is clear). Before, the chord went over the
  gap unasked. This is the one case where more than added points changes:
  the line's later samples start from the new run. On the whole 90 mm
  relief that is 36 places at stepover 0.502 (21 of them a shift of 0.001
  mm only) and 63 at 0.3 (38 of them); every other change is an added
  point. Holding the old end and stepping over the gap was dropped: the
  chord past the gap would again go untested.
- Where the ground steps from one surface to another inside the last
  chord, the run breaks there. Before, one move went across.
- An explicit minimum step floors this refinement too.

**Dropped:**
- Raising what the program check accepts to the finish's tolerance. It
  loosens a safety verdict and hides a real cut.
- A shorter step near each edge. It adds points where no fold asks for
  one.

**Not changed:** the middle test itself. A fold beside the middle of a
chord can still reach up to twice the budget (0.0088 mm on the issue's
window), which the raster's cap of 0.005 mm already counts on.
