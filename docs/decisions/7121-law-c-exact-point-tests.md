## #7121 - the shank and holder law: faster point tests, the same findings (partial)

**Decided.**
- Law (c) (`verify/sample_batch.rs`) asks its part test ("outside the
  pocket, or in the island at the deepest cut") through the exact edge
  index (`IndexedSlice`), for the pocket region and for the deepest island.
  `IndexedSlice::contains` is `Region::contains` bit for bit (#3615, #7515).
  The part test runs once for each walked column, and it read every edge
  of the pocket each time.
- `Region` normalization (`geo2d.rs`) asks "is every point of loop A in
  loop B" by one Y sweep (`Loop::holds_all`) instead of testing every edge
  of B for every point of A. A point reads only the edges whose half-open Y
  span holds its Y. Those are the only edges that can flip its parity, and
  the sweep uses the same `x_at` expression. A slicer section of a letter
  nests a long hole loop in a long outer loop, so the old test cost the
  product of the two lengths on each plane.
- The section that law (c) cuts again for a plane of a shared slab
  (`Rest::reach_slice`) is read once for its samples and is not cached.
  It no longer builds an edge index (`IndexedSlice::unindexed`). A point
  query on it reads the region itself: the same answer.
- The findings do not change: no new limit, no budget, no new refusal. The
  pull request says `Part of #7121`.

**Why.** These three point tests took most of the time of law (c) on a
fine engraved letter, and each change gives the same answer by
construction.
- Synthetic letter O (`reach_letter_tests.rs`, `time_an_engraved_letter`):
  20 levels of 0.127 mm, a ramp lap and a flat lap for each level (each
  ramp move at its own Z, as a helix entry gives), 0.79375 mm end mill,
  2.38 mm of flute, release build, base and head run side by side on one
  host:
  - 3,960 facets, 24,000 moves, 12,001 planes: 29.0 s to 12.9 s.
  - 9,840 facets, 24,000 moves, 12,001 planes: 122.7 s to 32.0 s.
  - The same findings (1,956) and the same counters on both builds.
- Random probe (`reach_letter_probe.rs`, 650 cases: engraved letters,
  bosses, stepped bosses and holes; tools with a shank and a holder, some
  necked; flat, ramp and helix ladders, some leaning moves, Area and
  Boundary): the printed findings of the base and the head are the same
  bytes in all 650 cases (226 cases with findings, 12,526 findings: 7,377
  part, 4,341 stock).

**What remains (not done here).** The law still reads the wall samples of
each cut height. The count of sample reads (`sample_tests`, `columns`,
`bucket_reads`) is the same on the base and the head: the cost still grows
with the number of heights. The time for each plane is now about 2.7 ms on
the 9,840-facet letter, most of it the exact section of the plane
(Clipper). A program with 93,118 heights would take minutes, not seconds.

**Dropped.**
- One sample set for all the planes of a prismatic slab. The samples of a
  plane are the vertices and edge midpoints of its own section, each moved
  0.05 mm toward the mean of its loop's vertices. On a wall split by
  diagonals the section has a vertex that slides along the wall with Z,
  and the mean moves with it, so no sample of one plane is the sample of
  another. A disc whose rim falls between two planes' samples reads one
  and not the other. So one set can lose a finding of `main`, and no
  proof says that it cannot. Any loss against `main` is not acceptable for
  this law.
- A conservative screen that skips planes: it would need to know, without
  the exact section, where each plane's samples stand. The nudge direction
  depends on the loop's vertex mean, and the vertices that Clipper keeps or
  drops on the integer grid are known only after the section is cut. A
  screen that reads both sides of each wall convicts deep moves on the
  material side, which `main` does not do. Not done.
- A time limit or a move limit that refuses the operation (the reasons of
  `7121-law-c-column-once`: it hides the cost and refuses correct programs).

**Stamp law (#3704).** No generator output changes: law (c) is a verifier
law, its findings are the same bytes, and the normalized `Region` is the
same (the nesting test gives the same answer). `GENERATOR_OUTPUT_VERSION`
stays 8; no salt is needed.

**Cost to change.** Low. Each change is in one function, and each can be
put back alone without a change of findings.
