## #8197 - The posed sweep also reads how deep the cutter stands in the part

**Decided (recommended option taken unattended).**

1. The posed sweep of a flat or bull-nose cutter on a leaning move
   (`verify::posed_gouge::leaning_hits`) keeps its core reading (#8168):
   how deep a point of the part stands in the cutter. Beside it stands a
   second reading, `verify::posed_dip::dips`: how deep a point of the
   cutter stands in the part. A move is a gouge when one of the two is
   past `tight`.
2. The second reading takes, for each facet near the interval, the point
   of the swept cutter that is deepest under the plane of the facet (the
   support point against its outward normal). The point is a gouge only
   when it stands inside the part (ray parity) and no facet is nearer to
   it than `tight`.
3. No new interval, cap, refusal or tolerance. A stack whose profile is
   not a flat band or a bull-nose corner has no support point here and
   keeps the readings of before.

**Why.** At a 90 degree rim that leans by `t` and dips `d` under a flat
face, the deepest part point is `d sin 45 / cos(45 - t)` inside the
cutter. A dip of up to 1.414 x the tolerance (45 degrees) read clean.
The lowest point of the rim is exactly `d` deep in the part.

**Why it convicts no shallower cut.** The distance from the point to the
surface of the part is measured, not inferred from the plane of one
facet. A swarf flank passes far under the planes of the top and bottom
faces of its wall, and those support points are in air: they read
nothing (pinned: `a_swarf_flank_inside_the_tolerance_is_not_read_as_a_rim_dip`).

**A turning pass.** A point of the cutter at a true pose stands within
`swing * reach` of its place at the middle pose, so its depth in the part
moves by no more. The same `tight` is thus correct for the second
reading. A flat end on a turning pass can now read a gouge from
`tight` upward, and `tight` is at least about half of the tolerance. This
is the same bound that a bull-nose corner has since #8168. It can
over-report on a turning pass. It does not hide a cut.

**Known limits.** In each of these cases the core reading still stands,
so nothing reads less than before.

- A wall of the part thinner than two times the tolerance has no point
  deeper than the tolerance, so the second reading is silent there.
- The facets must be wound outward, as `SolidIndex::column` also needs.
- Where the deepest point of the cutter is equally near to two faces of
  the part that meet in a convex edge, no support point is that deepest
  point, and the second reading can be a little short of the true depth.

**Dropped.**

- A different erosion at a sharp rim. The issue names `a * sqrt(2)`, but
  a larger erosion gives a smaller core and hides more. The safe factor is
  `a / sqrt(2)`. It is exact at 45 degrees only, and it reads a false
  gouge on a flank from 0.71 x the tolerance.
- Move each facet inward by the allowance and test the whole cutter: the
  moved top face of a wall is inside a flank that cuts the wall by less
  than the allowance. That is a false gouge on each swarf pass.
- A depth under the plane of the facet without the distance and the
  parity: the same false gouge.

**Cost to change later.** Low. The reading is one module and one call. A
new cutter profile in this law needs its support point in
`posed_dip::support`.
