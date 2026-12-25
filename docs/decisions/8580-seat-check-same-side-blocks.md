## #8580 - Require opposing mod vise blocks for a grip

**What was decided:** Added `jaws_oppose` in `crates/app/src/seat_check_other.rs`. It is true when two blocks have world-XY clamping directions against each other (`dot < -0.98`, within about 11 degrees of parallel). `seat_check_alone::a_pair_grips` (is a parked vise a spare one?) and the "Part hangs here" answer of `seat_check_other::mod_vise` now need such a pair.

The rule asks only where the blocks must hold the part, that is, where the plate stands under it with a gap. A plate that touches the part carries it, and blocks on one side are then its locating stops: that setup posts, as before. Under a gap the finding says that the blocks do not grip the part. "Seat on the stock" is still offered, because the plate carries the part when it is seated.

**Why:** Two fixed blocks touching the stock from the same side are stops, not a grip; counting them allowed a parked vise to become a spare and allowed the setup to post with nothing gripping the part.

**Why -0.98:** The faces of a grip are parallel. Two faces at 120 degrees (`dot = -0.5`) make a wedge that can push the part out, so three blocks at 120 degrees do not count as a grip.

**Considered and dropped:**
- Requiring `JawSide::Fixed` + `JawSide::Adjustable` metadata only: checking world-XY facing direction directly handles rotated blocks, multiple pairs on a plate, and both OD and ID clamping.
- Requiring `(b.pos - a.pos) · dir_a > 0`: dropped so outward-facing ID clamping remains valid.
- A hold for blocks on one side whatever the plate does: it refused two locating stops on a plate that carries the part, and no command answered it.
- A refusal ("add an opposing block") under a gap: it took away "Seat on the stock", which is a correct answer.
- Reading only the blocks that touch: two whole pairs whose adjustable blocks stand off the stock would be named as blocks on one side.

**Cost to change:** Low; `jaws_oppose` is the single helper called by both checks.
