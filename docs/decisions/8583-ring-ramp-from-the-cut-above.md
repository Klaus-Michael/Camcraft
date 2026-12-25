## #8583 - A ring ramp starts at the cut above it and posts as fitted arcs

**What was decided:** The ramp of a waterline ring onto a vertical or near-vertical wall (#8417) has two changes, in `crates/motion/src/finishing3d/rings_ramp_along.rs`.

1. **Start.** The ramp starts at the last level that this path cut above the ring. The tool goes down at the plunge feed to a point on that cut, not beside it, and ramps from there. The point must stand within half the ball radius of the ramp start, and the model must be clear on the full column. Without such a cut (the first level of a wall), the ramp starts at the approach plane as before.
2. **Fit.** The ramp points are fitted to helical arcs within the chord budget of the ring walk. The proof is on the moves that post, not on the points: exact swept-ball distance to each facet, with the sagitta of the chords taken off the tolerance, and no fitted move steeper than `min(ramp_angle, 45°)`.

The order is: cut above with the fit, cut above without it, approach plane with the fit, approach plane without it. The last one is the ramp of #8417, and its refusals keep their names. The cylinder of the issue (radius 20, height 20, 800 sides, tolerance 0.02) goes from 90,302 to 357 moves at 15 degrees and from 690,952 to 358 moves at 2 degrees, with the settings of the new test (the issue gives 87,488 and 669,382 for its own settings).

**Why:** A column that holds an earlier cut of the same path is open by construction, so no stock model is necessary for the proof. The descent is a `Plunge` and not a rapid. The link pass can then make its upper part a rapid where the stock is proved clear, and a boundary clip cannot leave a rapid in stock.

**Considered and dropped:**
- A start at the top of the stock for the first level: the ring generator does not get the stock. The first ramp of each wall stays long, but it is now a few arcs.
- The same changes for Swarf: its tool tilts after the rings are made, so a proof for an upright tool does not hold. Swarf keeps the ramp of #8417.
- A stamp salt: the old paths are safe, and #8544 added none for the same entry.

**A changed test:** The #5618 operation test used a half-cylinder ridge at 15 degrees as its refused ramp. The lap cap was the reason, and that ridge now generates. A new motion test proves its path (clearance, slope, entries). The operation test keeps its assertions and asks for a 0.1 degree ramp, which the lap cap still refuses.

**Cost to change later:** Low. The planner is one file with one caller. `CUT_REACH` sets how far the start can stand from the cut above.

**Follow-up (non-blocking):** The first case of #8584 (sides that lean out by 0.1 degrees) now generates and has a test. The second case of #8584 was not examined, so #8584 stays open.
