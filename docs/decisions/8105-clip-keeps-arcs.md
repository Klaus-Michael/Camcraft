## #8105 - the clip of a 3D Finish keeps the arcs that cross its outline

- **Decided.** Where an area limits a 3D Finish (`finish_clip::runs`), an XY arc is cut where it crosses the outline of the
  tool-centre area, and each kept piece is an arc about the same centre with the same sense; the height runs evenly with
  the sweep, as in `cl::arc_chords`. The new code is `finish_clip_arcs.rs`. Straight moves clip as before.
- **Why.** The arc was replaced by chords at the finish tolerance. A chord runs inside its arc, so on a ring round a convex
  shape the ball went into the part by up to the whole tolerance: held as a gouge, or posted with no finding.
- **The outline has a slack for arcs.** A stretch of an arc that leaves the outline by no more than `ARC_TOL` + a quarter of
  the finish tolerance (at most 0.015 mm) is kept. The rings of the part ride on that outline: its round corners are
  flattened by up to `ARC_TOL`, and an arc leaves its ring by up to the fit budget. Without the slack the rings lose
  their corners. The slack also holds at an exclude boundary. Before, an arc whose chord ends stood inside was kept with a
  bulge of up to the whole tolerance. The cap stays under the pad of 'Do not touch' (0.02 mm less the flattening).
- **The ramped re-entry** of a tool that may not plunge read the kept chain in chords at the finish tolerance, with the
  same fault. It reads it at `ARC_TOL` now.
- **Dropped.** Chords on the outer side of the arc: the clip does not know the part's side. A finer chord tolerance: more
  moves, and an error that is only smaller.
- **Saved projects.** The path moves on unchanged inputs, so a 3D Finish with area controls, 'Do not touch' or picked faces
  reads Stale once (`stamp_8105.rs`). No other stamp moves.
- **Cost to change later.** Low: one file and one call.
