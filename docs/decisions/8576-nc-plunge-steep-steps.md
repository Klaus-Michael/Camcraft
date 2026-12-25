## #8576 - Track cumulative descent and lateral travel across tiny steep feed steps

**Decided:** `PlungeChain` (`crates/sim/src/verify/nc_plunge.rs`) adds up the descent and the travel of consecutive feeds down that are each steeper than `RAMP_LIMIT_DEG`. A full straight plunge (`down > tol` and straight) ends the run. When the sum is more than `tol`, is not straight and is steeper than the limit, a tool with no edge at its centre gets one `Warning::PlungeNotJudged` for the run.

- **The stock before the run.** `read_steep_surface` reads the stock top before the run cuts it. Without that, a step of 0.009 mm never stands more than `tol` over the stock that the step before it left. The moves before the run are cut first (`steep_start`), so a slot that the same section cut is not read as stock.
- **Each tiny step is read, straight within `tol` or not.** At the default tolerance of 0.01 mm, a step with 0.012 mm of travel is not straight, and at 0.02 mm it is. The caller (`nc_spindle.rs`) reads the stock for the two cases.
- **A step with no lateral travel stays with the plunge law** (`tiny_steep`). That law has a clear verdict (not centre-cutting, or deeper than the flute), and "not judged" must not replace it.

**Why:** `steep(m, tol)` reads each move alone and needs `down > tol`. A 37 degree feed in 1000 steps of X +0.012, Z -0.009 had no finding.

**Dropped:** to start the sum again at each step with no lateral travel. Then a stair of sloped and straight steps can hide the feed.

**Not covered:** a stair of level and straight feeds under `tol` (a level feed ends the run), and `camcraft-sim check` (`crates/simview/src/check/entry_feed.rs`), which still reads each move alone.

**Cost / Change later:** five fields on `PlungeChain`, and one stock read for each tiny steep step until the first contact.
