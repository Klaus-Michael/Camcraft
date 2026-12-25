## #4888 - Circular on the V2 path planner

**Decided.**

- Under `DEBUGGING V2 PATHS`, Circular plans with a recipe of its own over the
  entry stage, the load stage (`load_limit`), the arc fit, the finish step and
  the converter (`emit_levels`) of the kernel. No shared stage of
  `crates/pathkernel` or `kernel_emit` changes. The old planner is the default
  and its arm is not edited; the V2 arm never calls it. The level ladder
  (`cut_levels_for`) and the parameter check of the old planner are reused:
  they make no path.
- **One level is one unbroken path, all G2/G3.** In near the centre, a spiral
  outwards, one ring 0.2 mm short of the wall, a half circle onto the wall,
  one full circle on it, a half circle away from it, one lift. The tool never
  plunges, lifts or turns a corner on the wall.
- **The way off the wall rises** by up to 0.5 mm. It goes over the tracks of
  the spiral. At their depth it would cross them, and the shared crossing law
  reports each crossing (found on the first run in the application).
- **The spiral is made of exact half circles** about two centres on the X
  axis, each tangent to the next, carried in one finish step. The radial step
  of a turn is exactly the pitch, at most the stepover. It is the constant-step
  spiral of the kernel in exact form. The spiral guide gives 3,600 chords a
  turn, and a spiral cut is written as lines: about 25,000 blocks a level, the
  fault of #1558.
- **The final moves are the judge** (`circular_v2_check`): no move over the
  wall, one full circle on the wall for each level, the whole floor on 720
  rays, rates, order of the levels, each way down, each rapid. It never reads
  the verdict of a stage.
- **Plunge is planned** (it is the default of the window), near the centre and
  only for a tool that cuts at its centre. A Helix is about the centre of the
  hole, at the ramp angle, and its radius is never made smaller. When the
  entry stage would give another kind of entry, the job is refused.
- **The rapid down.** The converter feeds the whole way from the clearance
  plane (#8782). The recipe makes the part of it down to 2 mm over the material
  a rapid, only where each band of the tool stays inside the hole that the
  levels above opened (`column_clear`), and the judge reads it again on the
  final moves.
- **Posting is held** (**Path kernel on main**), with the note and the gate of
  #7774.

**The shank and the holder.** A hole always has standing stock beside the tool,
so this proof decides most real jobs. Each band above the flute that goes under
the top of the stock must be no wider than the cutter; else the job is refused
with the depth, the band and the overlap. Contact counts, as in the shared shank law.

Each band is read against the highest stock that it can reach: the box of its
own radius round the path (`standing` in the application). An operation ahead
lowers that height only by its SURE cut, the grid that bounds each cell from
above. The verifier reads the same grid before it lets a shank or a rapid pass.
Where the grid gives no answer, the top of the whole stock stands. So "face the
block, then the hole" is planned, and a rib that stands in the box keeps its
height.

The ladder reads the shared level read (`LevelStock::reread`), as the old arm
does. That grid has one height for each cell centre and may only lower a feed.
So the first rapid does not stop over the top of the ladder: it stops 2 mm over
the sure height over the hole, and the rest is fed.
With the Stock as the source of the operation the shared read of the stock at
the start gives no answer (`the stock is a mesh`), on the old planner too: the
ladder then starts at the raw top and the path says so. With a model or a pick
as the source the read works.

| Job (in numbers) | What must happen |
|---|---|
| R25, 6 mm mill (flute 15, shank 8 mm), stock 22, to Z0 | refused at Z7, where the shank gets to the block: it is 1 mm too wide. The old path of this job strikes the wall |
| R25, 10 mm mill, 60 deep / 64 deep (holder 44 mm wide from 62 mm up) | planned / refused: the holder |
| Stock 22, the whole block faced to 14, 6 mm mill | planned; without the Face refused at Z22 |
| Stock 22, a disc of R40 over the hole lowered to 14 | planned with the 6 and the 10 mm mill, first level Z9: the shank reaches R26 |
| Stock 22, a disc of R28 lowered to 14, 6 mm mill | refused at Z22: the disc leaves a part of the box of the shank |
| The whole block at 15, 6 mm mill | refused: the shank rests on the block at Z0 |

**The load.** The stage reads the radial WIDTH of new material, in mm, and it
is at most the stepover. It does not read an angle. At the same width the
contact angle in a hole is larger than on a straight wall, because the wall
curves round the tool: with a stepover of the tool radius a straight wall gives
90 degrees, and the second turn of the spiral (radius about 5 mm, 6 mm mill)
gives 107; it falls towards 90 as the turns grow. The old rings go inwards and
round a core that curves away from the tool: 86 degrees.
The stage does not see material that was cut less than one tool diameter of
path earlier, so it reads from the first turn whose half is one tool diameter
long; before that turn its reading is higher than the cut is (3.26 for 3.0 on
the default job). The turns before it are held by their radial step. One place
takes more: the first half turn after a plunge, up to 1.17 times the stepover,
because the plunge stands a third of a stepover beside the centre. A start
nearer to the centre would cost the default job one turn more.

The stage sweeps the cutter as discs an eighth of its radius apart. Between two
discs a scallop stays that the cutter does take, so each width reads too high by
that height, whatever the stepover. The limit gets that height and no more
(0.025 mm for a 10 mm mill). A cut of 1.2 times the stepover is refused at each
stepover (a test from 0.01 to 1 times the tool radius).

A long spiral is read where its cut can differ: the first three turns, the last
turn, the ring, the way onto the wall and the wall circle. The turns between
have the same radial step. So the work does not grow with the hole (before, a
6 mm mill at stepover 1.2 in R100 needed more reads than the stage makes). The
smallest stepover is a hundredth of the tool radius; under it the refusal names
that number.

**Considered and not taken: no ring** ("B"). The spiral could end on the wall,
with one wall circle after it. Computed: about 206 mm a level shorter, about
202 s for 263 s on the default job. The price: the wall circle takes from 0 up
to one stepover round the hole in place of an even 0.2 mm, so the tool bends
unevenly and the hole can come out less round. A Circular is used for a hole
with a size, so the even last cut stays. A "finish lap" field on the page could
offer the shorter path later; that is an issue of its own.

**Old against V2**, by the independent measure, from the emitted moves (R25,
stepover 3, stepdown 5, 20 deep, feed 800, plunge 200):

| | 6 mm, old | 6 mm, V2 | 10 mm, old | 10 mm, V2 |
|---|---|---|---|---|
| Path at depth (mm) | 2315 | 3401 | 2768 | 3112 |
| Fed down (mm) | 224 | 28 | 28 | 28 |
| Feed time (s) | 240.8 | 263.4 | 216.0 | 241.8 |
| Lifts | 32 | 4 | 4 | 4 |
| Over 170 degrees of contact, a level (mm) | 131.2 | 1.2 | 114.0 | 0.8 |
| Largest contact after the first turn (degrees) | 86 | 107 | 60 | 89 |
| Corners on the wall | 4 | 0 | 4 | 0 |
| Lifts straight from the wall | 4 | 0 | 0 | 0 |

V2 is slower on the same levels: see the PR body for the split. In the window
the stock stands over the part; there the old planner cuts one level more (at
Top of Part), so the seeded Circular (6 mm mill, part 12, stock 14) takes 131.5
s of feed on V2 and 150.9 s on the old planner.

**Refused by name** (each with "turn DEBUGGING V2 PATHS off for the old
planner"): a Vault floor, Outside as the pass start, a Ramp or Arc entry, start
and exit picks, a typed helix pitch, a level transition that is not the entry,
a stay-down link between levels, compensation in the control, a lead-out and
the other approach settings, tilt, a rotated WCS, a DXF source, Boundary
settings, "Do not touch" items, a tool with no flat bottom or with a diameter
that is not its swept one, a plunge with a tool that does not cut at its
centre, a helix that leaves a core or a dead centre, a stepover over the tool
radius, a level deeper than the flute, a floor under the bottom of the stock,
a fixture in reach, unread steel, an unknown stock top, and more work than
2,000 turns a level or 20,000 turns.

**Not on the page, so not planned:** a boss, spring passes and a helical wall.
Bore has the last two.

**Said on the path.** Retract Z, the link between passes and the longest
stay-down link do nothing here: a note names each one that is set.

**New numbers.** Smallest room of the tool centre: 0.05 mm. Up to 0.3 mm of
room a level has no spiral and no ring. A helix starts 0.5 mm over the
material. The ring leaves 0.2 mm (the value of 2D Pocket), or the stepover when
that is smaller.

**Stale consequence.** Circular joins `V2_PLANNED`. A setting that V2 refuses by
itself keeps the old path current under V2, as for 2D Pocket.

**Gaps found in shared stages (not changed here).**

- A spiral `Cut` of the kernel cannot hold more than one exact arc.
- `load_limit` reads small turns too high (see "The load").
- The note "Top below stock" says that approach rapids may enter uncut stock.
  It reads the parameters, not the path: a V2 Circular starts at the stock top.
- The converter feeds the whole descent from the clearance plane (#8782).
