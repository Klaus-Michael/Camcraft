## #7858 review addendum - a known gap: the selection route stands law (a) down for sided runs (2026-12-21)

**Recorded (unattended, from the counted review of #7858 / PR #8024, SHOULD-FIX at `generate.rs:761`):**
- The sketch route carries the #7858 fix: its setter requires every item to be an unsided drawn centre-line (`p.items.iter().all(|i| i.open_side.is_none())`), so a sided sketch keeps law (a) in force. The selection route keeps the original #5811 rule: `open_centerline = loops.is_empty() && !runs.is_empty()`, with no sided guard.
- The reported case (a contributor report the reviewer could not reproduce, read only): stock 70x70x10 with a corner notch, two notch walls picked as runs, Side Outside, D10. The run planners use `contour_open_run_sided` with the op side when the part is not solid, so a picked run with Side Outside is an offset ride beside a wall - the same case #7858 removes from the sketch route - yet law (a) stands down and the crossing feeds raise no `Crossing`.
- This is old behaviour of #5811, not a regression of #7858; the review did not make it a blocker of that PR.

**Decided (unattended):** keep the selection-route rule as it is and open a follow-up issue (#8043) to reproduce the reported case and, if it reproduces, apply the same stand-down rule to the selection route (a side other than a plain centre-line ride turns the stand-down off).

**Why:** the reviewer could not reproduce the case, and changing the stand-down of a live feature (#5811) on an unreproduced report risks breaking the unset centre-line selection route, which pins the stand-down in both directions today. A reproduction first is the cheaper and safer order.

**Dropped:** applying the sided guard to the selection route in the #7858 fix without a reproduction.

**Cost to change later:** low. One condition at the selection-route setter; the follow-up issue names the reproduction that decides it.

## #7858 review fix - old caches of sided sketches read Stale once (2026-12-22)

**Decided (unattended, SHOULD-FIX of the counted review at `2ade5966`):** a 2D Contour with a Left or Right chain row writes the scoped salt `sided-sketch-crossing-7858` beside the #4717 side-room salt in `contour_sketch_pick::stamp_authored_direction`. A cache made under the old stand-down reads Stale once and its post waits for a regenerate.

**Why:** the verify verdict for the same input changes (sided chains whose leads cross are now held), and the post gate trusts the warnings a cache carries. The scope is the same as the #4717 salt: only operations with a sided row change their stamp.

**Dropped:** a bump of `GENERATOR_OUTPUT_VERSION`: it stales every cache of every kind, and `stamp.rs` is over 400 lines.
