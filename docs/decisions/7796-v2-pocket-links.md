## #7796 - V2 2D Pocket: a rotated WCS, level transitions and the links between levels and passes

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket plans a rotated WCS, the
clearance, retract-plane and keep-down links between levels and between
passes, and the Helix level transition. Each keep-down link is proved. The
other items of the issue stay refused by name, with their reasons in #7945.
The maintainer session ordered the issue (coor seq 131643).

| Option | V2 | Proof or reason |
|---|---|---|
| Rotated WCS | planned | `generate` carries the walls into the frame of the WCS and the path back. A pocket reads no earlier pass (its stock is solid), so its walls and its path are in one frame. |
| Clearance link, Auto | planned | The hop of the kernel emitter: up to the clearance plane, across, down. Auto is a 2D Contour choice; every other generator reads it as Clearance. |
| Retract-plane link | planned | The same hop at the retract plane (`PocketParams::validate` holds it at or above the top; without one, the clearance plane). A descent that starts above the retract plane (the helix of a level starts over the top) is crossed at its start. |
| Keep-down link | planned | One line at the depth of the cut that the hop leaves, to where the descent reaches that depth: the next cut (between passes), or the point where the next level's helix passes that depth, which is cut there and continues (between levels). The line is proved when it is within the maximum stay-down length and each point of it is the centre of a tool disc inside the material that the cuts of that level cleared before it (their paths swept by the tool radius and eroded by it). Else the hop lifts to the retract plane with a note that names the reason (`links::TOO_LONG`, `links::NOT_PROVED`). |
| Helix level transition | planned | It is the V2 entry of each level. |
| Plunge, Ramp and the other transitions | refused: "does not plan a plunge / a ramp level transition yet: it enters each level by a helix" | A plunge or a ramp into the solid of the next level has no proof in V2. |
| 3+2 tilt, compensation, DXF sketch, Boundary, 'Do not touch', tool kinds | refused | Reasons in #7945. |

- The links rewrite the emitted path (`pocket_v2_links.rs`); they change no
  cut. A keep-down line between levels starts the helix of the next level at
  the depth just cut, instead of over the top: the part of the helix that it
  drops is in the column that the level cleared.
- A helix arc whose end is over its start is read as a whole turn. A flat
  arc is not: the emitter writes no flat full turn as one move.
- The retract hop shortens only a straight plunge at the start of the
  descent. A descent that starts with the helix (the clearance plane at the
  helix start, so no plunge before it) is kept whole: the hop crosses no
  lower than the helix start, and a plunge joins the two. A hop with no
  descent is kept as emitted. (#7952 audit 7906677791: the first form
  dropped the first helix arc there, a 3 mm break, and could index an
  empty descent.) Pins: `a_retract_hop_keeps_each_helix_whole` and
  `a_hop_with_no_descent_is_kept`; with the first form, both red.
- Open: where the clearance plane is at or under the helix start, the
  emitter writes the approach as a rapid, so the hop is not read and a
  keep-down link lifts to the clearance plane without its note. The path
  is safe; the note is missing.

**Dropped.** The kernel link stage for the hops (`pathkernel::link`): the
emitter crosses each hop at the clearance plane after the plans are made, and
the rewrite reads the cuts as they are emitted. A link that the kernel would
prove can only be shorter than this one. Planning a tilt and the others now:
#7945.

**Laws.**
- `machining2d::pocket_v2::tests::the_clearance_and_retract_links_cross_at_their_planes`:
  the highest hop at each plane, the same cuts; a retract plane under the
  start of the helix crosses at that start.
- `machining2d::pocket_v2::tests::the_keep_down_link_is_proved_or_lifts_by_name`:
  a line at Z-2 and the helix on from Z-2; each line in the pocket; each lift
  named; a short stay-down limit lifts by `TOO_LONG`.
- `machining2d::pocket_v2::tests::a_keep_down_line_over_uncut_material_lifts_by_name`:
  a line over material that no cut cleared lifts by `NOT_PROVED`.
  Mutation: with the outside test of the proof removed, it goes red.
- `machining2d::pocket_v2::tests::each_level_transition_but_the_helix_is_refused_by_name`.
- `view_prefs::planner_compare::pocket::frames`: under a WCS turned 30 deg
  about a point off the pocket, V2 neither gouges nor leaves stock in the
  setup frame (mutation: with the rotated-WCS refusal back, red); with the
  Retract and Keep down links, V2 neither gouges nor leaves stock, crosses at
  the retract plane or makes fewer hops; the old planner plans each job.

**Cost to change later.** Low: one module (`pocket_v2_links.rs`) and one
field of the pocket adapter.
