## #8298 - Fix false narrow-channel classification on picks near pocket walls

**Decided:** Add `budget::channel_half_width(&d0)` (`area / perimeter`) in `crates/motion/src/machining2d/adaptive/budget.rs` and use `let chan_clear = clear.max(budget::channel_half_width(&d0));` for the `channel_len` / `too_long` refusal check in `grow.rs` (keeping seed-point `clear` unchanged for `eps0`, `rho_hi`, and `top`).

**Why:** Previously `grow.rs` passed `clear = boundary_dist(&d0, seed)` directly to `budget::channel_len(d0.area(), clear)`. A pick near the wall of the #3327 T pocket (e.g. `(25, 28)` with `clear = 4.0 mm` or `(40, 35)` with `clear = 6.0 mm`) caused the entire ~3476 mm² pocket to be misread as a 16–20 mm wide, 297–446 mm long channel ("the band round a part?"), refusing 305 of 374 picks. On a true uniform narrow band round a part, `area / perimeter` equals the true half-width, so real bands stay refused.

**Remaining (from #8298):**
- Even using the true average half-width (`~9.7 mm` on the inset #3327 T pocket, dropping `least_work` more than 5x from `> 13,000` at a 4 mm wall pick to `2,408` tool radii at `DEFAULT_OPTIMAL_LOAD`), the T pocket still exceeds `LEAST_WORK_MAX` (`2,000`).
- Raising or redesigning `pocket_hsm::HOP_BUDGET` (8) for the #3327 T pocket itself — as noted in the #8298 review comment, even with `HOP_BUDGET = 1000`, the T pocket without a pick hits the 120,000-move budget and `(0, 28)` reaches 72.1% peak load for 20% optimal load. That stays open for a planner/microlift design change (`Refs #8298`).

**Cost / Change later:** ~20 lines in `adaptive/budget.rs` and 3 lines in `adaptive/grow.rs`.
