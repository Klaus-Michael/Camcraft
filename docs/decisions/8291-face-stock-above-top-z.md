# docs/decisions - 8291

## #8291 - Cut gate v0.33.0 red: precalc_reading_on_the_dense_face gets a refused Face operation

**What was decided.** The fixture in `crates/app/tests/stock_play_precalc.rs`
(`faced_doc`) now sets the stock box height to 19.5 mm instead of 20.0 mm, so
the stock top stands exactly one 0.5 mm stepdown over the declared Top Z
(19.0). The production check in `crates/motion/src/machining2d/face_stage.rs`
is unchanged, and a debug-lane pin test (`dense_face_fixture_stays_generatable`)
guards the fixture.

**Why.** The PR that changed the result is **#6588** ("fix(face)!: stage a
stepdown from the stock top and rapid to the feed height before each plunge",
merged 2026-12-22, commit `50e435dba4`, "Fixes #6549"). Its `levels()` check
refuses a Face operation whose stock stands over the declared Top Z by more
than the first stepdown: the first bite (stock top minus Top Z) would remove
more than the requested stepdown in one pass. The dense fixture
(`faced_doc(100.0, 0.5, Some(0.5))`, added by `d6723de278` on 2026-11-16, an
ancestor of `50e435dba4`) had stock top 20.0 and Top Z 19.0: a 1.0 mm first
bite against a 0.5 mm stepdown - twice the requested cut. The check is
correct and safe: it refuses exactly the parameter conflict #6549 reported
(stock standing over the face after the operation). The old fixture only
"worked" because the pre-#6588 code left that stock band uncut. The test
measures the playback precalc reading on the dense face (budget, held bytes,
factor-6 keyframe store); it does not test the stepdown levels themselves.
Lowering the stock top to 19.5 keeps the declared Top Z, the 0.5 mm stepdown
and the level sequence (19.0 down to 14.0) the test was written for, keeps
every other fixture's levels identical (`small()` and the 24 mm tests start
at the same 19.0 level with the same steps), and makes the operation valid:
the first bite is exactly one stepdown, and the face removes all stock.

**What was considered and dropped.**
- *Fixing the production check* - dropped: the check implements the #6549
  safety rule; loosening it to accept a 1.0 mm first bite with a 0.5 mm
  stepdown would let one pass cut twice the requested depth.
- *Raising the dense test's stepdown to 1.0* - dropped: it halves the level
  count (11 to 6) and weakens the memory reading the test exists to measure.
- *Moving Top Z to 19.5 in the helper* - dropped: it shifts the level start
  of every fixture that declares a stepdown; lowering the stock top keeps all
  existing level sequences unchanged.
- *Re-recording an expected value* - not applicable: no golden or expected
  number changes; the fixture parameters become valid under the correct check.

**What it would cost to change later.** If #6588's check ever changes its
first-bite rule, this fixture and the pin test need the same re-check: the
stock top must stay within one stepdown of the declared Top Z for every
fixture that sets `top_z`. The pin test turns red at the quick lane when the
combination stops being generatable.