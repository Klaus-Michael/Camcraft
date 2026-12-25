+++
title = "Probing"
description = "The Probe operation: what it finds, its settings and defaults, what it writes into the program, and the guards around the stylus."
weight = 3
aliases = ["guide/operations-probing/"]
+++

This page is the reference for **Probe**, in the **Probe** group of
the [operations](@/guide/operations/_index.md) ribbon. For the tabs themselves
and what a click picks, see that page; for what a refusal means in
general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min).

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## Probe

<!-- catalog:examples:start -->
**Example cases**

- [probing/probe-face](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/probing/probe-face)
<!-- catalog:examples:end -->

{{ <icon name="op-probe" /> }} ![View of a probe approaching a surface, measuring and backing off.](../../../operation-paths.svg#Probe)

**For:** measuring the part on the machine with a spindle touch probe and
either setting a work offset from what it finds or checking the part
against the model. It cuts nothing and removes no stock.

**The tool.** A touch probe; anything else is refused: "a probe operation
mounts a touch probe, not a ...". The stylus ball's diameter is the
tool's diameter.

**Picks.** One feature on the Geometry tab seeds the operation; the pick
writes the mode, directions and expected contact, and one undo takes it
back:

- a flat face: a **Face** touch against its outward normal;
- a straight edge: an **Edge** touch on the side face under it;
- a corner: an **Outside corner**, one X touch and one Y touch;
- a round vertical wall or rim: a **Bore centre** or **Boss centre**.

What the probe cannot touch honestly is refused: "the picked face is not
planar - a face touch needs a flat face"; "the picked face looks down -
the stylus only descends in Z; probe it from a side"; "the picked face
stands ... off X, Y and Z - a probe touches along an axis"; "the picked
wall is not vertical (a cone, fillet or tilted wall) - a bore or boss
centre is found on a vertical round wall".

| Tab | Setting | Default |
|---|---|---|
| Geometry | Find | Face (Edge, Outside corner, Bore centre, Boss centre, Rectangular boss / web, Rectangular pocket / slot) |
| Geometry | Touch toward | -Z (a corner: X and Y touch directions, +Y for Y) |
| Geometry | Radius (bore / boss) | 10 |
| Geometry | Length in X / Width in Y (rectangle) | 0 / 0 (0 skips that axis) |
| Geometry | Expected contact X / Y / Z | 0, 0, 0 (the pick sets it) |
| Heights | Clearance (safe plane) | 25 above the stock top |
| Passes | Approach clearance | 5 |
| Passes | Probe distance | 1 |
| Passes | Back-off | 1 |
| Passes | Depth below edge / Corner inset | 3 / 5 |
| Feeds | Seek feed / Measure feed | 300 / 30 |
| Machine | Result | Set G54 (Report and stop, Set G54 to G59) |
| Machine | Tolerance | 0.5 |

Each touch is a fast seek, a back-off and a slow measuring re-probe; a
centre is the mean of opposite wall touches. A **rectangular boss** (or a
web) is touched inward from outside, two touches across X and two across
Y; a **rectangular pocket** (or a slot) is entered at its centre and
touched outward. A size of 0 skips its axis, so a web or a slot is
probed in one axis only. A rectangle also gives the size error on each
probed axis: the distance between the two trips less the nominal
distance (the stylus ball cancels out). A positive value is a larger
feature. The size error is reported only; **Tolerance** applies to the
centre. The **Probe distance** is a
search limit past the expected contact, not a destination: the probe
stops where it touches, and alarms if nothing trips by then.

**What it writes.** The post writes each touch as a probing (skip) move,
the back-off as an incremental move from wherever the stylus tripped, and
the moves between touches as protected moves that stop on an unexpected
contact. Then the result: with **Set G54..G59** the found position is
written into that work offset; with **Report and stop** nothing is set.
Either way, a found position further than **Tolerance** from the model
stops the program with a message, and a touch that finds nothing alarms.

**The values a Tormach (PathPilot) program reports.** All values are in
the program's unit (inch in a G20 program, mm in a G21 program). Each
value has a `DEBUG` line in the status display that names the unit; the
program does not stop for it.

| Parameter | Find | Value |
|---|---|---|
| `#190`, `#191` | every mode | the deviation of each found axis, in the order X, Y, Z: the found position minus the expected position. A bore or boss gives the centre error in X (`#190`) and in Y (`#191`) |
| `#192` | Bore centre, Boss centre, a rectangle probed in X and Y | the X diameter (or size) error: the measured diameter across the X touches minus twice the **Radius**, or for a rectangle the measured length minus **Length in X** |
| `#193` | Bore centre, Boss centre, a rectangle probed in X and Y | the Y diameter (or size) error, the same across the Y touches |

A positive diameter error is a bore or a boss that is larger than its
nominal size. The diameter is the distance between the two opposite trips
plus the stylus ball diameter (bore) or minus it (boss). The ball diameter
is the diameter of the probe tool. The diameter error is reported only: no
tolerance applies to it, and it never changes a work offset. A rectangle's
size error is the same value across its two opposite touches, and its
`DEBUG` line reads `DIA ERROR` too. A rectangle probed in one axis only (a
web or a slot) has one found axis: its deviation is `#190` and its size
error is `#191`.

The Fanuc, Haas, Sinumerik, Mazak, Doosan DNM and Tormach posts write
probing. The Heidenhain and Carvera posts refuse probing. A post script
that cannot write a probing move is refused by name
("probing: this post script does not define onProbeMove - it cannot write
a probing (skip) move, so the probe operation is refused").
The Tormach post reports the size errors of a bore, a boss and a
rectangle. The other posts set or check the centre only.

**The guards.**

- Every stylus move is judged against the model: a ball that comes nearer
  than its radius to the part anywhere before or after the expected
  contact is a stylus driven through material, flagged as a gouge, and the
  post is held. A modelled probe body is judged above the stylus too.
- A probe distance over 2 mm is flagged ("probe distance ... mm at move
  ...: the search may run that far past the expected contact, beyond the
  2.000 mm a stylus is trusted to overtravel (the post is not held)").

**Common refusals:** "the back-off must not exceed the approach
clearance"; "probe feeds must be positive and the measuring feed no
faster than the seek"; "an edge is probed along X or Y, not Z"; "a corner
takes one X touch and one Y touch"; "a bore of radius ... mm has no room
for a ... mm stylus ball and its back-off"; "a rectangular boss or
pocket needs a size in X or in Y (0 skips an axis)"; "a pocket ... mm
wide in X has no room for a ... mm stylus ball and its back-off"; "the safe plane Z ... does not
clear the probed feature (top ...) by the stylus ball and the approach";
"the probe tolerance must be positive"; "the work offset to set must be
one of G54..G59".
