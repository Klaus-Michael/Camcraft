## #8554 - Rotary Flow stops a turn 1e-8 rad short of the pole, not 1e-12

**What was decided (recommended option taken unattended).** `SHORT` in
`crates/motion/src/multiaxis/rotary_flow_letters.rs` is 1e-8 rad. It is now
the same value as in `rotary_shaped_letters.rs` (#8171). This replaces the
"picometre" of item 4 of the #7523 decision: the arc stops 1e-8 rad short
of the pole on each side, and the move that does not travel turns 2e-8 rad.

**Why.** On a bar tilted about Y, the ends of a turn have a `B` that is not
exactly 0 or 180 degrees. A cut pose 1e-12 rad from the pole has an `x` and
a `z` near the float noise of the ends. `atan2` then reads its `B` wrong,
the pieces leave the circle by more than the 1e-7 rad bound, and the whole
operation was refused with a wrong reason (the `B` wrap). At 1e-8 rad the
`A` letter still reads the pole exactly, so the error there is at most
1e-8 rad, a tenth of the bound. `8171-parallel-pole-split.md` has the scan
that selected the value.

**Safety.** No check gets looser. `ON_CIRCLE` stays 1e-7 rad: each piece is
still compared with its circle, and a turn that leaves it is still refused
by name. The tip and the pose of a cut now differ by a share of 1e-8 rad of
the turn, which is 1e-6 mm on a 100 mm stack. The post of these programs is
still held by name (`RestUnjudged`).

**Considered and dropped.**
- Call `split_at_poles` of #8171 from Rotary Flow. That law leaves a turn
  whole where Flow refuses it, so it would remove a refusal. The shared law
  is #8169.
- A larger `ON_CIRCLE` bound. It would accept more error, not remove it.

**Cost to change later.** One constant. #8169 removes this copy.
