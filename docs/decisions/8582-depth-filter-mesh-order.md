## #8582 - Preserve mesh facet order in contour depth span filter

**What was decided:** In `crates/motion/src/machining2d/contour_depth_spans.rs::SpanList::collect`, gather matching original facet indices into `picked`, call `picked.sort_unstable()`, and emit `facets[idx]` in ascending mesh order (per PR #8530 review comment `r5043641060`).

**Why:** The tolerant weld in `slice_weld.rs` depends on input facet order. Emitting facets in `min_z`-sorted order caused the filtered and unfiltered slices to disagree on near-degenerate tolerant meshes.

**Considered and dropped:**
- Keeping `min_z` order and making `slice_weld` order-independent: far wider change than restoring mesh order in the filter.

**Cost to change:** Low; `SpanList::collect` is local to `contour_depth_spans.rs`.
