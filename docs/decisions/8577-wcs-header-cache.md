## #8577 - Cache Work zero header `origin_words` in `stock_corner_cache`

**What was decided:** Added an `origin_words` map to `stock_corner_cache::Slot` (cleared with `by_setup`/`off_lines` on stamp change) and routed `wcs_footer::origin_text` through `stock_corner_cache::origin_words`.

**Why:** `origin_text` runs on every frame of the Work zero page; previously `origin_words_with` called `stock_corner::has_material` -> `held_stock::rough` uncached on every still frame (~9 ms with 40 operations).

**Considered and dropped:**
- Changing `setup_origin::origin_words_with`'s signature to accept a cached `has_material` boolean: avoided touching `setup_origin.rs` so this PR stays conflict-free with #8578.

**Cost to change:** Low; `origin_words` is a single helper inside `stock_corner_cache.rs`.
