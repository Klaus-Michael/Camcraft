## #8208 - a march step is tested at the middle of its chord too

**Decided:** `march_chord::off` (`crates/motion/src/finishing3d/march_chord.rs`)
is the step test of the finishing march. It asks the surface at the curve's
middle, as before, and then at the middle of the straight chord. The larger
difference is held to the chord budget. A chord whose middle has no ground
under it is refined, as a curve's middle without ground was.

**Why:** the program holds the chord, not the curve. A curve that keeps its
height around a hill has a middle that agrees with its ends at every step,
so the old test passed at the longest step. The chord cut the hill's side by
the bow of the arc times the slope: 0.024 mm at the default tolerance with a
3.175 mm ball. The program check allows 0.01 mm and held the job, correctly.

**Straight curves:** under 0.001 mm between the two middles (`STRAIGHT`) the
second question is not asked. The raster and Radial lines are always under
it, so they keep every move and their stamps (`stamp_8208.rs`).

**Dropped:**
- Bound the sideways distance between the curve and the chord. The harm is
  that distance times the slope. One bound is too fine on level ground, or
  too wide on a steep flank.
- Test more stations of each chord. It costs each family, the raster too,
  and it is a different change: a fold beside the middle is #8191's.
- Let the program check accept more. It loosens a safety verdict.

**Limits:** the chord to the end of a run has no test at all before #8118. A
refused question at a chord's middle counts in the pattern's "samples
refused" note, as each refused question of the march does.

**To change later:** one constant and one function.
