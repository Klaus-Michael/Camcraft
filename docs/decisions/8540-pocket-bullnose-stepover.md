## #8540 - a 2D Pocket stepover is held to what the tip of the tool clears

**Decided:** The stepover of a 2D Pocket reads the flat at the tip of the
tool, not only its diameter (`operation::waterline_reach`, the door of
#8136 and #8407): the rings of Waterline take at most half the flat, the
rows of Zigzag take at most the whole flat (the shaped guard of #8407 - a
tool that is flat over its whole diameter keeps the planner's diameter
limit), and Auto reads the ring limit at half a stepover and under, where
`PocketStrategy::resolve` lays the rings of Waterline on a round outline,
and the row limit above it. With rest machining on, `machining2d::rest_strategy`
maps Auto to the rings of Waterline at every stepover, so there Auto reads the
ring limit everywhere. A wider stepover is refused by name and nothing posts. Adaptive and OffsetRings stay out of this law: the load
steps their passes, and #5619 already refuses a stated stepover under
them; the load step against the tip flat is measured and recorded under
**Not covered** before the exclusion stands.

**Why:** The planner's limit (`PocketParams::validate`) reads the diameter
only - it bounds `tiling_step` against `d` for the rows and half `d` for
the rings, and the `Tool` (with its flat) is not known there; the app's
door in `collect_job` (`waterline_reach::check`) runs for every kind and
for both planners, so it is the place that reads the tip (worker-2's
reading, comment 8021287128). A 6 mm bull-nose with a 1 mm corner radius
(4 mm flat) left 0.859 mm of material at a 6 mm Zigzag stepover, and its
Waterline at 3 mm stood 3.000 mm from the tool centre - wider than the 4 mm
flat reaches. A square end mill measured 0.000 at the same stepovers, so
the shape of the tip is the missing term. A tier boundary at half the
diameter alone would not be enough for a shaped tip: `resolve` lays rings
for Auto at half a stepover and under on a round outline, so the ring
limit is enforced inside that tier too (worker-2's comment 8021917954 -
refusal by name is one of its two safe ways, and the issue's own
recommendation). Rest machining reads the same door:
`machining2d::rest_strategy` maps Auto to the rings of Waterline at every
stepover, not only inside the half-diameter tier, so under rest the ring
limit is the one Auto lays at any stepover; without it an Auto stepover
over half the diameter passed the check and left bands (the pre-read of
#8833, comment 8051757864).

**Dropped:**
- Auto at the ring limit always (the issue's literal wording): a square
  end mill's Auto rows are legal to the diameter (#8407), and a uniform
  ring limit would refuse Auto in (half the diameter, the diameter] - a
  regression against current main. The tiered rule mirrors `resolve`'s own
  half-diameter threshold, so Auto reads the limit of what it lays.
- A new field in `PocketParams` for the tip: the app's door
  (`waterline_reach::check` in `collect_job`) holds the `Tool`, and the
  planner stays as it is (#8407 dropped the same for the same reason: the
  struct literals would all change).
- Reading the outline shape at the door: the door is geometry-free, so the
  stamp (`stamp_8540`) and the check read one law. The cost is that Auto
  in (the ring limit, half the diameter] is refused on a non-circular
  outline too, where the rows would have cleared - visibly refused and
  recoverable with a stated Zigzag or a smaller step (Prime Directive:
  refuse rather than pass silently).
- Giving the planner Zigzag in place of Auto above the ring limit
  (worker-2's second safe way, its old `planned(tool, how, step)` at
  `git show e43c318e19:crates/app/src/operation/waterline_reach.rs`,
  removed in #8502's head because the 3D Auto never lays rings): it
  changes the moves, needs the override to flow into the planner, and the
  stamp would have to cover an Auto over the ring limit even when not
  refused. The issue recommends refusal by name, which is the smaller
  recorded change (comment 8021917954).

**Moved readings:** A saved 2D Pocket that is now refused reads Stale one
time (`stamp_8540`, the salt `pocket2d-stepover-reach-8540`); every other
strategy, stepover and kind keeps its stamp. The stamp's input also carries
the rest setting, so the one-time Stale covers a saved operation whose rest
is on or changed.

**Tests:** `crates/app/tests/operations/pocket_stepover.rs` - four named
refusals on BB-0600-R1 (Zigzag 6.0, Waterline 3.0, Auto 2.5 at the ring
tier, Auto 4.5 at the row tier), each holding the post; the round-outline
pin the issue's author asks for (Auto 2.5 on a round pocket refused at the
ring limit, Auto 2.0 generating); five within-limit cases still generate
(the bull-nose at the flat, half the flat and the ring limit, the square
end mill's rows to its diameter and its Auto at half the diameter); and
the law's own geometry read from the square end mill's passes at the
issue's grid - nothing stands at the limits, about a millimetre stands at
the 6 mm Zigzag and at least the corner radius at the 3 mm Waterline. The
rest rows the pre-read asks for: the bull-nose's Auto with rest at 3.5 is
refused at the 2 mm ring limit and holds the post, with the message naming
the rest mapping, and the end mill's Auto with rest at 3.5 is refused at
its 3 mm ring limit and holds the post; both generate at their limits with
rest (2.0 and 3.0), and the end mill's Auto at 3.5 generates without rest -
rest is what moves the law. The stamp carries the same reading
(`rest_maps_auto_to_the_rings_in_the_stamp`: refused at 3.5 and held at
2.0 on the bull-nose, at 3.0 on the end mill; Zigzag keeps the rows law
under rest). A ball end mill is refused for the 2D Pocket kind, so it
carries no case.

**Not covered:** the load step of OffsetRings against the tip flat.
`PocketParams::validate` bounds `tiling_step` (= the optimal-load step,
`load * diameter`) against half the diameter, which passes half the flat of
a shaped tip: on the 6 mm bull-nose a load above a third leaves rings
wider than its 2 mm ring limit. **Measured (the issue's grid on
BB-0600-R1): OffsetRings at the door's maximum load 0.5 leaves 1.0000 mm
standing; the default load 0.1464 leaves 0.0000 mm (safe).** The gap is
real and pre-existing, and the 3D kinds do not check it either. It is
reported as a finding with the measurement, not fixed here: this issue is
the stepover field, the load step is a different parameter, and #5619
governs the stated stepover under OffsetRings. Adaptive is refused for the
2D Pocket kind outright ("Adaptive clearing lives in the 2D Adaptive
operation now"), so it never reaches this door.

The Offset2D kind is outside the door too: `spaced` returns None for
`OpParams::Offset2D`, and its generate arm builds the planner's `PocketParams`
with its own stepover, so only the diameter bound of `PocketParams::validate`
holds it while its rings step by that stepover. A 6 mm bull-nose at 3 mm
leaves what the issue's Waterline row left. Recorded as a finding from the
pre-read of #8833 (comment 8051757864), not fixed here: the kind is outside
this issue's scope, and covering it would read that kind's stepover at the
door.

**Change later:** low. One module holds the limits
(`operation::waterline_reach`).