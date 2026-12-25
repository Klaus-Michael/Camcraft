## #8134 - A V-Carve with flat clearing refuses a floor stepover that leaves a rib of the full depth

**Decided:** The limit is half the width that the cone cuts at the final depth, less the 0.01 mm margin of the first ring (`vcarve_reach`). A 90 degree V-bit at 2 mm depth takes at most 1.990 mm. With flat clearing off, and for a floor that is too narrow for a rib, each value passes. A note names ridges higher than a quarter of the depth, and a floor that got no ring. Each saved V-Carve with flat clearing reads Stale one time, because the limit needs the resolved depth and the outline.

**Why:** The middle of the floor can stand a full stepover from the last ring. So half the cone width is the largest value that leaves no rib in each outline. Two parallel rings alone would permit the full width, and a square corner about 0.85 of it.

**Final depth, not each level:** the next level cuts the rib that an earlier level leaves.

**Dropped:** The full width of the cone: ribs stand in the middle and in the corners. A limit on the ridge height: a sharp tip leaves a ridge at each stepover, and its height is the choice of the user. A note at each stepover: the default 0.25 mm would then say something on each usual carving.

**Change later:** `vcarve_reach::clears` is the one place for the limit. #8127 has the same refusal text for the Face; its `within_reach` can replace the text here after both merge.
