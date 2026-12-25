## #8615 - Add 1e-9 relative tolerance to simview cell-thickness check

**What was decided:** In `crates/simview/src/playback.rs::at_most_a_cell_thick`, changed `thinnest(lo, hi) <= self.cell()` to `thinnest(lo, hi) <= self.cell() * (1.0 + 1e-9)`.

**Why:** IEEE-754 subtraction `hi - lo` can round just above `cell` when the stock is exactly one cell thick (e.g. Z 0.45..1.35 with cell 0.9, or Z 0.9..2.7 with cell 1.8), leaving an empty picture with no warning message.

**Considered and dropped:**
- Larger tolerance (e.g. `1e-6`): unnecessary for single-ULP float rounding and would warn on genuinely thicker sheets.

**Cost to change:** Low; one expression in `playback.rs`.
