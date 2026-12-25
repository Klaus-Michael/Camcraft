## #7515 - Bound `Rest::island_cache` with a FIFO edge budget

**Decided:** `Rest::island_cache` is now `IslandCache` in `crates/sim/src/verify/island_cache.rs`. It keeps the live edges of the sections that only this cache holds below `DEFAULT_MAX_EDGES = 400_000_000` (about 10 GB). When a new section does not fit, the oldest section goes out, and a law that asks for that plane slices it again. The findings do not change. Two kinds of entry are not in the budget and are never evicted:

- a failed slice (`None`): it must fail closed on each later read;
- a section that a prismatic slab shares: `slab_cache` holds it anyway, so to evict it frees nothing.

**Why:** The cache kept each cut plane until the end of the verify, with no limit. The smaller index of #7539 and #7678 made each plane cheaper, but the sum had no bound. The budget is large on purpose. Law (d) reads the planes again, so a budget below the edges of a job makes the verify slice the model again and again. The first budget of this change, 2 million edges, made a 50 mm relief 12 times slower to save 215 MB. Thus the bound is only for the job that would else use all the memory of the host.

The relief of #7515 (`parallel`, ball 3.175, stepover 0.502, tolerance 0.02, waterlines on, then `certify_links`), test profile, on shared hosts. The times are approximate. The slice counts are exact.

| Relief | Build | Slices | Live edges | Verify | Peak memory |
|---|---|---|---|---|---|
| 40 mm | `main` (review of the PR) | 5,230 | - | 11.0 s | 134 MB |
| 40 mm | budget 400 million | 5,230 | 3.9 million | 9.7 s | 112 MB |
| 40 mm | budget 2 million | 25,141 | 2.0 million | 60.3 s | 71 MB |
| 50 mm | `main` (review of the PR) | 9,409 | - | 34.0 s | 317 MB |
| 50 mm | budget 2 million (review of the PR) | 174,223 | - | 418.1 s | 102 MB |
| 60 mm | `main` (review of the PR) | 14,525 | - | 73.6 s | 664 MB |
| 60 mm | budget 400 million | 14,525 | 21.2 million | 144.2 s | 594 MB |
| 90 mm | budget 400 million | 34,876 | 102.9 million | 718.4 s | 3,029 MB |
| 120 mm | budget 400 million | 63,056 | 317.4 million | 3,179.0 s | 9,166 MB |

The 60, 90 and 120 mm runs of this branch shared the host with other builds, so their times do not compare with `main`. At 90 and 120 mm the number of slices is the number of planes in the cache: nothing was evicted, and no plane was sliced twice. `main` was not run at 90 and 120 mm for this table. The budget is above the 120 mm relief, so the bound starts to work on a job that is a little larger than that.

**Dropped:**

- A budget of 2 million edges: see the table.
- To evict a failed slice: it uses almost no memory and must stay fail-closed.
- To remove the cache: law (d) reads the planes again.
- To count a shared section one time for each plane: 100 planes of one slab then push out planes that have their own section, and no memory is free.

**Cost / Change later:** One constant, `DEFAULT_MAX_EDGES`. Above the budget the verify still ends with the same findings, but it is much slower. The bound does not cover `slab_cache`, and one section that is larger than the budget is still kept. A host with less memory than the budget can still run out of memory.
