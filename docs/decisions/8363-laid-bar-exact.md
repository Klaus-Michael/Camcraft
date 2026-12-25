## #8363 - The round sides of a lying bar are exact for a later setup

**What was decided.**

- `Dexel::laid_cylinder` keeps the block's `History` around its
  per-column construction and gives it the analytic section
  (`History.laid`), as `air_outside_circle` keeps the round's for a
  standing bar. The per-column `dex.set` writes build the stock; they
  are no longer grid edits that clear the provenance.
- The kept history's bounding floor is the bar's own bounding bottom
  (`lo.z = -r`, finite), so the exact read always has bounds - #8305's
  law for a standing bar, applied to a lying one. `Body::on_floor`
  does not clobber it for a laid history.
- `History::spans_among` clamps the box span with the exact analytic
  chord through the new `LaidCylinder::ray_span`: it solves the circle
  section along any reader ray through any carried frame. The ray
  parameter equals the world Z exactly for every signed-permutation
  frame, and the quadratic coefficient is exactly 0 or 1, so there is
  no degenerate case.
- The region classifier (`classify_once`) reads a laid region as: the
  cheap exact `misses` box test answers `Empty`; a footprint wholly
  inside the round side and the length slab (`footprint_inside`) answers
  `Full` with the chord envelope span (`LaidCylinder::span_envelope`):
  the widest chord over the footprint's across-range, the exact union of
  its vertical chords, so the scan does not split there. A frame that
  tilts the section out of the Z row, or a footprint that reaches the
  circle or a slab end, straddles (`Mixed`), and the boundary scan
  bisects to leaves that each read the exact chord through the clamp.
- `translate_origin` shifts the history's laid origin (and `shift_tiles`
  shifts the laid z), keeping the provenance aligned in world
  coordinates.

**Why.**

Issue #8363: the round sides of a lying bar were read to one grid cell
only (0.625 mm at the suite's cell), and a vise in the second setup
could not be judged - the document raised the Hold "the side faces of
that stock are read to 0.625 mm only". A standing bar had its exactness
(#8305, #8304); the lying bar was the last stock shape whose exact read
was destroyed at construction: each per-column `dex.set` cleared
`history` ("Direct grid edits clear it"), so `has_continuous_history()`
was false and `held_stock::held` refused at one grid cell. The issue's
expected behaviour: the lying bar keeps its exact round shape for later
setups, the milled flat is exact too, and the Input setup posts with no
question to the user.

**What was considered and dropped.**

- Restoring `dex.laid` in `read` and `carry` (the Dexel-level
  provenance): dropped - after a turn the grid columns stand in world
  coordinates while `LaidCylinder` is in stock coordinates; the frame
  mismatch would make the section lie. The baseline already had
  `laid = None` after a turn. The history's `laid` field with its frame
  carries any turn instead.
- Forcing `Mixed` in every non-missing region (the first attempt):
  dropped on evidence - the box scan splits every `Mixed` region
  unconditionally, so a tall fixture box over a laid bar never stopped
  dividing: 2.87M regions spent the shared 100M history-read budget
  (#7147's `SCAN_WORK_BUDGET`) and the post was held with "could not
  judge". The uniform `Full` answer for interior footprints is the
  safe over-approximation: every chord lies inside the claimed span, so
  it never silently clears an unsafe result, and the surface band keeps
  the exact leaf readings.
- Claiming the body's AABB z-bounds as the uniform span (the first
  `Full` answer): dropped on evidence - it over-claims where the AABB
  is wider than the material. At the corner regions of a milled lying
  bar the AABB reaches (−16.5, 43.5) while the real chord is about
  (10.7, 16.3); the air band under an off-axis chord then reads as
  claimed material, and a vise seated at the milled flat (its base
  below the chord) was judged to stand "inside the stock 5.00 mm
  deep" - a false penetration that blocked the post. The chord
  envelope (`span_envelope`) is the exact union of the footprint's
  chords: tighter than the AABB everywhere, still never silently
  clearing an unsafe result.
- Any app-side change (`stock_grid`, `held`, `seat_check`): none needed
  - `seat_check.rs`'s cell-reading branch runs only while
  `!scene.held.exact()`, so it is skipped by itself once a lying bar is
  exact. The app flow (stock grid, simulate, carry, held) is unchanged.
- A special case for lattice turns (the issue's FlipX): dropped -
  `ray_span` is general over every signed-permutation frame, so side
  turns and the budget fallback work the same way.

**What it would cost to change later.**

The `History.laid` field and the `ray_span` solver are the load-bearing
parts; removing either returns lying bars to cell readings (the old
law). `footprint_inside` is the classifier's convergence key: removing
it returns the boundary scans to endless division on laid bars, and the
post gate spends its work budget again. `span_envelope` is the
classifier's correctness key at off-axis footprints: removing it (or
reverting to the AABB z-bounds) re-opens the false fixture penetration
at the corners of a milled lying bar. A future exact-span
classification for surface-band regions could relax the bisection, but
the leaves' exact chord readings stay.

**What the test round adopted (review fix on this PR, 2026-12-24).**

The ordered test run on head `3ea67cedd0` was red: three tests in
`crates/app/tests/carried_vise_seat/seen.rs` and one clippy error in
`crates/sim/src/stock_sim/laid_cylinder.rs`. The app's refusals were
correct; the tests asked for more than the app gives. Chosen, per the
run report's recommendation and the Prime Directive:

- The tests now expect the word (`hang`) only where the app gives it: a
  gap under the part and jaws touching the part where they stand
  (`seat_check_vise.rs`'s `hang` condition, and `ConfirmHang`'s refusal
  in `seat_fixture.rs`). Where there is no gap under the part, the stock
  reaches under the floor, or the jaws stand off the stock, the tests
  expect the refusal by name: `hang` is `None`, `ConfirmHang::new` is
  `Err`, and the post stays held.
- Dropped: loosening the app so the word covers those cases. A word for
  a part in the vise floor, or with jaws off stock, would let a wrong
  seat post - the worst failure the Prime Directive names.
- The clippy fix keeps exact f64 behaviour: `if !(disc >= 0.0)` became
  `if disc.is_nan() || disc < 0.0`, so the NaN miss branch (a miss, or
  non-finite coordinates -> `None`) stays.

**User-visible volume change (#8559).**

A laid bar now keeps its `History`, so the blank clip of #8289 applies
to `Body::volume`. A rim or end cell counts only where it overlaps the
bounding rectangle of the bar. The stock volume and removed-volume
figures of a lying bar are slightly smaller and closer to the exact
cylinder volume than before #8363.
