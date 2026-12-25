## #6374 - The solid law reads a replaced thread against its real bore (slice S6d)

**Decided.**

1. **The thread check gets the radius of the bore beside the thread.** A Thread
   operation on a replaced M8x1.25 declares the basic minor radius, 3.323 mm.
   The bore of the callout is 3.4 mm. The solid law looked for the rim of the
   bore at the declared radius and did not find it, so it refused the thread at
   the mouth. The callout states the bore (`ThreadBore::wall`), and the law
   proves the wall and the mouth on that circle.
2. **No band is wider.** Each vertex of a stated bore must be within 0.01 mm of
   it (0.1 mm or 2 % for a hole with no callout, as before). The cut is held to
   the declared major circle, 4.0 mm. Before, the wall of such a bore allowed the
   cut to 4.077 mm.
3. **The bore comes from the callout, when the job is collected.** It is not
   measured and not stored in the operation. The load of a project proves that
   each callout fits the facets. The toolpath does not read the bore. Pin:
   `the_path_is_the_same_with_and_without_the_stated_bore`.
4. **A typed radius stays honest.** A hole gets the bore only when its radius is
   the basic minor radius of its callout, within 0.000001 mm. Each other radius,
   and each hole with no callout, is read as before. Pin:
   `only_the_thread_of_the_callout_gets_the_bore_of_the_callout`.
5. **What states nothing.** A hole on two different callouts, a bore that is
   narrower than the minor circle, and an external thread.

6. **The grant of the wall is for the cutting edge on the helix only.** The
   shank, the holder, a rapid and a straight feed get no grant in the wall below
   the mouth. This rule is on `main` (#7488, for #7461), and this slice takes it
   as `main` has it. The slice adds the case of a stated bore: with the bore of
   9/16-12 UNC, a 2.5 mm shank beside a 4 mm mill would stand 0.242 mm in the
   wall. Pins:
   `the_shank_the_holder_a_rapid_and_a_straight_feed_in_the_wall_are_refused`,
   `a_shank_inside_the_major_circle_of_a_coarse_thread_is_refused`.
7. **The crest law takes the stated bore for the rim.** The bore of a coarse
   thread stands further from the minor circle than the rim reading forgives
   (0.153 mm for 9/16-12 UNC, limit 0.12 mm), so a correct thread was refused. No
   limit is wider: the loop must stand on the stated bore within 0.01 mm. Pin:
   `the_crest_region_takes_the_stated_bore_for_the_rim_of_the_hole`.

**The exit face.** A through thread runs one pitch past the exit face. The proof
for that face is on `main` (#7306, for #7298), and it reads the rim on the
stated bore. A thread with that run posts, and so does one that stops at the
exit face (break-through 0). Pins: `the_thread_mills_of_both_replaced_holes_post`,
`a_thread_mill_that_stops_at_the_exit_face_posts`.

**Dropped.**
- A wider rim limit for each hole. It would also accept a wrong radius that a
  user types.
- A measure of the bore in the facets at the check. It cannot tell the thread of
  a callout from a wrong radius.
- The bore as a field of each hole in the operation. It changes the project file
  and can disagree with the model.

**Cost to change.** One field of the law and one small type of the job.

## #6374 - the stated bore turns with the hole in a WCS yaw

**Decided.** The rims of a thread mill read the stated bores turned by the same
carry that turns the holes of the job. Before, a 90 degree yaw moved the hole to
a new place and left the bore at the old one, so a 9/16-12 rim was not found.

**Why.** The match is by place. The setup frame and the generation frame must not
be mixed in it. The check of the solid law runs in the setup frame, and keeps
the bores as they were.

**Known limit.** The general wall allowance of the solid law (up to about 0.02 mm:
the inset of a vertex, the widening of an arc and the tolerance) also excuses a
shank in the wall of a bore with a stated radius. The thread grant of this change
needs a cutting arc; the older allowance does not. It is a rule of `main` and the
same for each hole, so it is not changed here. A shank that is 0.02 mm in the wall
is judged by the check against uncut stock only.

## #6374 - the stamp word of the wall grant is main's

**Decided.** This slice writes no stamp word of its own for an internal thread.
`main` has the word `thread-wall-grant-edge-on-arc-7461` (#7488) for the same
operations and the same rule. The word of this slice
(`thread-wall-grant-edge-only-6374`) is removed.

**Why.** Two words for one rule make each saved thread operation read stale two
times. The stated bore of a callout changes no verdict of a hole without a
callout, and a replacement changes the facets, so the stamp of each operation on
the model moves with it. Pin:
`a_replaced_thread_is_a_bore_at_the_tap_drill_size_and_one_undo_step`.

**Dropped.** A second word. `hole-work.camproj` is the file of `main`.
