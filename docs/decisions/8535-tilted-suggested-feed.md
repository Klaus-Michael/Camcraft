## #8535 - Hold the suggested feed of a tilted (3+2) operation to Z

**Problem.** Following #6981, `cutting_limits::hold_to_driven_axes` checked `follows_slopes` (operation kind) only. A tilted (3+2) Slot, Pocket or Contour drives Z in the program and is judged by the slowest-axis rule (`machine::feed_problem_in`), so on a 5-axis mill whose Z is slower than X and Y (e.g. `Tilt-head 5-axis`: X/Y 5000, Z 3000 mm/min), the suggested 4901 mm/min feed was refused by the app's own machine check (`move 4 feeds 4901 mm/min, Z tops out at 3000`).

**Decided.**
- Added `cutting_limits::is_tilted(p: &OpParams) -> bool`, returning `true` when `p.tilt()` resolves to a frame whose axis is not upright (`!crate::cl::is_vertical(&f.axis)`). That matches `feed_share::posed` exactly.
- `hold_to_driven_axes` also clamps to `machine.feed_ceiling([1.0, 1.0, 1.0])` when `is_tilted(p)` is true, and emits `"this operation is tilted (3+2), so its cuts can drive Z"` instead of the slope note.
- Operations with no tilt (`None`) or a zero tilt (`A = 0, B = 0`, upright axis) keep their X/Y suggestion unchanged.
- `follows_slopes` stays unchanged for operation kinds.

**Why.** The suggestion and the machine check must agree. The tilted case is governed by the slowest-axis check rather than surface slope, so the reason note names tilt instead of slope.

**Dropped.**
- Including tilt in `follows_slopes`: that helper answers whether an operation's kind follows slopes, and would emit the wrong slope-based explanation for tilted planar operations.
- Checking `tilt.is_some()` without testing `is_vertical`: a zero tilt (`A = 0, B = 0`) stands upright and takes the ordinary prismatic path, so it should keep its X/Y suggestion.

**Cost / Change later.** One helper (`is_tilted`) and branch in `crates/app/src/cutting_limits.rs`. No file format or stored parameter changes.
