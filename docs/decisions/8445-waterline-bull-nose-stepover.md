## #8445 - One continuous Waterline stepover limit from square mill to ball

**Decided:** `operation::waterline_reach::limit` returns `max(flat / 2, ball_limit)` where `flat = Tool::face_width()` and `ball_limit` is the stepover leaving a ridge of `BALL_RIDGE` (0.1) of the effective tip diameter (`min(diameter, flat + 2 * tip_corner_r)`). There is no branch or jump at `flat < NO_FLAT`. The refusal wording in `check` keeps the existing prefix and names the narrow-flat ball-ridge rule when `ball_limit` governs.

**Why:** On a 6 mm bull-nose with `corner_r = 2.5 mm` (`flat = 1.0 mm`) or `corner_r = 2.999 mm` (`flat = 0.002 mm`), the old branch jumped from `0.500 mm` and `0.001 mm` up to `1.800 mm` for a `3.0 mm` ball. For any fixed tip diameter `r = flat / 2 + corner_r`, increasing `flat` strictly reduces the ridge height at a given stepover `s`, so `s = ball_limit` always keeps the bull-nose ridge strictly below the ball's permitted ridge (`0.600 mm` for a 6 mm tool). Square end mills and small-radius bull-noses (`flat / 2 >= ball_limit`) keep `flat / 2` unchanged with zero ridge. Using the effective tip diameter keeps indexable mills with a lead angle below 90 degrees bounded by their tip width.

**Dropped:**
- Solving `corner_r - sqrt(corner_r^2 - (s - flat / 2)^2) = BALL_RIDGE * d` directly for every bull-nose: for a 6 mm tool with `corner_r = 1.0 mm`, that would raise the limit from `2.000 mm` to `2.917 mm` (wider than a ball and changing the #8136 limit).
- Clamping bull-noses to zero ridge with an arbitrary lower bound: that keeps the discontinuity against a ball and still refuses practical stepovers on large-radius bull-noses.

**Cost / Change later:** One helper (`limit`) and its explanation branch in `crates/app/src/operation/waterline_reach.rs`. No file format or parameter changes. Raising or lowering `BALL_RIDGE` moves the bull-nose floor and the ball limit together.
