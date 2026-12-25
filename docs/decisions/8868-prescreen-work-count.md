## #8868 - Count the pre-screen work instead of the wall clock

**What was decided.** The test `production_2d_auto_engages_thin_wall_and_stiffness_and_prescreens_fast` no longer measures wall-clock time. It counts the points that the polygon calls of the pre-screen read, and holds the count to a fixed limit (`MAX_POINTS_READ`, 12468, the measured count of the 1500-segment slice). The plan must also decline at the vertex-budget gate, by its note.

The pre-screen (`center.offset`, `intersect`, two `difference` calls and the vertex-budget gate) moves without a change of its logic from `thin/plan.rs` to `thin/prescreen.rs`. It gets its regions as `Counted` values. The region inside is private, so a polygon call on such a value counts what it reads. Only `into_region` gives the plain region; `prescreen` uses it for its result, after the gate. The counter exists in test builds only. The note of the declined plan keeps the text that it has on `main`.

**Why.** The 500 ms wall-clock limit failed on a busy runner (620 ms) with no code change in `crates/motion` (#8868, post-merge run 51717079838 on `79118c27e4`). The two earlier forms of this check proved less than they said:

- The first form showed which gate declined, but not how much work ran before it.
- The second form added the sizes of four regions. A review ran the four calls 2 times and 10 times: the sum stayed 9232 and the test stayed green.

The count is now made where a call reads its operands. Thus a repeated call and a new call both add to it.

**What the count does not see.**
- A polygon call in `plan_thin_aware` before it calls `prescreen`: that function has the plain regions.
- A polygon call on a region that `into_region` gave.
- Work that is not a polygon call, for example a loop over the vertices.
- A polygon engine that needs more time for the same points.

**Considered and dropped.**
- Best of 3 measurements: dropped by the ORDER (coor 169459, 2026-12-25). It loosens the check a little.
- Raising the 500 ms limit: forbidden by the ORDER, and it keeps the load dependence.
- A tally in `crates/geometry`, where each region goes to the polygon engine: it also sees the first case above. Dropped, because it puts a test counter into the release build of a shared crate, and a change in `geometry` makes the quick gate run the full batch.
- A plain counter variable in `plan_thin_aware`: a call that does not use it is not counted, and nothing shows that.
- A second number in the note of the declined plan: the user has no use for it.

**Cost to change later.** The limit is one constant in the test. A change of the slice or of the pre-screen moves the measured count, and the constant moves with it.
