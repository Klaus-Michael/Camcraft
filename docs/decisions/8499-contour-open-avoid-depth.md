## #8499 - Pre-step open-chain 2D Contour pieces trimmed by "Do not touch" items

**What was decided:** `walk_open_chain_avoid` in `crates/motion/src/machining2d/contour_avoid_open.rs` now tracks prior cuts with `contour_avoid_stock::Opened` and computes intermediate Z planes via `contour_avoid_stock::stock_planes` across each piece's lead-in, cut walk, and lead-out before descending to `z`. `crates/app/src/operation/stamp_salts.rs` adds a dedicated `#8499` salt on `OpParams::Contour` with `!do_not_touch.is_empty()` so open-chain caches generated after `#8397` still invalidate once.

**Why:** When a "Do not touch" item starts below the top cut level or widens downward, upper levels cut along the unclipped open chain while lower levels clip the chain and move the dive, lead-in, and lead-out over uncut stock. Emitting only at `z` cut 8.0 mm to 12.5 mm deep in one pass (2x–3x a 4 mm stepdown). Reusing `contour_avoid_stock::stock_planes` (stacked on #8420) keeps the swept-disc proof uniform between closed and open 2D Contours.

**Considered and dropped:** Duplicating a separate opened-stock grid in `contour_avoid_open.rs`, or checking only the walk endpoints without the flattened `lead` and `lead_off` segments (which misses perpendicular leads entering uncut stock beside the chain).

**Cost to change later:** Self-contained inside `walk_open_chain_avoid` and one salt check in `stamp_salts.rs`.
