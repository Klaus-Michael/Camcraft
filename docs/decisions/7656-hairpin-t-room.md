## #7656 - Why the hairpin stage (b3) refuses control 3 (the T pocket): `HAIRPIN_NO_ROOM` at X43.71 Y45.80

**Decided.** (A draft on #7654, default OFF behind `CAMCRAFT_PLANNER=new`.
Authority: the order of the maintainer session, "take #7656 yourself now; find
the cause with a law that shows it, then fix or pin it as a default-OFF draft
on the stack".) No stage changes. Option (b) of the issue: a true rule of the
T corner. The refusal stays and is pinned by the law `hairpin_t_room`.

**Cause found** (control 3: S X0 Y28, tool D8, leave 0.2, step 1.6; the
clearing corner is X45.8 Y45.8):

- The refusal is the stroke of front 16 (rho 47.2), branch 0: the arc from the
  right wall (X45.8 Y39.41) to the top wall (X43.71 Y45.80), 6.73 mm. The place
  of the refusal is the end of that branch. Fronts 0 to 15 are planned.
- On that branch, for each diameter of the list, the turn-back fits for a cut
  end up to 4.8 mm along (d 5.0), 5.2 (d 4.0), 5.6 (d 3.2) or 5.8 (d 2.4), and
  free return ends (at least the wall stop 3.3 from the walls) exist. What
  fails, for each such cut and return end, is the biarc into the next front
  (front 17, rho 48.8).
- The biarc lands radially (it ends on the front `d + step` ahead of the
  return end, on the same ray from S). Front 17 in this corner is only a
  sliver: 1.02 mm of arc from X45.8 Y44.85 to X45.44 Y45.80, between the right
  wall and the top wall (front 18 is the stem only). The biarc can end on the
  sliver only from a return end on the same ray (polar angle 20.2 to 21.4 deg
  about S, 5.1 to 6.1 mm along front 16). There, for d 4.0, 3.2 and 2.4, the
  return end is at most 2.9 mm from the top wall (the law bounds it below the
  wall stop minus 0.2), so it is not a free end. For d 5.0 the turn-back
  leaves the region for a cut end of 5.0 mm or more along, so the return of a
  cut that fits ends before the sliver (4.8 against 5.1 mm).
- Front 17's sliver cannot be cut by a hairpin of the list either (law): the
  points at least the wall stop from both walls are the square below X42.5
  Y42.5, which reaches 44.90 mm from S. The front `d` behind the sliver is at
  46.4 (d 2.4) or 45.6 (d 3.2) from S, outside it; for d 5.0 and 4.0 the half
  circle of the turn-back leaves the region for each cut end of the sliver.
- Experiment, not kept: with the biarc dropped where it does not fit (the
  stroke ends with its return), front 16 is planned and the same refusal
  moves to the sliver of front 17 at X45.44 Y45.80. So the refusal is not an
  artefact of how the stage places the biarc: the material between front 16
  and the corner (up to the corner at 49.13 from S) has no hairpin of the list
  under the wall stop 3.3.
- Gap (a) is thus not the case: the room is looked for in the right place and
  no check is stricter than the design (wall stop 3.3 from each clearing
  boundary, design 4.3 Q6).

**Why.** The smaller true thing: the stage is right, the T corner is what
design 4.3 cannot cut. Changing the stage to drop the biarc would only move
the refusal one front out; changing the wall stop or the list would be a new
number.

**Dropped.**

- Drop the biarc where it does not fit (the experiment): it moves the refusal
  to front 17, and would change the stroke ends of control 4 where the
  biarc is dropped today only by a note; no gain for control 3.
- A smaller wall stop at a convex corner, or a smaller diameter list for a
  sliver: a new number and a new rule; not invented here.
- A refusal that names front 17 (the sliver) instead of the end of front 16:
  the place is a symptom at the end of the branch before the sliver; the
  reason "narrower than the smallest hairpin" is true for both.

**Readings that moved.** None. The stage, the b5 law of the T refusal (same
refusal, same place) and the old planner are unchanged; the doc comment of the
b5 T law now cites this file instead of "a gap of the hairpin stage".

**Waits for the maintainer.**

1. What does the T pocket need at the far corners of the bar (the two corners
   X +-45.8 Y45.8)? The material outside front 16 up to the corner (about 1.9
   mm at the corner) is a sliver that the wall stop 3.3 forbids a hairpin in.
   Options: (a) a corner rule of the wall stop at a convex corner (a new
   number), (b) leave that material to the finish laps (step b6) and let the
   stage end the fronts where no hairpin fits (a rule and a count), (c) keep
   the refusal and plan the T with another strategy. Recommended: (b), after
   the finish laps exist; until then keep the refusal. No number is chosen.
2. Is the refusal place acceptable (the end of the front 16 branch, not the
   sliver of front 17)? Recommended: yes.
3. The numbers in the law (5.1 mm, 4.8, 0.2 margin, 2.9 mm, 44.90) are
   measured on control 3, not rules; they pin the reading and move with it.

**Not covered.** Other T sizes, the left corner by symmetry (the law checks
the right one), control 2 by the same stage (not run), the finish laps.

**Cost to change later.** Low: one law file, no stage change.
