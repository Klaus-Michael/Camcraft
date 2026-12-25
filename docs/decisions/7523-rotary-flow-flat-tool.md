## #7523 slice 2 - Rotary Flow takes a flat end mill and a bull nose

**Decided (recommended option taken unattended).**

1. This slice opens **Rotary Flow** to a flat end mill and a bull nose
   (`tool_law::ROTARY_FLOW`, the same set as Rotary Parallel). It builds on
   slice 1 (Rotary Parallel, #8010) and on #8018 (Rotary Guided's flow lead
   column) and merges after both. Rotary Contour, Offset and Guided and the
   five-axis kinds keep their ball door here.

2. **The contact model is slice 1's seat, on Flow's own pose.** The kind
   still plans its passes as ball centres: the band's flow lines, pushed
   out until the ball clears and proved by the swept-ball guard, each centre
   under the pose of Flow's law (the normal of a flat face of the part,
   #7380, the blends beside it, the radial elsewhere). Every pose is square
   to the rotary axis. Each point the ball program states is then seated
   for the real cutter by slice 1's seat (`rotary_parallel_shaped::Seat`):
   it stays on the line through its ball centre along that pose and moves
   out until no part of the cutter (flute, corner, a wider shank) is inside
   the mesh. Nothing moves in. Each move between seated points is proved to
   the seat's depth, split, cut as a step, or refused by name, and rapids
   are proved clear, exactly as in slice 1.

   The one change to the shared seat: it takes the pose law and the kind's
   name as fields (`law: Option<PoseLaw>`, `kind`). Rotary Parallel passes
   `None` and its own name, so its seat reads the radial as before. Rotary
   Flow passes `rotary_flow_frame::tool_axis` on the basis the kernel
   planned with (`rotary_flow_flat::planned_basis`, the kernel's own basis
   lines moved into a function, so a ball program is unchanged).

3. **One long chord over a flat (Route A of #7169) is kept.** The seat
   proves a chord in pieces. Where the seated pieces stand in one line
   under one held pose, they are joined back into one chord, and the joined
   chord is proved whole by the seat's own move proof before it replaces
   them (`join_held`). A run whose whole chord is not proved keeps its
   pieces. A turn in place (#8010's rework) is never joined: its pose
   changes.

4. **A turn past the letters' pole is cut there** (`rotary_flow_letters`).
   The seat proves a turning move with the pose on the great circle between
   its ends. The verifier walks the pose on the letters instead (`A = asin(-y)`, `B = atan2(x, z)`, each
   interpolated). That is the same circle while `B` holds. A pose that
   passes the pole (the axis along +-Y, where `B` is free) flips `B` by 180
   degrees, and interpolating that flip swings the axis off the circle. Found
   on the app's bar about X: the verifier read a 3 mm flat end mill turning
   7.5 degrees past horizontal as a gouge until the tip stood 0.10 to
   0.15 mm off the part, while an independent oracle read the same move
   clear by 0.007 mm. A ball does not care (its swing turns a sphere). A
   flat tool does. The split is for the verifier's letter model only: the
   posts track the machine's joints (the fanuc tilthead post runs `A` past
   90 degrees with `B` at 0 through the same turn), so no machine swings.

   So a turn whose arc passes the pole is cut into: the arc up to a pose a
   picometre short of the pole, a move that does not travel and flips `B`
   where `cos A` is 1e-12 (the axis turns two picometres), and the arc on
   from the far side. The pieces are the proved motion itself (tip on the
   same line, pose on the same circle to 1e-12 rad), so nothing is proved
   again. A turn whose letters still leave its circle by more than 1e-7 rad
   (about 1e-5 mm on a 100 mm stack) is refused by name. This is the `B`
   wrap at 180 degrees, met by a part turned about Y. The 1e-7 rad is above
   the letters' own resolution beside the pole (`A` is the `asin` of a unit
   component, good to about 1.5e-8 rad there).

   The tip of each piece stands at the same share of the move as its pose
   stands on the arc (the flip at `u = angle(a, pole) / angle(a, b)`, not
   at the middle). Pinned with the pole off the middle in
   `rotary_flow_letters_tests.rs` (turns of -5 to +10 degrees and the
   like) and on a real program (`flat_tool.rs`, a stadium turned 3 degrees,
   where the pole falls 0.06 into a turn). A flip at the middle instead
   gouged 0.004 to 0.042 mm on fresh stadium programs and kept every
   earlier law green; both new laws go red on it.

   A pose component of `-0.0` is read as `+0.0` before the letters are
   walked: `B = atan2(x, z)` reads -180 degrees for a `-0` `x` under the bar
   and +180 for a `+0`, a wrap no turn makes, and would refuse a sound
   program by name (fails safe, but wrong). Pinned in the same tests.

5. **Verify reads the real tool on Flow.** Rotary Flow verifies under
   `Mode::Rotary`, so slice 1's law (f) change applies: the real cutter is
   swept through every posed move and a rim or corner inside the part is a
   `Gouge`. The rest is not measured (`RestUnjudged`), which holds the post
   by name. No ball stands in for the cutter anywhere in verify.

6. **Refused by name for a flat or bull-nose tool** (pinned in
   `rotary_flow_shaped_tests.rs` and through the app in
   `tests/rotary_flow_flat_tool.rs`): a stock to leave, "Do not touch"
   items, a stepdown (or max passes), a pass lead, a lead or lag angle, a
   lateral shift, and the Spiral and Spiral lap link styles (their ramps
   and helix arcs are planned for a ball). The app reads Flow's settings by
   the names the project file gives them (`tool_law_shaped.rs`, `FLOW`),
   with slice 1's rule: a setting the list does not know, or a key nested
   in a known one that the list does not know, is refused by name.

7. Ball-nose behaviour is unchanged: the ball takes the old code path, and
   the seat runs only for a flat or bull-nose tool.

**Evidence.**

- The suite's own gouge oracle (`tests/rotary_flow/flat_tool_oracle.rs`:
  the cutter's signed depth over the facets, sharing no code with the
  kernel) reads every program within the proved depth, with no rapid
  touching the part and the cuts resting on it. Bars: round, oval,
  flatted (stadium), and a turned bar with a taper and a shoulder wall;
  each with a flat end mill and a bull nose, plus a shank wider than a
  short flute on the shoulder.
- The ball's own program read as the flat tool or the bull nose goes more
  than 0.05 mm into the turned bar: the seat is what keeps the cutter out.
  On the round and flatted bars the ball's tip is where the face rests, so
  the seat moves little there.
- On the flatted bar the flat end mill crosses each flat in one chord under
  the flat's own normal, once per pass.
- Through the app: the turned bar and a flatted bar about X, with a flat
  end mill and a bull nose, are judged by the verifier on the real cutter
  with no gouge, and the post is held by name.

**Known limit: a false `Gouge` on the bull nose.** "Judged with no gouge"
covers the fixtures above at tolerance 0.01 only. On fresh bull-nose
programs the verifier flags a false `Gouge` (2 of 12, oval bars at
tolerance 0.005: one move truly 0.000067 mm in against an allowance of
0.0003, another 0.000165 against 0.000413), the same defect #8120 found on
Rotary Guided. The verifier's allowance for the swing of the pose over a
move does not weigh the slope of the bull's corner. The bull nose is not
refused for it (every Flow pass turns, so refusing would close the door).
It fails safe: the flag blocks the post by name, and the post is already
held by `RestUnjudged`. The verifier fix (weigh the pose-swing allowance by
the corner's slope) is a follow-up shared with #8120, not filed here. It
blocks lifting the rotary rest-law hold for the bull nose.

**Dropped.**

- Measuring the rest of the program so that it can post: slice 1's
  follow-up (the rotary rest law for the flat cutter), unchanged here.
- The spiral link styles, stepdown, lead and lag, lateral shift and stock
  to leave for a flat tool: each needs its own proof for the shaped
  cutter.
- Splitting the `B` wrap (a part turned about Y): no move short enough
  makes the letters follow the circle there; it is refused.
- Joining the seat's pieces of a plunge: they stay in pieces (correct, only
  longer).

**Cost to change later.** Opening Contour, Offset or Guided: pass the kind's
pose law and name to the seat, prove or refuse its options, and run its
turns through `walk_letters`. Teaching the verifier to walk a turn on
the machine's joints, as the posts do, would make the pole split
unnecessary.
