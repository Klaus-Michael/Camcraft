## #8367 - The vertical lead-in height stands down above a level that lands on its cut plane

- **What was decided**: On the wall side of a 2D Contour, a level that has an untabbed level below it keeps its vertical lead-in height only when the level transition is Plunge. With an Arc, Ramp or Helix transition, the dive goes to the cut plane and the lead-in is flat. A `lead:` note names it. The rule is `contour_step::lead_top`, and both ring emitters use it (`contour.rs` and `contour_avoid_emit.rs`).
- **Why**: The dive stops at the height and descends along the lead-in, so a ridge stays under the lead-in. A later dive steps over the same ridge again. An arc, a ramp or a helix lands on the cut plane at the start of the lead-in. The flat lead-in then cut the ridge and the full stepdown in one move (5.333 mm in the issue, up to 8.0 mm, at a stepdown of 4 mm). From a height of 3.5 mm, the rapid to a ramp also went 0.2 mm into the ridge.
- **Considered and dropped**:
  1. Clear the ridge with a second pass along the lead-in - the tool goes to the wall one more time, and with control compensation that pass is outside the compensated span.
  2. Land the arc at the height and let the lead-in descend from there - it changes each contour with an Arc entry and a height, also those that are correct now, and it does not help the ramp and the helix.
  3. Refuse the combination by name - the job can be cut safely without the height on these levels.
- **Not changed**: a Plunge transition, the last level, a level above a tabbed level (a tabbed level is always entered by a dive), the bore side, and the later pieces of a ring that a "Do not touch" item cuts (they read the standing stock).
- **Cost to change later**: one function, and the salt `stamp_8367`, which makes the saved paths of these contours read Stale one time.
