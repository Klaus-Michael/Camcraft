## #8250 - a contour that stays down cuts its lead-out on each level

**What was decided.** A closed 2D Contour ring that stays down between its
levels now runs its lead-out on each level. On each level but the last,
the tool then feeds back along the same moves to the seam, and it
descends there. The rule is the same for the level link Auto (#6548) and
for a stated Keep down link. The "Do not touch" emitter has its own level
loop and follows the same rule.

**Why.** The lead-out ran on the bottom level only. It cut the stock
beside the ring at its full height in one move: 10.5 mm at a stepdown of
4 mm in the input of the issue. With the lead-out on each level, that
stock comes off in the same steps as the ring.

The way back is safe. It has the same centres as the lead-out, which the
lead room proved at that level, and the tool has just cut them. The ring
still steps down without a lift, so #6548 keeps its result.

**Dropped.**
- To keep the lift for Auto when the ring has a lead-out (the way that the
  issue names). Most contours have a lead-out, so #6548 would stop for
  almost all of them. It also gives no rule for a stated Keep down link.
- A warning for a stated Keep down link. The path can be correct, so a
  warning is the weaker result.
- To skip the way out where the lead-out is in air or on the ring. The
  generator does not always know the stock (`stock_footprint` can be
  `None`), and a wrong answer gives the deep cut again. The cost is a
  short feed on each level.

**Limits.**
- With control or wear compensation, a Keep down link is refused as
  before. No way back goes into a compensated span.
- In a "Do not touch" job, a level whose lead-out is blocked has none. The
  keep-out of a deeper level contains that of the level above it, so the
  deeper lead-out is blocked too.

**Stamp.** Saved Auto and Keep down contours with a lead-out read Stale one
time (`stamp_6548::deep_lead_out`). A contour without a lead-out, or with a
Clearance or Retract link, keeps its stamp.

**Cost to change later.** One function, `contour_stay_default::push_lead_out`.
The pins are in `crates/motion/tests/entry_links/contour_lead_out_depth.rs`.
