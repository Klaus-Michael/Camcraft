## #4897 - Trochoidal Slot on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, a straight Trochoidal Slot plans with the
  strokes of `trochoidal_recipe`. The old planner stays the default, and its
  arm is not edited. No shared stage of the kernel changes.
- **The cut starts at one end.** With the start point at the end `a`, the
  strokes are one chain: each one starts where the one before it ends. So the
  open question of the kernel (the lift between two branches) does not come
  up. A plan whose strokes are not one chain is refused by name.
- **Each level** is a helix, a short opening, the strokes and one climb lap on
  the walls. The helix is 0.97 of the half-band wide, at most 0.98 of the tool
  radius. The opening ends 5 % past the half-band: a larger one engaged the
  tool by 105 to 122 degrees in the probes (tool 6 mm, slots of 9 to 24 mm).
- **The returns follow the user's setting**: lifted along the front that the
  stroke cut, at the return feed, or up to the retract plane. The kernel
  returns on the floor. `lifted_cut` proves that each lifted return is in air.
- **The moves are the judge.** The kernel calls its plan incomplete, because
  it proves no floor. So the module reads its own moves: the largest contact
  angle on a stock (`quality::measure`), no move past the walls, no plunge
  into material, and nothing left of the slot after the area that the feeds
  sweep (0.005 mm of tolerance). A plan that fails one of them is refused.
- **The engagement limit holds for each cut after the entry**, read on the
  whole path with all levels (pre-read of #8805). The entry is the helix and
  the flat circle that closes it: they cut into solid material, where no
  limit of the side contact can hold. The meter also counts each later cut
  inside the circle of the helix as entry, and that circle is nearly as wide
  as a narrow slot, so the module reads those cuts itself.
- **The forward step is the most that the planner may use**, as on the old
  planner. It is made 0.8 times smaller, at most 8 plans, until the angle is
  at most the engagement limit. A note names the smaller step.
- **The smoothing radius is not used**, and a note says so. It rounds the
  move from the wall into a loop of the old planner; the strokes have no such
  move. Its seed is 1.0 mm, so a refusal would refuse each new operation.
- **Refused by name:** conventional milling, a loop width, start and exit
  picks, a curved centerline, a 3+2 tilt, a DXF sketch, Boundary settings, 'Do
  not touch' items, a tool that is not a flat end mill, more than 400 strokes
  a level (the work bound), and each slot in which the kernel finds no
  turn-back (a slot not much wider than the tool).

**Known limits (measured, tool 6 mm, limit 90 degrees, release build, six jobs
at the same time).** V2 took 4 to 23 s for slots of 20 to 200 mm with one
level, 1.1 to 3.3 times the old planner, because the whole level is measured at
each step that is tried. A slot with more levels is measured one more time as a
whole: 32 s for 100 mm and three levels, 5 times the old planner. The move from the opening to the first stroke has the largest
angle, so it sets the step of the whole slot: 0.77 mm where the user allows
1.2 mm on a 12 mm slot.

**Dropped:** a start at the middle (two chains, and a lift that no stage
proves); strokes with stock left for the lap (the strokes then left pieces of
0.8 to 1.4 mm at the walls); a refusal of the default smoothing radius.
