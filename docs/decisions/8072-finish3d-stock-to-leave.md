## #8072 - 3D Finish stock to leave: plan the grown ball, judge the grown part

**Decided.** 3D Finish takes `stock_to_leave` (mm, 0 by default). With a
ball-nose the pass keeps that much on the model along the surface normal.
This PR has the field, the path, the verdict and MCP. The row on the 3D
Finish page is a later PR.

**Why.** A semi-finish leaves an even skin for the finish behind it, and a
finish can leave stock to sand or polish away. Until now 3D Finish could
only cut to the model.

- **One planning frame.** A ball of radius `r + s` concentric with the real
  ball is the set of points within `s` of it. So
  `motion::finishing3d::Leave` plans the whole run for the grown ball, with
  each height `s` lower, and lifts the finished path by `s`. Every pattern,
  the area clip, the links and hops, the ramps, the boundary pass and the
  picked start and exit read that one frame. A concave corner tighter than
  `r + s` keeps more than `s`, never less.
- **The real ball's cusp.** The planning tolerance is `tol * r / (r + s)`,
  so the spacing laws, which read `r * tol`, give the real ball's spacing.
  The scallop ceiling is asked of the real ball before it grows. This is
  the reading of #7409 for the rotary kinds.
- **The verdict.** Law (f) judges the part grown by the allowance, with
  #7409's scan (`stock_sim::scan_leave`) and its field
  (`VerifyContext::ball_leave`). `verify::finish_ball_leave` says when. The
  rest and the scallop stay the real ball's. A pattern copy is judged the
  same way at its own place.
- **What no upright ball can reach is named, not held (#7588).** The rule of
  the bare finish holds with an allowance. Its proof covers each point of
  the column between a hidden top and its roof, so the stock over the
  allowance there is out of reach too. It reads the real ball, not the grown
  one.
- **A cut into the allowance holds the post.** Past the tolerance it is an
  envelope gouge, as on the rotary kinds. See the open question below.
- **Ball-nose only.** A flat end mill or bull-nose grown by `s` is another
  bull-nose, and their Waterline planner is not shown to cut that. Every
  other cutter refuses a value that is not 0 by name: where the operation is
  made, edited or re-tooled, in the tool problem that the post reads, and at
  generation.
- **0 is bit for bit.** `Leave` is the identity at 0, the project file does
  not write the key, and the stamp gets no bytes. A negative or non-finite
  value is refused by name.
- **Conservative at the links.** The links read the real prior stock against
  the planned path, which is `s` lower than the posted one. So a link may
  hop where it could have fed. It never does the reverse, and verify judges
  the posted path.

**Open for the maintainers.** Is a cut into the allowance a hold or an
advisory? This PR takes the stricter reading. A test cuts 0.2 mm into a
0.3 mm allowance and still clears the model by 0.1 mm: that is held. An
advisory would let it post, and the next operation would plan on stock that
is not there.

**Dropped.**
- Raising the tip by `s`: on ground of slope `a` that leaves `s cos a`, and
  nothing on a wall. A test pins that this fails.
- Moving the mesh along its vertex normals: not exact at creases.
- A verify field of its own: `ball_leave` already has the meaning.
- Letting the program check accept what a finish cuts inside its own
  tolerance. That loosens a safety verdict and is not proposed here.

**Cost to change later.** Low. `finishing3d/leave.rs` holds the planning law
and `finish_ball_leave` the verdict's. An advisory would be one branch in
law (f).
