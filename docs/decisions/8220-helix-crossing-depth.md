## #8220 - A helix reads its depth where it meets another feed

**Decided.** The crossing law (a) of the verifier (`camcraft-sim`
`verify::crossing`) clears a pair of descents whose chords cross with
overlapping Z bands when the two moves are proven to pass every point
where their XY traces meet at different depths, as #7122 does for two
straight descents. For a pair with an XY arc (a helix or a radius-ramp
spiral) the proof reads the two complete curves, not the crossing chord
pair: a meeting anywhere along the moves, a move's end neighbourhood
included, keeps the pair a crossing. Where the proof does not succeed the
pair keeps main's whole-band reading. Two straight moves read exactly as
before (one meeting point, exact depths). Planar pairs keep the one-plane
rule; vertical-plane (XZ, YZ) arcs keep the band.

The proof (`crates/sim/src/verify/crossing_apart.rs`) is a branch and
bound over the two moves' parameter square. A helix is linear in Z over
its sweep (`Move::segments3`, the helix law of the stock engines), and
`Move::chords` reads an XY arc with its radius linear in the sweep, so
each move is `p(t)`, `z(t)` for `t` in `0..=1`. A span pair is dismissed
when its Z ranges (exact: Z is linear in `t`) lie more than
`DESCENT_DEPTH_TOL` (5e-3 mm) apart, or when the two spans' chords lie
farther apart in XY than the most each curve bows off its chord, plus
each move's chord reach, plus 1e-6 mm of slack (over the rounding of the
points and the segment distance's reading of a segment under 1.5e-8 mm
as a point). The chord reach of an XY arc is the larger of the law's
chord tolerance and the bound on its own chords at that tolerance
(`Move::chords`, the same bound over its chord step, so it holds where
the chord count is capped); a straight move has none. The bow is the bound of linear interpolation,
`|p''| h^2 / 8` with `|p''| = hypot(r, 2 |dr / dtheta|)` over a sweep `h`
(valid at any sweep, a circle where `dr = 0`). A span pair neither test
dismisses is halved (the larger span). A pair still open when both spans
are under 1e-7 mm, or after 16,384 halvings, is not proven: it keeps the
band. Proofs are kept per move pair for one law run, so a move pair is
proven once however many of its chord pairs cross.

The law never flags a pair that main does not: the proof only clears
pairs main flags, and a pair it does not clear takes main's decision.
It never clears a pair whose curves meet at one depth: each dismissal is
a sound bound, so a dismissed square holds no such meeting.

**The proof covers the true curves and their chords.** A post that runs
arcs as chords (`linearizeArcs`) moves the tool along chords, not the
true curve, and the verifier's other laws read an arc through
`Move::chords`. A chord of a move at the law's tolerance lies within the
move's chord reach of the curve at the same parameter, and its Z is the
curve's Z at that parameter (`Move::segments3`: Z interpolated at each
joint, linear along the chord). So a span pair whose curves are apart by
more than both chord reaches holds no point where the chords meet at one
depth either, and a cleared pair is apart both on the true curves and on
any chords within the tolerance. Pairs whose curves pass closer than
that (two helices a few microns apart at one depth, whose chords cross)
keep main's band. A post that chords at a coarser tolerance than the
verifier's is outside this bound, as it is for every other law.

**Fuzz against the true curves and main** (`origin/main` `66fbe91249`;
true meetings at one depth anywhere along the moves, ends included;
each of the generators' `crossed_pairs` and the verifier's law counted
alone; tolerances 0.001 to 1.0, the production ones among them):

| Probe | Cases | Lost vs main | Main's false refusals fixed |
|---|---|---|---|
| Broad | 30,000 | 0 | 5,324 of 5,324 |
| Spiral vs line, hard spiral vs line | 6,000 + 6,000 | 0 | - |
| Spiral vs spiral, shallow helix vs line | 3,000 + 4,000 | 0 | - |
| Near-tangent circles aimed at one depth | 20,000 | 0 | - |
| Opposite spirals | 4,000 | 0 | - |
| Tiny arcs (1 to 25 times the tolerance) | 5,000 | 0 | - |
| Arcs over the +-pi seam, Z reversing | 5,000 | 0 | - |
| Many moves per path (multi-turn helices), per move pair | 1,200 paths | 0 | 2,624 of 2,624 |

The law flags no pair that main does not, in any probe. The per-chord
read of the earlier heads lost 12 near-end meetings at the production
tolerances and 1 at 0.1 in these sets (and the counted review's probe);
each is pinned (`crossing_helix_near_end`). A lone near-end meeting under
no crossing chord pair is not flagged on main or here when no other
chord pair of the two moves crosses: law (a) still finds pairs by their
chords, and only the clearing reads the whole curves.

**Why.** A single 3D Pocket with `rest_rough` and a helix entry on a plain
pyramid was held by 19 (offset rings) or 22 (zigzag) crossings. Each pair
was an entry helix of the coarse leg against one of the rest leg; where
they meet in XY they are 0.04 to 1.4 mm apart in Z, so nothing is cut
twice at one depth. #7334 had left arcs on the band rule because
`Move::chords` does not say where each chord lies along the move. The
proof reads the move itself, so that no longer holds. The generators'
entry checks share the predicate (`crossed_pairs`), so they also stop
refusing such helices.

**Dropped.**
- Hand the coarse leg's moves to the rest leg's entry checks (the other
  fix the issue names). It changes the shared ladder, and the verdict on
  other paths of the same shape (two helices stacked at different depths)
  would stay wrong.
- Read each crossing chord pair's depths at its meeting point with a
  sagitta margin (the first three heads of this PR). The margin
  `(sa + sb) / sin` is an estimate for a meeting under that chord pair;
  a meeting within about a chord of a move's end lies under no crossing
  chord pair and was not seen, so a pair main held through its other,
  apart meeting was passed (12 such cases in our fuzz at the production
  tolerances, and the counted review's probe). It also fixed only 2,712
  of main's 5,324 false refusals in the broad fuzz.
- Keep the band on every first or last chord of a move (tried on the
  third head). It closed 3 of those 12 and gave back about a fifth of the
  fixes: the lost meeting is not under an end chord pair either.
- A wider fixed tolerance for arcs. It would hide true crossings of steep
  helices and still hold the 0.04 mm pairs.
- Exact curve intersection (circle-circle, line-circle). There is no
  closed form for a radius-ramp spiral, and the proof's bounds hold for
  both.
- Clear on the true curves alone, 1e-6 mm apart (the fourth head). It
  is sound for the curves, but in the counted pre-review's fuzz 7,346
  cleared pairs had chords at the law's tolerance that cross at one
  depth: a post that runs arcs as chords would cut there twice. The
  chord reach costs a few of the clears (pairs that pass within a chord
  tolerance of each other at one depth) and closes that.

**Cost to change later.** Low: `crates/sim/src/verify/crossing_apart.rs`
(the proof), the `Along` enum in `crossing_meet.rs` and the predicate of
`crossing.rs`. The bucketed law and its all-pairs reference share the
predicate, so they cannot disagree.
