## #8416 - Certify 3D Finish Ramp diagonal links against exact surface clearance

**Decided:** `finishing3d::march::diagonal_ok` requires each support probe along the link to stay at or above the support to `TOUCH_EPS` (instead of `p.tolerance`) and finishes with `gaplink::straight_ok(from, to, r, sups)` for exact segment-triangle clearance.

**Why:** Previously `diagonal_ok` accepted any straight link staying within `p.tolerance` (0.05 mm default) below the surface. On a ridge straddled between two raster rows, the link cut 0.02–0.03 mm into the part, passing `generate` and then failing the program gouge check. Calling `gaplink::straight_ok` matches the existing `GapLink::Straight` and hop-clearance laws, and catches ridges narrower than the probe step; links that cannot clear fall back to the hop.

**Dropped:**
- Halving `p.tolerance` in `diagonal_ok`: still allows cutting below the model on sharp crests or narrow ridges between samples.
- Replacing the probe loop entirely with `straight_ok`: `diagonal_ok` also rejects links spanning open air or flanks outside supported ground (`support_at` returning `None`), which `straight_ok` does not check.

**Cost / Change later:** One function (`diagonal_ok`) in `crates/motion/src/finishing3d/march.rs`. No file format or parameter changes.
