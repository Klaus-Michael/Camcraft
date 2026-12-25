## #8417 - Certified helical/zig-zag ring ramp entry on vertical outer walls

**What was decided:** When `entry_ramp` is active on a waterline ring whose contact normal is vertical or near-vertical (`-0.05 <= n.z <= 0.25`) and aligns with a wall facet (`|n · m| >= 0.25` across tied closest facets), `finishing3d::rings_ramp` builds a continuous helical (for closed rings) or zig-zag (for open runs) ramp along the ring polyline from `approach_z` down to `z_tip` at `min(ramp_angle, 45°)`. Every 3D ramp segment is certified against every model facet using exact swept-ball distance (`dist_seg_tri >= r - tol`). Downward-facing contacts (`n.z < -0.05`), open-sheet knife edges (`|n · m| < 0.25`), zero ramp angles, lap-cap overflows, and any segment that violates swept-ball clearance still refuse by name through `center_cut::guard_shaped`.

**Why:** On any solid with vertical sides, rings below `top_z - r` have horizontal contact normals (`n.z == 0`), so no outward normal lift (`c + r * n`) exists. Ramping continuously along the ring from `approach_z` eliminates any vertical axial plunge below `approach_z`, stays outside `plunge_law`'s 30° axial plunge cone, proves exact model clearance on every segment, and preserves all `#5618` stock-plunge and open-edge refusal contracts.

**Considered and dropped:**
- Lifting a diagonal outward and upward off the vertical wall (`cs = c + r * (cos α · u_xy, sin α)`): still emits a vertical `MoveKind::Plunge` at `cs.xy` down to `cs.z - r`, which plunges into oversized stock when the stock extends past the part wall.
- Skipping vertical-wall rings silently: leaves vertical walls unfinished on plain rectangular blocks.

**Cost to change later:** Low. The ramp planner is isolated in `crates/motion/src/finishing3d/rings_ramp.rs` and can be extended with stock-aware air-entry short-circuits later without altering `rings.rs` or `center_cut.rs`.

**Follow-up (non-blocking):** `rings_ramp` currently starts each helical/zig-zag ramp at `approach_z` and emits one `Feed` move per tessellated ring vertex. A future optimization can start the ramp lower where incoming stock is proved clear and fit the ramp polyline to fewer certified moves.
