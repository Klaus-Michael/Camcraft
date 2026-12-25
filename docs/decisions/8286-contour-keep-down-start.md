## #8286 - Retract and re-enter in Keep down when a "Do not touch" block moves the next level's start point

**Decided:** In `contour_avoid_emit::emit_band_avoid`, a stay-down descent now requires `contour_link::at_level_seam` (`b.at()` stands on `poly[0]` at `zp` within `1e-6` mm and `!sink.first_entry`) in addition to keep-out clearance. When the next level's start point moved or `plan_window_avoid` returned `None`, `emit_band_avoid` logs the reason, skips `push_stay`, and lifts and re-enters via the standard level-entry path (`wall_arc` / `engage_level`).

**Why:** With "Do not touch", `ko_entry` changes with Z, so `contour_start::seat` (`lead_fit::reseat`) or `rotate_clear_start` can place the lower level on another wall. `push_stay` assumes the tool already stands at `poly[0]`, so calling it after a seam move plunged or fed diagonally through the part.

**Considered and dropped:**
- Keeping the blocked upper-level start point across lower levels: impossible when a "Do not touch" item blocks the lower level's lead-in or seam.
- Routing a planar keep-down link around the part at depth `zp`: adds a second path-routing surface outside the contour ring, whereas lifting above the stock reuses the proved retract-and-re-enter path without risking a part or fixture collision.

**Cost to change later:** One condition (`at_level_seam`) in `contour_avoid_emit.rs` and the helper in `contour_link.rs`; localized to `crates/motion/src/machining2d/`.
