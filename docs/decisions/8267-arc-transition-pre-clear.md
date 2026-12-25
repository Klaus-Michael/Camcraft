## #8267 - Pre-step an unopened 2D Contour Arc transition lane instead of refusing or dropping the arc

- **What was decided**: When a lower level of a 2D Contour enters by `Entry3D::Arc` (`wall_arc_to` on the wall side, `bore_arc_entry` on the bore side in `contour_entry_arc.rs`) and the prior level did not open an arc lane covering the new arc's start and radius (because it used a non-`Arc` entry, a different `e2`, or a narrower/smaller-radius arc), pre-step the arc lane from the standing stock top (`entry_top` or the last cleared arc depth) down to `z_top` / `prev_z` in increments of at most `stepdown` at the new arc's direction and radius before descending to `z`.
- **Why**: The user explicitly asked for an `Arc` transition. Requiring the opened lane to cover the new arc's start and radius ensures a deeper level with a wider arc never cuts into uncut top-Z stock beyond one stepdown, while preserving existing `entry: Arc` paths and non-centre-cutting plunge refusals.
- **Considered and dropped**:
  1. Refusing `entry != Arc` combined with `transition == Arc` — rejects valid setups that only needed the arc lane opened once.
  2. Falling back to an axial `Plunge` (`graze`) on the transition — silently ignores the user's `Arc` transition on every level.
  3. Tracking only `(e2, z)` for `last_arc` — misses deeper levels whose arc radius and lead distance grow past the upper level's opened lane.
- **Cost to change later**: Localized to `contour_entry_arc.rs` (`wall_arc_to`, `bore_arc_entry`, `OpenedArc`), the per-ring `last_arc` tracker in `contour.rs` / `contour_avoid_emit.rs` (with `PreparedBand`/`prepare_band` split to `contour_band.rs` under the 400-line law), and the scoped staleness salt in `crates/app/src/operation/stamp_8267.rs`.
