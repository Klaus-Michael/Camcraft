## #8191 - each finishing curve that walks the march has the raster's chord cap

**Decided:** `march_chord_budget` (`crates/motion/src/finishing3d/validate.rs`)
is the one chord budget of the finishing march: `chord_budget`, never more
than `MARCH_CHORD_CAP` (0.005 mm). The raster, radial, spiral, morphed
spiral, contour, flat, project, flow and morph curves read it. Before, the
raster alone had the cap, written in its own file.

**Why:** the march tests a chord at its middle. A fold beside the middle can
stand up to twice as deep in the chord, and the program check holds a cut
deeper than 0.01 mm. A quarter of the default tolerance is 0.0125 mm. On a
plain roof the Radial, Spiral, Contour and Flow patterns cut up to 0.0138 mm
into the part with chords that their own budget allowed, and the program
check held the post, correctly.

**What it costs:** above a tolerance of 0.02 mm these paths get more points.
They are not only added points: the march grows its step again after a
refinement, so the points after one fall elsewhere on the same curve. On the
issue's five held roof jobs that is 4 to 8 % more chords. On a whole 90 mm
rippled relief it is 35 % more for Radial and 28 % more for Spiral. On a
dense mesh, a smooth R10 dome at tolerance 0.05, the feeds with the cap are 25 %
(Radial), 22 % (Flow) and 40 % (Contour, Project) more than with the cap lifted
(read on `main` `4c146ba9c5`). At 0.02 mm or
finer, and with a stated chord tolerance of 0.005 mm or finer, the budget is
the same number and no move changes. `stamp_8191.rs` salts only the
operations whose budget the cap lowers, 5-Axis Flow included, so only their
old caches read Stale.

**Dropped:**
- Keep the wide budget and let `generate` warn. The job stays held.
- Let the program check accept the finish's own tolerance. It loosens a
  safety verdict and hides a real cut.
- Put the cap inside `march_curve`. The callers would then name one budget
  and get another, and the raster's bridge reads the same number.

**Read with #8118:** `8118-march-run-end-chord.md` (PR #8128) says that the
budget is "0.005 mm for the raster". With this change it is 0.005 mm for
each curve that walks the march. The chord to the end of a run, which has no
test at its middle, is #8118's; this change does not cover it. The rippled
relief needs both: it is held with either one alone missing (Radial and
Spiral at tolerance 0.05), and passes with the two together.

**Not changed:** the program check and its 0.01 mm. The arc fits of the
waterline rings keep `chord_budget`: they do not walk the march, and an arc
is fitted to the whole curve, not tested at one point. The panel's hint for
an automatic chord tolerance still says a quarter of the cusp height; that
is true for the rings only, as it was for the raster before.

The cap bounds the tests at the middle of a step: the middle of the curve and
of the chord (#8208). At a coarse tolerance it needs #8118 too, which puts the
last chord of a run under the same test. On a smooth R10 dome (10176 facets,
ball R 1.5875, automatic stepover, depth into the exact sphere) a probe on
`main` `4c146ba9c5` read at most 0.0069 mm at tolerance 0.75 and at 0.05
(Radial, Flow, Spiral, Morphed Spiral, Parallel; Contour and Project 0.0028).
That is one dome, not a proof for each part, and the program check was not run
on these jobs.

History: the review of #8323 read up to 0.082 mm into such a dome (Radial,
tolerance 0.75) on head `5df4f82952`, which had neither #8118 nor #8208.

**To change later:** one constant and one function.
