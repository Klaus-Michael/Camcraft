+++
title = "Multi-axis operations"
description = "One section per multi-axis kind: what it is for, its key settings and defaults, what it picks, the reach and collision checks, and the refusals you are most likely to meet."
weight = 6
aliases = ["guide/operations-multiaxis/"]
+++

This page is the reference for the kinds in the **Multi-axis** group of
the [operations](@/guide/operations/_index.md) ribbon: 5-Axis Contour, 5-Axis
Parallel, 5-Axis Flow, Multi-Axis Contour, Swarf, Advanced Swarf, Rotary
Contour, Rotary Parallel, Rotary Offset, Rotary Flow, Rotary Guided,
Multi-Axis Rough and
Multi-Axis Deburr. For the
tabs themselves and what a click picks, see that page; for what a refusal
means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min),
angles in degrees. The defaults below are what a freshly created operation
starts with: feed 1200, plunge feed 300, climb milling on, clearance 25
above the stock top, top at the model top, bottom at the model bottom,
stepdown 5, stepover 3 and tolerance 0.05. A retyped operation keeps the
numbers it already had; a retype from an indexed (3+2) operation drops
its tilt.

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## What every multi-axis kind shares

**The tool.** The finishing and roughing kinds below use a ball-nose tool.
Rotary Parallel, Rotary Flow and Rotary Guided also take a flat end mill
or a bull-nose tool, but a program with one of these cannot post yet (see
[Rotary Parallel](#rotary-parallel), [Rotary Flow](#rotary-flow) and
[Rotary Guided](#rotary-guided)).
Multi-Axis Deburr uses a chamfer mill instead. A wrong tool is refused by name.

**The pose: lead, side tilt and max tilt.** Each kind carries the same three
angles on its Passes tab. The defaults are 0 / 0 / 90, except Multi-Axis
Deburr, whose max tilt starts at 30 degrees:

| Setting | What it does |
|---|---|
| Tool lead angle | signed, along the feed: a positive lead leans the tool forward with the feed, off the surface normal (off the radial for the rotary kinds). A negative lead leans it back, trailing the cut: this is what machinists call a lag |
| Side tilt angle | across the feed: a positive value leans the spindle end to the right of the feed direction, seen from the spindle; a negative value leans it to the left |
| Max tilt | the cone the spindle may open from the normal; where the surface asks for more, the lean folds onto the cone's edge |

The project file and MCP keep the stored name `lag_deg` for the side
tilt, so older projects and scripts keep their values. Multi-Axis Deburr
is different: its lead and **Tool lag angle** both lean along the travel,
and the ride leans by the lead minus the lag
([Multi-Axis Deburr](#multi-axis-deburr)).

The ball's centre does not move when the tool leans: the pose decides
which way the spindle points, not where the cut lands. The ball-tool kinds
verify their cuts against the model as a swept ball, within the kind's
tolerance. Multi-Axis Deburr instead checks its cone, shank and holder.

**Notes of the base plan.** 5-Axis Contour, 5-Axis Parallel, 5-Axis Flow,
Swarf and Multi-Axis Rough first plan the cut points, then pose the tool
on them. The posed path keeps the notes of that plan, first and in order,
so a note such as a refused sample or an uncut steep flank shows on the
status line and on the operation, and is not lost when the tool is posed.

**Avoid shank collisions** (5-Axis Contour, 5-Axis Parallel, 5-Axis Flow,
Multi-Axis Contour and Multi-Axis Rough; off by default). Where the posed
tool's shank would touch the part, the spindle tilts to the nearest clear
angle inside the max-tilt cone; positions never move. Where no angle in
the cone clears, generation stops: "the shank of the tool touches the part
at move ... of the posed path, and no pose inside the max-tilt cone (...
deg) clears it - widen the cone, shorten the tool, or turn shank avoidance
off". With the switch off, a shank that touches is still caught by the
verification at the post gate.

**Pose swings happen in air.** A pose change of more than 30 degrees
between moves below the clearance plane is refused ("... pose swing ...
deg at move ... - refused: a pose turn past 30 deg happens in air, never
on a cut"); the links retract, swing and plunge instead.

**The machine must reach the pose.** A leaning move needs a machine with
tilting rotaries. The machine check refuses each move the mounted machine
cannot hold, by name: "move ... tilts the tool; <machine> states no
tilting rotary", "move ... commands B ... deg; <machine> states no B
axis", "move ... commands A ... deg, the travel is ...". A machine whose
only rotary turns about X (a 4th-axis table) is judged through that one
axis: "<machine>'s only rotary, A about X, cannot reach that pose". The
built-in **Tilt-head 5-axis** machine can hold the poses; the plain VMC
cannot, so post multi-axis work with a machine that states its rotaries.

## 5-Axis Contour

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-contour5d" /> }} ![View of waterline passes with a leaning tool axis.](../../../operation-paths.svg#Contour5D)

**For:** finishing steep walls with waterline rings, with the tool leaning
off the wall. Choose it over 3D Finish's waterline when the holder or
shank would rub a deep wall at a vertical pose.

**Picks:** none; it rings the whole model.

It rides the outside of the model only. Where its Z band meets an inside
wall that is open from above (a through window, a hole or a pocket), it
would leave that wall uncut, so it refuses the level by name with the Z
and the X Y of the opening: "5-Axis Contour rides the outside of the model
only: at Z ... its band meets an inside wall ...". Move the band (Top Z and
Bottom Z) out of the opening, or machine the inside wall with a 2D Contour
or 2D Pocket. An opening that the tool cannot enter from above (a pocket
open only from below) is not refused.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | Top is the first ring's plane, Bottom the last level's |
| Heights | Hop below clearance (Retract Z) | off |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Cusp height | 0.05: levels drop by 2 x sqrt(tool radius x cusp height) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

## 5-Axis Parallel

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-parallel5d" /> }} ![View of parallel surface passes with a leaning tool axis.](../../../operation-paths.svg#Parallel5D)

**For:** raster finishing of open, shallow-to-moderate ground with a
leaning tool. Choose it over 3D Finish's parallel when a lead angle keeps
the ball off its dead centre on flat-ish ground.

**Picks:** none; it covers the whole model.

| Tab | Setting | Default |
|---|---|---|
| Passes | Stepover | Auto: from Cusp height and tool by the scallop law, times the slope's cosine |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Cusp height | 0.05 |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

A stated stepover is the flat-ground spacing; on a slope it follows the
terrain's cosine.

5-Axis Parallel takes a start point and an exit point. The cut starts at
the raster corner nearest the start point. The last pass ends at the
corner nearest the exit point. A pick that no corner is near is refused
by name.

## 5-Axis Flow

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-flow5d" /> }} ![View of curved surface passes following the surface direction.](../../../operation-paths.svg#Flow5D)

**For:** the 5-Axis Parallel's lines, but following the surface's own
least-curving direction instead of a straight raster. Choose it on
blended, sweeping ground where straight lines cross the flow; flat ground
is cut in straight passes. The settings and defaults are 5-Axis
Parallel's; the direction is read from the model, not set.

## Multi-Axis Contour

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-contour" /> }} ![View of a leaning tool following a picked spatial chain.](../../../operation-paths.svg#MultiAxisContour)

**For:** riding the ball along picked model edges wherever they stand,
with a leaning tool: a chamfer or trace along a 3D edge. Choose it over
the 2D Trace when the edge is not in one plane.

**Picks:** one or more edge chains on the Geometry tab. A new one cuts
nothing until chains are picked: "multi-axis contour needs at least one
picked edge chain of two distinct points".

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | the machining window; a chain outside it is refused, never clipped |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Tolerance | 0.05 (the verify budget only; it authors nothing) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**Common refusals:** "Multi-Axis Contour needs a ball-nose tool, '...' is
a ..."; "picked chain ... stands at z ..., outside the window [..., ...]
- widen Top/Bottom of Part Z or re-pick"; "multi-axis contour found no
model to ride".

## Swarf

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/five-axis](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/five-axis)
<!-- catalog:examples:end -->

{{ <icon name="op-swarf" /> }} ![View of passes along a ruled flank with a leaning tool.](../../../operation-paths.svg#Swarf)

**For:** finishing ruled flanks (surfaces straight in one direction, such
as a drafted wall) with passes along the ruling. Choose it on ruled
walls; doubly-curved ground is 5-Axis Parallel work.

**Picks:** none; the ruling is read off the model.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | Top is the first line's plane, Bottom the last one's |
| Passes | Stepover | Auto: by the scallop law, across the ruling |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Cusp height | 0.05 |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

![Unsafe CamCraft five-axis swarf example with red collision paths along a cylindrical blade](../../../images/guide/op-multiaxis-swarf.png)

**Unsafe example — do not post or machine.** In
`examples/guide-multiaxis.camproj`, `Swarf1` has **1197 shank-hit warnings**
(the shank or holder intersects material), **19 sweep-hit warnings**
(the tool assembly intersects material during a pose change),
**9 rapid-in-stock warnings** (rapid moves enter remaining material), and
**6 rapid-in-part warnings** (the tool meets the part on a rapid move). The
red paths show this unsafe state; this is not a verified swarf recipe. Post
refuses the project and names these collisions. That refusal is correct.
Before using this setup, rough away interfering stock and select a tool
assembly with enough reach to clear the part. Correct the lead or the side tilt, or split
and reorient the passes where the assembly cannot clear the flank. Set
clearance and retract heights so rapid moves and pose changes happen clear
of the remaining stock, part and fixtures. Regenerate the toolpath and verify
the corrected operation with no shank-hit, rapid-in-stock, sweep-hit or gouge
warnings before posting or machining. A posed program reported as "not judged"
by stock simulation is not a safety pass; see
[Checks](@/guide/multi-axis/checks.md).

**Common refusals:** "swarf found no ruling to follow - this surface
curves about the same in every direction; doubly-curved ground is 5-Axis
Parallel or Scallop work"; "this model's ruling runs along Z (vertical
walls): its flanks belong to the waterline rings, which is 5-Axis Contour
work"; "the ruling turns across the region - no single straight pass
direction follows it; split the ruled faces or finish with 5-Axis
Parallel"; "the mesh is too coarse for the ruling to be seen anywhere:
refine it or finish with 5-Axis Parallel".

Each exit rise under a lying tool is proved with an exact swept-tool
distance. A retract rapid that cannot rise straight up first leaves along
the contact normal.

## Advanced Swarf

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-advanced-swarf" /> }} ![View of successive coarse and fine passes along a ruled flank.](../../../operation-paths.svg#AdvancedSwarf)

**For:** Swarf run coarse to fine. Each rough pass relaxes the Cusp height
fourfold and doubles the spacing; the last pass cuts to the stated
Cusp height. Choose it over Swarf when one pass would take too much at
once.

Settings as Swarf, plus **Pass count** on the Passes tab: 2 on a new
operation, 1 to 4 (the panel clamps it). Refusals as Swarf.

## Rotary Contour

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-contour" /> }} ![View of ring passes around the fitted rotation axis.](../../../operation-paths.svg#RotaryContour)

**For:** finishing a turned workpiece in rings around its axis, the tool
posed off the radial. The axis follows the operation's **Rotation axis**,
else the mounted machine, else a fit to the model. Choose it
for a part standing on its axis; a bar lying flat is Rotary Parallel work.
The Rotary Contour and Rotary Parallel toolbar icons show this difference:
an upright Z part axis and a horizontal X part axis.

**Picks:** none.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | mapped onto stations along the fitted axis: Top where the run starts, Bottom where it ends |
| Heights | Clearance radius | off; while it is on, the radius sets the rapids and links and Clearance Z keeps a note. Keep Clearance Z above the work: a value below it can change the program. Top Z and Bottom Z stay: they are stations along the axis |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90, off the radial |
| Passes | Cusp height | 0.05: stations drop by the scallop law |
| Lead in / Lead out | Lead in/out / Lead arc radius | None: a radial plunge in and a radial lift out (Tangential seeds a 2 mm radius) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**Lead in / Lead out.** With **Lead in/out** set to **Tangential**, each
pass (each ring on Rotary Contour) that a radial plunge enters runs onto
the part along a half circle of the **Lead arc radius**, tangent to the
pass at its start. Each pass that a radial lift leaves runs off along the
mirrored half circle. The circle lies in the plane of the pass and the
radial, so the plunge stops two radii off the part. The tool holds one pose
through the lead, so the rotary does not turn. Every lead is checked against
the part with the same ball-clearance check as the passes, and it must stay
under the retract radius. With a **Stock to leave** on Rotary Parallel, the
check reads the ball, the shank and the holder grown by it, so a lead keeps the
allowance too. With **Do not touch** items on Rotary Parallel, each lead must
also keep their clearance. With a tool that is not centre-cutting, a lead that
would plunge into the stock is not written. A lead that fails a check is left out: that
pass keeps its plunge or lift, and a note names the pass and the reason. The
notes also count the leads written. A link that is not radial takes no lead,
for example the axial links of a standing part without radial heights. A
radius that is not a number above 0 is refused by name. On Rotary Parallel,
a Tangential lead is also refused by name with a flat end mill or a
bull-nose tool ("a pass lead ... is not proved for a flat or bull-nose tool
yet - set the pass lead to none"), and together with a **Stepdown** ("a
tangential lead's arc is proven against the part, not against the stock the
stepdown's levels leave - turn the tangential lead off, or leave the
stepdown empty"): turn the lead off for the roughing levels or leave the
stepdown empty. **None** is the program without leads, unchanged.

**Resolved rotation axis.** On the **Passes** tab, Rotary Contour, Rotary
Parallel, Rotary Offset, Rotary Flow and Rotary Guided show **Resolved rotation axis**
with its source (**Stated by operation**, **Stated by machine** or **Fitted
from model**), the **Axis point (setup frame)** and the **Axis direction**.
The rows read the current draft and use the same resolver as generation. They
read **Unavailable** when the resolver cannot give a line.

**Common refusals:** "the model's normals share no rotation axis - a
turned workpiece is rotary work; finish a freeform with the 5-Axis
kinds"; "every axis fits this model equally - it curves the same the
world around; domed ground is 5-Axis Contour or Parallel work"; "the
work's axis lies flat on the table - a laid bar is finished with passes
along it: Rotary Parallel".

**A part that is not a shape of revolution.** On a stated rotary line (the
operation's own axis or the machine's), Rotary Contour finishes an oval,
lobed or flatted part with rings. At each axial station the ball runs once
round the part, dropped onto it along the radial, and the swept-ball check
proves every move. A ring stops where the radial ball cannot finish: a face
at the ball's equator, ground thinner than the ball, or the stated shank or
holder within 0.5 mm of the part. A note names each kind of stop with its
axial stations and the stock left there. The verify does not report a
missing pass, so finish that stock with another operation. On such a part,
lead, side tilt, a radial band, picked faces and Do not touch items are refused by
name. Every closed ring turns A one whole turn the same way, so A winds on,
ring after ring, and the next operation unwinds it. This costs cycle time: at
an A rate of 360 degrees a minute, each ring takes at least one minute. The
program's note states the turns.

### Height cylinders of the rotary kinds

A height that is a radius about the rotation axis shows in the 3D view as a
see-through cylinder about that axis. It has the colour of its height
(Clearance, Retract, Top, Bottom), a circle at each end, lines along its
length, a light fill and a name tag. It starts a little before the stock and
stops a little after it. With no stock it spans the model.

- On Rotary Contour, Rotary Parallel and Rotary Offset the cylinder stands
  where the **tool tip** goes. A height with no radius is a Z, and it shows
  as a flat plane. While **Clearance radius** is on, the rapid moves use that
  radius and not the Clearance Z above it on the page.
- On Rotary Parallel with **Stock to leave**, the rapid moves and the links
  stand the allowance further out than the cylinder. For example, with
  0.5 mm to leave, a Clearance cylinder at 16.2 mm has its rapid moves at
  16.7 mm.
- On Rotary Flow and Rotary Guided the cylinder stands where the **ball
  center** goes. The name tag and the heights key say "(ball center)".
- Links hop at the lower of the two radii on Rotary Contour and Rotary
  Parallel. If you set Retract above Clearance there, its cylinder shows at
  the Clearance radius.
- The cylinder follows a value while you edit it. The heights key gives the
  value with an "R".
- A click goes through the cylinder to the part. The cylinder changes no
  toolpath.
- If the view shows no cylinder, the axis or the radius cannot be read. For
  example, "Stock OD" needs a stock.

## Rotary Parallel

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrap-right-inch](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrap-right-inch)
- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-parallel" /> }} ![View of passes along a bar at successive rotary positions.](../../../operation-paths.svg#RotaryParallel)

**For:** finishing a turned bar with passes along its fitted axis, spaced
around the turn. Choose it for a bar lying on the table.

Settings as Rotary Contour (including the **Clearance radius** note on the
Heights tab), plus **Stepover** (Auto: by the scallop law,
around the turn; a stated value is the spacing around the turn). Its
heights are read as radii about the bar's axis. The 3D view shows a
set radius as a see-through cylinder (see
[Height cylinders](#height-cylinders-of-the-rotary-kinds)).

**The tool.** A ball-nose tool, a flat end mill or a bull-nose tool. The
last two follow the ball's passes, each point moved out until the real
cutter rests on the part.

> A program with a flat end mill or a bull-nose tool **cannot post yet**.
> The check finds a gouge of the real cutter, but it does not measure the
> stock that the cutter leaves, so the post is refused. Use a ball-nose
> tool for a part that you want to cut.

With these two tools, the operation refuses by name:

- a part that is not round;
- a stock to leave;
- **Do not touch** items;
- a lead or lag angle;
- picked faces;
- a radial top or bottom height;
- stock that goes on past an end of the model;
- a tool that does not cut at its center, where it would need a ramped entry.

**Stock to leave** on the Passes tab (mm, 0 by default) leaves a radial
allowance on the part, as on Rotary Flow (see
[Stock to leave](#stock-to-leave-on-the-rotary-ball-kinds) there).

### Stepdown on Rotary Parallel

**Stepdown (radial)** on the Passes tab (mm, empty by default) roughs the
bar in levels with the same passes that finish it, as on Rotary Flow (see
[Stepdown on Rotary Flow](#stepdown-on-rotary-flow) for the levels, the
skipped air, the link cylinders and **Max passes**). What differs:

- The passes are planned once, at the operation's **Stock to leave**.
  Each level holds those passes outside its own cylinder about the
  rotation axis, so every level is the finishing raster, lifted where
  the part lies inside the cylinder.
- The skipped air reads the stock as the cylinder around the setup's
  stock, not position by position. So more air over a stepped bar is fed
  than on Rotary Flow, never less. With a lead or a lag, the moves that
  the level above already cut are fed again.
- Each level enters each span it cuts along the radius. So a stepdown
  needs a centre-cutting ball: a tool that must ramp in is refused by
  name.
- The ladder reads its top from the setup's stock and its bottom from
  the part. A stated radial **Top** or **Bottom** on the Heights tab is
  refused by name; the Z band (Top and Bottom of Part Z) still windows
  the passes along the bar. Picked faces keep each level's cut over the
  picks.
- **Do not touch** items are kept clear by the one pass only. A stepdown
  with any item is refused by name: clear the items, or leave the
  stepdown empty. A part that is no shape of revolution (the wrap
  passes) takes no stepdown either.
- Each level is checked against the part with the planned ball. Beside a
  wall that faces across the radius (a keyway's side), a level that
  would have to back out into the wall is refused by name, never cut.
- Empty gives the same program as before, and the project file does not
  write the keys. Through MCP, set `stepdown` and `max_passes` in the
  `params` of `add_operation` or `edit_operation`. A stepdown that is not
  above 0, a Max passes below 1, or a Max passes with no stepdown is
  refused when you apply it or open the file.

**Common refusals:** "the work stands on its axis - passes along a
standing bar are its rings: Rotary Contour"; "Rotary Parallel reads its
... height as a radius about the bar's axis: ... mm does not clear the
work's ... mm radius - raise it"; "Rotary Parallel: a stepdown needs the
setup's stock ..."; "Rotary Parallel: a stepdown reads its top from the
stock's radius and its bottom from the part ..."; "Rotary Parallel: a
stepdown enters each span along the radius ... it needs a centre-cutting
ball ..."; "Rotary Parallel: ... needs N levels, but max passes is M -
raise max passes or the stepdown"; "Rotary Parallel: a stepdown is not
read against "Do not touch" items (...) - clear them on this operation, or
leave the stepdown empty ..."; "Rotary Parallel: a stepdown cuts radial
levels of a part that turns about its axis, and this part is no revolve
..."; "max_passes caps the stepdown's levels - set stepdown, or clear
max_passes"; "Rotary Parallel with a flat end mill: a pass lead (its moves
are added after the seat and proved for a ball) is not proved for a flat or
bull-nose tool yet - set the pass lead to none" (the same with "a
bull-nose tool"); "Rotary Parallel: a tangential lead's arc is proven
against the part, not against the stock the stepdown's levels leave - turn
the tangential lead off, or leave the stepdown empty".

**Do not touch** on **Geometry > Boundary** protects model faces or edge
chains, as on 3D Finish (see [Rotary Guided](#rotary-guided) for how the
passes stop at them).

## Rotary Offset

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/wrapped](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/wrapped)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-offset" /> }} ![View of roughing passes wrapping around a turned workpiece.](../../../operation-paths.svg#RotaryOffset)

**For:** roughing a turned bar by wrapping: each level peels a radial
infeed off the skin, the passes spaced around the bar. Choose it to rough
before Rotary Contour or Rotary Parallel.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance Z / Top Z / Bottom Z | stations along the fitted axis; the ladder roughs only between them |
| Heights | Clearance radius | off; while it is on, the Clearance Z row is hidden: Rotary Offset does not read Clearance Z, and its value comes back when the radius is off. Top Z stays: it is a station along the axis |
| Heights | Stepdown (radial) | 5 |
| Passes | Stepover | 3, in developed arc length around the bar |
| Passes | Stock to leave | 0 |
| Passes | Strategy | Auto (Zigzag, Waterline, Adaptive, Offset rings) |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Tolerance | 0.05 (the verify budget) |
| Lead in / Lead out | Entry | Plunge, down the radial (also Ramp, Helix, Arc) |
| Lead in / Lead out | Level end | Straight lift (also Arc) |

**Entry and level end.** With **Entry** set to **Plunge**, each level starts
with a dive down the radial into the stock. **Ramp** and **Helix** go down
into each level along the cut or around a bore. The ramp angle and the
helix angle are true angles at the tool tip, at the radius of each level,
not on the unwrapped sheet, so no part of an entry is steeper than the
angle you set (the ball centre, farther out, is shallower). A helix set
by its pitch keeps that drop per turn. A Ramp with no angle of its own
zig-zags at the level-to-level ramp angle. With **Entry** set to
**Plunge**, nothing is mapped: a Keep down level link that ramps along a
ring keeps its level-to-level ramp angle as measured on the unwrapped
sheet.
With **Level end** set to **Arc**, each level ends with a quarter arc that
rises along its last cut, instead of a straight lift. Its radius is the arc
radius, or the tool diameter when no arc radius is set.

Each entry and each lead-out must fit in the area that the level has
cleared, below the clearance radius, and clear of the part in the posed
program. Where one does not fit, that level keeps the plunge or the
straight lift. The status line names the level by its radius and gives
the reason, for example "level R 12.000: lead-out: the arc's lead room is
blocked - a straight lift instead". If an entry or lead-out comes too
close to the part in the posed program (the ball, or the tool above it
along its pose, leaning with any lead or side tilt: its flutes, its shank and
its holder at their own diameters, or the tool's drawn neck and modelled
holder body where it has them), every level uses the plunge and the
straight lift, and the status line says why. That program is checked the
same way; if it fails too, the operation is refused with both reasons. **Level end: Arc** is
available on Rotary Offset only. Over MCP it is the operation parameter
`links.approach.level_exit_arc` (`true` for the arc). The project file
writes this key only when the arc is on.

With **Strategy** set to **Zigzag**, each level finishes its walls with a closing
ring. This removes the cusps between row ends on flats and other walls
perpendicular to the rows. A ring that wraps the full turn skips the seam's
duplicate edges, so it does not cut the same seam line twice. A boundary
that does not wrap the seam closes normally. Inspect the generated path;
this does not change the Adaptive seam refusals below.

The wrap opens the part along one seam. Where no seam angle passes clear
of the part's features, for example on a stepped drum from a STEP file
with a pocket wrapped into its skin, the wrap cuts its seam straight
through a plain band of the outer skin or an end cap, in the middle of the
widest such band, away from every feature. Only where a feature goes all
the way round, so that every angle meets it, is the part refused.

**Common refusals:** "the rotary wrap needs a closed solid, but the mesh
is open: ... edges bound one facet only (a hole in the skin)"; "at every
angle the seam could take (a feature all the way round), ..."; "a feature
that is not turned (a flat, a keyway, a cross hole) crosses the rotary
wrap's seam ..."; "the wrapped work has no radial extent to rough"; "the
height window leaves no station of the work to rough".

## Rotary Flow

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-flow" /> }} ![View of flow passes that blend between two picked helical edges on a turned rotor.](../../../operation-paths.svg#RotaryFlow)

**For:** finishing a helical band on a turned part, such as the flank of
a screw rotor or a spiral groove, on a continuous 4-axis rotary. The
passes blend from one picked guide edge to the next, so each pass follows
the helix. Choose it when rings (Rotary Contour) or straight passes
(Rotary Parallel) cross the band at a bad angle.

**Picks:** one or more edge chains on the Geometry tab: the edges of the
band. There is no Top Z or Bottom Z: the picked chains bound the band.
The picked chains read as one ordered set:

- Two chains machine one band between them.
- Three or more chains machine one band for each adjacent pair. A shared
  boundary chain is cut once, not twice.
- A single helical chain machines the full revolution: its second edge is
  the next lap of the same chain.
- A chain that runs against its pair is walked backwards, and the notes
  say so. You do not have to reverse a pick.

Rotary Flow refuses a guide set where any two guide chains meet or cross,
not only adjacent ones. The refusal names the two guides and the crossing
point.

**Rotation axis.** The axis is stated, not only fitted: the operation's
own axis, else the machine's rotary axis through the work offset. With
neither, the axis is fitted to the model as for Rotary Contour.

A stated axis does not need a shape of revolution. A miter-cut cylinder (one
end square, the other cut at an angle), a screw rotor, an oval or lobed part
and a D-flat take the stated line, whether it is the operation's own axis or
the machine's rotary line. The judge reads the stated line itself and never a
refit. When a trusted fit of the part lies on the same line, the stated line
is accepted. When a trusted fit lies on a different line, the operation is
refused with words that name the part's own fitted axis and ask you to align
the part, and the stated line is never silently overridden. A part with no
trusted revolution (a freeform) takes the first stated line. On a part that
is a revolution with a few end features, such as the angled end plane, the
gate tolerates the minority of faces that disagree. The ball reaches the
valleys of a lobed part, and the swept-ball check still proves every emitted
move against every facet. The other rotary kinds still refuse a part that is
not a shape of revolution.

**Keep the cut off the tool's tip.** At its tip a ball nose turns at
almost no surface speed, so it rubs instead of cutting. This row on the
Passes tab moves the cut off the tool's centre line, by one of two methods
that do the same job. Pick one in its drop-down; only that method's rows
show below it, with one line that says what it does on the machine:

- **Off** (the default): the tool stands over the axis and cuts on its
  centre line.
- **Tilt the tool**: the **Tool lead angle**, **Side tilt angle** and
  **Max tilt** rows. The tool leans off the radial by the angles; **Max
  tilt** is the cone the lean may open, and it limits nothing else. On a
  machine with two rotaries both move to hold the lean. On a machine with
  one rotary (a 4-axis table) the lead turns the tool about that rotary,
  leaning to the side each pass turns about the axis; a pass that runs
  along the axis, or that turns both ways (an S-curve guide), is refused at
  generate by name, and so is a side tilt, which tilts the tool toward the
  rotary axis. On a mill-turn whose one rotary is the spindle's C, the C
  stamp holds the live tool on its radial station, so any tilt is refused
  at generate by name. The tool takes the pass's leaned pose in the air,
  above the part, and plunges under it.
- **Shift the tool**: the **Lateral shift** row. The tool stays upright,
  on the radial, and the ball stands that far beside the axis, so its side
  cuts and not its tip: a positive value is the front (machine -Y, on an A
  axis about +X), a negative value the back. The heights stay the radial
  part. A shift needs a stated axis (the operation's own, or the machine's
  rotary); with a fitted axis it is refused, because a fitted axis has no
  front or back. A shift that is too large for the ball to reach the part
  is refused by name.

Changing the method in the drop-down changes no value: the old method stays
in the program until you set a value of the new one, and then it is set
aside. **Off** sets both methods to 0; while the page stays on the
operation, picking a method again brings its values back. A project that
states both a tilt and a shift (saved before they excluded each other, or
set through MCP) shows the choice as needing a fix, with both methods' rows
open, and generate refuses it: "Rotary Flow: lead/side tilt and shift both
set; pick one". Set one of them to 0, or pick the method to keep.

**The tool.** A ball-nose tool, a flat end mill or a bull-nose tool. The
last two follow the ball's flow passes: each point is moved out along the
tool axis until the real cutter rests on the part. On a flat face the tool
stands square to the flat, as the ball's pose does, and crosses it in one
move.

> A program with a flat end mill or a bull-nose tool **cannot post yet**.
> The check finds a gouge of the real cutter, but it does not measure the
> stock that the cutter leaves, so the post is refused. Use a ball-nose
> tool for a part that you want to cut.

With these two tools, the operation refuses by name:

- a stock to leave;
- a stepdown;
- a pass lead: "Rotary Flow with ...: a pass lead (its moves are
  planned and proved for a ball) is not proved for a flat or bull-nose tool
  yet - set the pass lead to none";
- a lead or lag angle;
- a lateral shift;
- the **Spiral** and **Spiral lap** link styles (use **Lift**).

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance radius | 25 above the stock top, read as a ball-center radius about the axis; it shows as a [cylinder](#height-cylinders-of-the-rotary-kinds) |
| Heights | Retract radius | off: links at the clearance radius |
| Passes | Rotation axis | follows the machine |
| Passes | Keep the cut off the tool's tip | Off: the ball stands over the axis |
| Passes | Stock to leave | 0: the ball rides the part |
| Passes | Stepdown (radial) | One pass: the whole depth in one level (see [Stepdown on Rotary Flow](#stepdown-on-rotary-flow)) |
| Passes | Max passes | No cap; shown once a stepdown is set |
| Passes | Stepover | Auto: by the scallop law; a stated value is the spacing at the outermost radius of the band |
| Passes | Link style | Lift |
| Passes | Lead / side tilt / max tilt (Tilt) | 0 / 0 / 90 |
| Passes | Lateral shift (Shift) | 0 |
| Passes | Cusp height | 0.05: the scallop budget between passes |
| Lead in / Lead out | Tangential lead | off: the radial plunge onto each pass and the radial lift off it; on, a radius in mm (2 when armed) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

### Stock to leave on the rotary ball kinds

**Stock to leave** on the Passes tab (mm, 0 by default) leaves material on
the part for a later pass. It is the same on Rotary Flow, Rotary Guided and
Rotary Parallel. The ball center stands that much further off the part,
along the surface normal: the operation plans a ball of radius `r + stock
to leave` on the part. The steep-end stops, the thin-end stops and the
swept-ball guards are calculated for that larger ball, so each move keeps
the allowance. The NC program still states the tip of the real ball.

- Use it to rough or semi-finish with a large ball, then finish with the
  same kind and a smaller ball at 0.
- Verify judges the program against the part grown by the allowance. The
  allowance is not reported as rest material. A ball that comes into the
  allowance is a gouge. The cusp between passes is measured for the real
  ball on the grown surface, so the scallop is the one the real ball
  leaves.
- The stepover limit is the real ball's. A stepover that is too large
  for the real ball at 0 is also refused with an allowance.
- 0 gives the same program as before, and the project file does not write
  the key.
- A negative value is refused when you apply it or open the file. A value
  so large that the grown ball has no finite size is refused when you
  generate.
- The Notes give the allowance.
- The clearance and retract radii are ball-center radii, so they do not
  change. On Rotary Parallel they are tip radii: the rapid moves and the
  links then stand the allowance further out.
- On Rotary Parallel, a stated radial band holds the cut: the passes stay
  between the stated Top R and Bottom R with the allowance. If a pass
  cannot stay in the band, the operation is refused and the move is
  named. On Rotary Guided the band is in ball-center radii, so the
  allowance does not change it.
- The next operation is judged against the declared stock, not the stock
  that the allowance pass left. This is safe, but the next operation can
  report a link or a holder in stock that is already removed.

### Stepdown on Rotary Flow

**Stepdown (radial)** on the Passes tab (mm, empty by default) roughs the
band in levels with the same flow pattern that finishes it. Every level
is the finishing pattern, held outside a cylinder about the rotation axis:

- The first level's cylinder is one stepdown inside the outer radius of
  the setup's stock. Each level after it holds one stepdown further in.
  The last level is the finishing pattern itself, at the operation's own
  **Stock to leave** (or on the part when that is 0).
- Where the part lies inside a level's cylinder, that level rides the
  cylinder. Where the part stands outside it, the level rides the part. So
  at every station no level cuts more than one stepdown below the level
  above it, measured radially. This holds in a groove too narrow for the
  upper levels as well as on the open diameter.
- Each level is checked against the part grown by the stock to leave, the
  same law as Stock to leave. Verify removes the stock move by move, so the
  shank and holder of each level are checked against the stock that the
  levels before it left.
- **Air is skipped.** A move whose whole tool stays outside the stock is
  not fed. A move that a level above already cut is not fed again either.
  With the **Lift** link style the pass is cut in spans that do cut. Between two spans the tool
  retracts to the link cylinder, indexes and plunges, as between two
  passes. A level that cuts nothing is dropped.
  - The stock is read around the axis, position by position: a stepped
    bar, or a bar that an earlier rough left a slot or a flat in, is read
    as itself, not as the cylinder around it. Each facet of the stock mesh
    counts at its outermost corner, because a round bar's mesh is a chord
    polygon and the real bar stands at the corners. So the flats of a box
    or hex blank count at their corners across their own width.
  - The test reads the whole tool along the move: the ball, the flutes,
    the shank and the holder (as the tool library states them; nothing
    above the holder). With a lead or a side tilt, the tool leans off the
    radial, and a move over a low step can still put the flutes or the
    shank into a high step beside it. Such a move is cut.
  - With no lead and no side tilt, a move is the level above's own when both its
    ball centres stand outside that level's cylinder. With a lead or a
    side tilt, the pose depends on the travel, so a move counts as the level
    above's own only when a level above made the very same move: the same
    tips and the same tool poses.
  - The stock mesh must be closed. If it is not, the stepdown reads the
    cylinder around it, and the Notes say so.
  - What the earlier milling operations of the same setup removed is air
    too: an indexed (3+2) rough, a rotary rough or a 3-axis one, with a
    solid end mill, bull nose or ball nose. The Notes say how many
    operations were read. Only what those tools surely cut counts, a few
    hundredths of a millimetre inside their paths. When in doubt, the
    move is cut.
  - A tool is read by its numbers (diameter, corner radius, flute
    length), not by a drawn cutter shape.
  - Hole cycles, turning, indexable cutters, suppressed operations,
    members of a pattern folder and paths with compensation in the control
    are not read. An operation that is not generated yet is not read
    either. A stepdown in a pattern folder reads no earlier operation.
  - Nothing is read when the program lets the control smooth or blend the
    path: **Smoothing** on in the post options of the active setup or of
    the stepdown's own setup (whatever the kind of the earlier operation);
    Fanuc with AI contour control; LinuxCNC with the G64 P path control
    (its default); Tormach PathPilot, Mach3, Mach4 and TinyG, whose
    headers always write G64; a post script file, or a post not named
    here, or an edited copy of a shipped post. Use LinuxCNC with the G61
    path control, or a post that writes no blending word, for the stepdown
    to read the earlier cuts.
  - A post or post options chosen only when you post (a script's
    `cam.post`, or `--cps` and `--post-option` on the command line) are
    checked then. If they blend the path and the stepdown read earlier
    cuts, the post is refused and names the stepdown. Select that post
    and those options for the setup and generate the stepdown again: it
    then cuts that air.
  - Nothing cut before a probe that sets a work offset is read: the probe
    moves the frame. A suppressed probe is not posted and moves nothing.
  - Tool length and wear offsets, and the smoothing the control applies by
    its own settings, are taken as set by the operator, as for every other
    operation. On a control that smooths by default (for example a Haas
    with G187 on by default, or a Fanuc whose AI contour control is set by
    a parameter), turn that off, or do not use a stepdown behind earlier
    operations.
  - Air deeper than the flutes of the ball can reach is not skipped.
  - When an earlier operation changes, moves in the program or is
    suppressed, or when the post, its options or **Smoothing** change, the
    stepdown becomes stale: generate it again.
  - If the earlier operations left nothing to cut, the stepdown is planned
    as if they had cut nothing, and the Notes say so.
- The link and clearance cylinders are raised, where needed, so that the
  ball clears the stock. The Notes say when they are.
- **Max passes** caps the number of levels. A stock that needs more levels
  is refused, never cut in fewer. It can only be set with a stepdown:
  turning the stepdown back to one pass clears it.
- The Notes give the stepdown, the levels and their cylinders, the moves
  skipped on each level, and any dropped level.
- Empty gives the same program as before, and the project file does not
  write the keys. Through MCP, set `stepdown` and `max_passes` in the
  `params` of `add_operation` or `edit_operation`.
- **With a spiral link style** each level is the whole spiral, held
  outside the level's cylinder, and the tool does not lift inside a level.
  The last level is the finishing spiral itself. Between two levels the
  tool leaves to the clearance cylinder, indexes and plunges at the plunge
  feed.
  - Air is skipped only before a level's first cut and after its last cut.
    Between them the tool stays down at the cutting feed, also where the
    level above already finished the ground. The Notes give how many moves
    of each level, and how many millimetres, feed with no stock left.
  - **Lift** skips that air, but it retracts and plunges at every gap. On a
    round bar in a round blank there is little or nothing to skip, and the
    spiral is the shorter program. On an oval or a flat in a round blank
    the deep levels cut only part of each turn, and the spiral feeds
    around the rest.
  - Every level turns the rotary axis the same way, so the axis angle
    keeps growing from level to level.
  - Where the spiral dives radially down a wall, as into a ring groove,
    each level dives deeper than the one above at the same place, and a
    deeper ball sweeps a wider angle. There the ball's side may meet more
    than one stepdown of stock, in a thin sliver along the wall, and its
    core a little more. On a 3 mm groove cut with a 2.5 mm ball at a 1 mm
    stepdown we measured up to 1.06 mm at the core and 2.56 mm at the side
    with **Spiral**, and 1.13 mm and 2.68 mm with **Spiral lap**. Each
    level that dives gives a warning: the operation shows **Review**, its
    page and the Issues list name the level, and the post is not held.
    The warning reads only the toolpath, not the stock beside the dive, so
    it is cautious: it can name a level whose side stays within one
    stepdown. Use **Lift** where that load matters: its passes do not dive.
- A stepdown needs the setup's stock. A
  stepdown that is not above 0, a Max passes below 1, or a Max passes with
  no stepdown is refused when you apply it or open the file.

**Limits of the stepdown.**

- The levels cut only the band. Stock beside a band that does not wrap the
  whole part stays at full height. A deep level's shank or holder can meet
  that wall. Verify then reports a shank or holder hit and blocks the post.
  Use a band that covers the stock, a longer flute, or rough the rest
  first.
- The stepdown bounds the radial depth of each level. On a wall that
  slopes across the pass, the ball also cuts sideways, as on any finishing
  pass. The cutting load is not checked.
- A lead or side tilt that the finishing pass cannot prove is refused on every
  level, by name.

**Link style.** **Lift**, the default, retracts every pass onto the link
cylinder and steps over. **Spiral** keeps the tool in the cut. On a full
band, where both edges are closed loops that meet within the stepover,
the band is one continuous spiral: it enters on the first edge, turns one
way only, advances one stepover each revolution, and leaves on the second
edge. There is no seam, no link move and no wrap the long way round, so no
sliver is left uncut at a seam. On an open pair, **Spiral** ramps across
the band surface by one stepover each lap; where the surface cannot prove
that crossing safe, the **Lift** hop stands there. **Spiral lap** keeps
that lap-and-ramp pattern, also on a full band. When the band turns on a C
axis whose travel is limited, both spiral styles are refused by name: they
have no retract link at which to unwind the C axis. Use **Lift** there, or
a machine whose C turns without limit.

**Tangential lead.** The Lead in / Lead out tab has the same lead as
Rotary Guided. With the lead on, the tool no longer plunges straight down
onto the start of each pass, or lifts straight off its end, where those
marks would stay on the finished band. It enters along a half circle of
the stated radius that meets the pass moving along it, and leaves along
the mirrored half circle. The circle lies in the plane of the pass and the
radial from the axis, and the tool holds its pose through it: the rotary
does not turn during a lead. With a lead or lag angle, or a lateral shift,
the lead holds that pose too. A lead is used wherever the tool lifts: onto
the first pass, between passes with the **Lift** link, between bands, and
off the last pass. A **Spiral** link that stays in the cut takes no lead:
the spiral gets one lead-in onto it and one lead-out off it. Where a
**Spiral** link falls back to the **Lift** hop, that hop takes the lead.
Each lead is checked before it is written, as Rotary Guided's are: it
must stay under the retract radius (or the clearance radius), and no part
of the tool - the ball, the flute, the shank and the holder, each at its
own diameter and with its own flat end - may touch the part anywhere along
the plunge or lift, the half circle, or the turn of a leaned tool in the
air. The leads are checked against the model, not the stock.
A lead that fails is left out: that pass keeps its
plunge or lift, and the notes name the pass (pass 3 of band 1) and the
reason. The last note counts the leads written. A radius that is not above
0 is refused by name. The lead cannot yet be combined with a **Stepdown**
or a **Stock to leave** above 0: each is refused by name ("the tangential
lead is not proved on a stepdown level", "... with a stock to leave"),
because a level's lead is not yet checked against the stock the level
above leaves, and a lead with an allowance is not yet proved end to end
through the operation. Turn the lead off for those passes.

**Common refusals:** "Rotary Flow needs at least one picked guide chain;
got 0 - pick one helical edge for a full revolution, or the two edges that
bound the band"; "Rotary Flow: the bands between chains ... advance in
opposite directions - pick the guide chains in band order along the
surface";
"Rotary Flow reads its clearance height as a ball-center radius about the
stated ... - raise it"; "Rotary Flow needs a ball-nose, flat end mill or
bull-nose tool, ..."; "Rotary Flow with a flat end mill: ... is not proved
for a flat or bull-nose tool yet - ...";
"Rotary Flow: move N turns the tool from ... to ... on a path the
controller's letters do not follow (B wraps through 180 degrees) - turn the
part about X, or use a ball-nose tool" (a flat or bull-nose tool on a part
turned about Y, where a turn of the tool would wrap `B` through 180
degrees);
"Rotary Flow: a stepdown needs the setup's stock ..."; "Rotary Flow: ...
needs N levels, but max passes is M - raise max passes or the stepdown"; "max_passes caps
the stepdown's levels - set stepdown, or clear max_passes"; "Rotary Flow: a
stepdown level cannot hold the spiral outside its floor here - the curve
crosses the rotation axis; use the Lift link style, or leave the stepdown
empty".

## Rotary Guided

<!-- catalog:examples:start -->
**Example cases**

- [multiaxis/guided](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/guided)
<!-- catalog:examples:end -->

{{ <icon name="op-rotary-guided" /> }} ![View of passes that run the length of a turned bar, each bent like the picked guide edge that steers it.](../../../operation-paths.svg#RotaryGuided)

**For:** finishing a twisted or fluted part on a continuous 4-axis
rotary, such as a twist drill blank, a twisted bar or a screw whose lead
changes, with passes that run the length of the part. Each pass follows
the twist of the picked guides, so the tool cuts along the flutes, not
across them. Choose it when Rotary Parallel's straight passes cross the
twist at a bad angle, or when the twist changes hand along the part.

**Picks:** one or more edge chains on the Geometry tab: the guides. A
guide is an edge that runs along the part, one way along the axis, in
the direction that the passes go: a flute edge, a crease or a seam
along the bar. Do not pick an end loop or a rim that goes round the
part. Rotary Flow takes those as the sides of its band, but a guide
cannot be one: it turns back along the axis, and Rotary Guided refuses
it by name. The first line of the Geometry tab's Selection group says
this, and its hover tip gives the full rule.

Chains that share an end join into one guide, and the Geometry tab names
them **Guide 1**, **Guide 2**, and so on: Ctrl+click (Cmd+click on
macOS) adds the next piece of a seam. A face or a point is refused. A
tangent seam of a STEP model (where a fillet meets a wall) can be
picked only when the model has its B-rep face table. If the seam does
not light up, import the model again.

**The guides steer; they do not bound.** Unlike Rotary Flow, the guides
do not mark the edges of the area. The passes cover the whole part all
the way round and from end to end along the axis. Between two guides the
twist of each pass blends from one guide to the next. To machine only
part of the length, state an **Axial window**.

- Every pass runs one way along the axis and cuts climb (or
  conventional) the same way. Between passes the tool lifts to the
  retract radius (or the clearance radius) and returns to the start
  side.
- Where the twist changes hand, the passes follow it and the A axis
  reverses there; the notes say at which station.
- A guide that turns back along the axis (an end loop, for example) is
  refused by name: a pass cannot follow it end to end. A guide shorter
  than one ball diameter along the axis (a square end rim spans nothing
  along it) is refused too. Both refusals say what to pick instead.

**Rotation axis.** As for Rotary Flow: the operation's own stated axis,
else the machine's rotary axis through the work offset, else the axis
fitted to the model. A **Lateral shift** needs a stated axis.

**Keep the cut off the tool's tip.** The same row as on [Rotary
Flow](#rotary-flow), with **Tilt the tool** held off: this kind has no tool
tilt yet, and a lead or side tilt stated by a project is refused at
generate (the choice then reads Tilt, with its rows open so they can be set
to 0). **Shift the tool** opens **Lateral shift**.

**Do not touch.** On the Geometry tab, under **Boundary**, choose **Pick
protected**, pick the faces or edge chains the tool must stay away from
(a finished face, a datum face, the held end), choose **Done**, set
**Clearance** and **Apply**. A pass that would bring the ball, the flutes
or the shank nearer to a protected item than the clearance stops before
it, lifts to the retract radius, and starts again after it. The notes
name each protected item and how many stretches stopped at it. The link
over the item is checked too: if the retract radius is so low that the
lift, the move across or the plunge comes nearer than the clearance, the
operation is refused with "raise the retract"; raise **Retract** (and
**Clearance**) or lower the clearance. Every move is then checked against the protected items with the whole tool, holder
included; a move that is still too near is refused by name and cannot
post. The rotation axis and the guides still read the whole model. With a
**Stock to leave**, the tool stays the clearance plus the stock to leave
away from a protected item, as on the other kinds. Rotary Parallel works
the same way.

| Tab | Setting | Default |
|---|---|---|
| Heights | Clearance radius | 25 above the stock top, read as a ball-center radius about the axis; it shows as a [cylinder](#height-cylinders-of-the-rotary-kinds) |
| Heights | Retract radius | off: links at the clearance radius |
| Passes | Rotation axis | follows the machine |
| Passes | Keep the cut off the tool's tip | Off; Shift the tool opens **Lateral shift** (0). Tilt the tool cannot be picked: no tool tilt on this kind yet |
| Passes | Stock to leave | 0: the ball rides the part (as on [Rotary Flow](#stock-to-leave-on-the-rotary-ball-kinds)) |
| Passes | Stepdown (radial) | One pass: the whole depth in one level (see [Stepdown on Rotary Guided](#stepdown-on-rotary-guided)) |
| Passes | Max passes | No cap; shown once a stepdown is set |
| Passes | Stepover | Auto: by the scallop law; a stated value is the largest distance between neighbouring passes' ball centres, at every station (the passes are spaced unevenly) |
| Passes | Cusp height | 0.05: the scallop budget between passes |
| Passes | Axial window | off: the whole part along the axis; from and to in mm along the axis from the work offset origin |
| Lead in / Lead out | Tangential lead | off: the radial plunge onto each pass and the radial lift off it; on, a radius in mm (2 when armed) |
| Feeds | Feed / Plunge feed / Climb milling | 1200 / 300 / on |

**The tool.** A ball-nose tool, a flat end mill or a bull-nose tool. The
flat end mill and the bull nose follow the ball's passes, each point
moved out along its radial until the real cutter (its flat face, its rim
or its corner) rests on the part. Every move between two such points is
checked with the real cutter and cut in shorter pieces where it must be.
Where a pass crosses a flat with the rotary held, the pieces on one line
are joined again, so the pass stays one long move. A bull-nose tool whose
flute length is shorter than its corner radius is refused by name: the
check cannot read the corner of such a tool on a pass that turns.

> A program with a flat end mill or a bull-nose tool **cannot post
> yet**. The check finds a gouge of the real cutter, but it does not
> measure the stock that the cutter leaves, so the post is refused. Use a
> ball-nose tool for a part that you want to cut.

With a flat end mill or a bull-nose tool, the operation refuses by name:

- a lateral shift;
- a stock to leave;
- a stepdown or a max passes;
- the tangential lead;
- **Do not touch** items;
- stock that goes on past an end of the model, unless the axial window
  stops at least the tool diameter plus the tolerance short of that end;
- a lead or side tilt angle (refused for every tool on this kind).

The tool stands on the radial from the axis. Lead and side tilt are not
available on this kind yet; a project that states them is refused by
name, and the Passes tab then shows the two angles so you can set them
to 0.

**Tangential lead.** With the lead on, the tool no longer plunges
straight down onto the start of each pass, or lifts straight off its end,
where those marks would stay on the finished surface. It enters along a
half circle of the stated radius that meets the pass moving along it, and
leaves along the mirrored half circle. The circle lies in the plane of the
pass and the radial from the axis, so it rises off the part like the
plunge does, and the tool holds its pose through it: the rotary does not
turn during a lead. A lead is used wherever the tool lifts: onto the first
pass, between passes, where an air gap splits a pass, and off the last
pass.
Each lead is checked before it is written: it must stay under the retract
radius (or the clearance radius), and no part of the tool - the ball, the
flute, the shank and the holder, each at its own diameter and with its own
flat end, grown on every side by any stock to leave (its flat end too) -
may touch the part anywhere along
the plunge or lift, the half circle, or the turn of a leaned tool in the
air. The leads are checked against the model, not the stock: a
lead into a gap that is still stock feeds through it, as the plunge would. A lead that fails is left out: that pass keeps its
plunge or lift, and the notes name the pass and the reason. The last note
counts the leads written. A radius that is not above 0 is refused by name.

### Stepdown on Rotary Guided

**Stepdown (radial)** on the Passes tab (mm, empty by default) roughs the
part in levels with the same guided passes that finish it. The levels
follow the law of [Stepdown on Rotary Flow](#stepdown-on-rotary-flow):

- The first level holds the passes outside a cylinder one stepdown inside
  the outer radius of the setup's stock; each level after it holds them
  one stepdown further in. The last level is the finishing pass itself, at
  the operation's own **Stock to leave** (or on the part when that is 0).
  So no level cuts more than one stepdown below the level above it,
  measured radially.
- **Air is skipped.** A stretch of a pass outside the stock, or that the
  level above already cut, is not fed. Each pass is cut in the spans that
  cut stock. Between two spans the tool retracts along the radial to the
  link cylinder, indexes and plunges along the next radial, as between
  two passes. A level that cuts nothing is dropped, and the notes say so.
  This version reads the stock as the cylinder around the setup's stock,
  not the stock that earlier operations removed.
- Each level is checked against the part grown by the stock to leave, and
  the whole program again with the real ball against the part. Verify
  removes the stock move by move, so the shank and holder of each level
  are checked against the stock that the levels before it left.
- **Do not touch** works on every level as it does on the finishing pass:
  each level stops short of a protected item and goes on after it, and
  every link and every join between levels is checked against the items.
  A level that the protected items leave with nothing to cut is dropped,
  and the notes say so.
- The link and clearance cylinders are raised, where needed, so that the
  ball clears the stock. The Notes say when they are.
- **Max passes** caps the number of levels. A stock that needs more levels
  is refused, never cut in fewer. It can only be set with a stepdown:
  turning the stepdown back to one pass clears it.
- The Notes give the stepdown, the levels and their cylinders, and any
  dropped level.
- Empty gives the same program as before, and the project file does not
  write the keys. Through MCP, set `stepdown` and `max_passes` in the
  `params` of `add_operation` or `edit_operation`.
- A stepdown needs the setup's stock and a centre-cutting ball: each span
  is entered by a plunge along the radius, into the stock that the level
  above left. A **Lateral shift** works with a stepdown; lead and side tilt stay
  refused on this kind, with or without one.
- A stepdown with the **Tangential lead** on is refused by name. A lead is
  checked against the part, not against the stock that the levels above
  left, and its arc runs past the span start: past the part's end, that is
  stock that no level has cut. Turn the lead off for the roughing levels;
  the finishing pass without a stepdown can keep it. A stepdown that is not above
  0, a Max passes below 1, or a Max passes with no stepdown is refused when
  you apply it or open the file.

**Common refusals:** "Rotary Guided machines picked edge chains - pick
them in the Geometry section, ..."; "Rotary Guided needs a ball-nose,
flat end mill or bull-nose tool, ..."; "Rotary Guided with a bull-nose tool
(...) whose flute length ... is shorter than its corner radius ... - use a
bull nose whose flute reaches its whole corner, ..."; "Rotary Guided with a flat end mill: a
stock to leave ... is not proved for a flat or bull-nose tool yet - ...";
"Rotary Guided:
guide chain N turns back along the axis at point ... - a pass cannot
follow it end to end; pick an edge that runs along the part in the pass
direction, not an end loop or rim"; "Rotary Guided: guide chain N spans
... mm along the axis, less than one ball diameter ... - pick a longer
guide: an edge that runs along the part in the pass direction, not an
end loop or rim"; "Rotary Guided: guide chains N and M
disagree at axial station ... - pick guides that follow one flute, or
guides at different stations"; "Rotary Guided: the ball would cross the
rotation axis at axial station ... - use a smaller ball"; "Rotary Guided:
a lateral shift needs a stated rotation axis ..."; "Rotary Guided: a
stepdown needs the setup's stock ..."; "Rotary Guided: a stepdown enters
each span with a plunge along the radius ... this ball is not centre
cutting ..."; "Rotary Guided: a stepdown proves each level against the stock the
levels above left only along the plunge's radial ... turn the tangential
lead off, or leave the stepdown empty"; "Rotary Guided: ... needs N levels, but max passes is M -
raise max passes or the stepdown"; "max_passes caps the stepdown's levels
- set stepdown, or clear max_passes". On a machine with a
limited rotary travel, a pass that turns past the travel is refused, and
the post is blocked by name.

## Multi-Axis Rough

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-rough" /> }} ![View of roughing levels with tool axes that lean near walls.](../../../operation-paths.svg#MultiAxisRough)

**For:** the 3D Pocket's level-by-level roughing, move for move, with the
spindle posed where a wall or corner needs it and vertical where a floor
does not ask. Choose it over 3D Pocket when the shank or holder would
reach a deep wall at a vertical pose.

**Picks:** none; it roughs around the whole model. Like a whole-model
[3D Pocket](@/guide/operations/operations-3d.md#3d-pocket), it clears
out to the stock outline, including stock far from the silhouette, and
extends across open notch mouths without leaving a tool-radius ridge.
Other parts remain protected by the same checks.

| Tab | Setting | Default |
|---|---|---|
| Heights | Stepdown | 5 |
| Passes | Stepover / Stock to leave | 3 / 0 |
| Passes | Strategy | Auto (Zigzag, Waterline, Adaptive, Offset rings) |
| Passes | Lead / side tilt / max tilt | 0 / 0 / 90 |
| Passes | Avoid shank collisions | off |
| Passes | Tolerance | 0.05 (the verify budget) |
| Lead in / Lead out | Entry | Plunge |

Its refusals are the 3D Pocket's, plus the pose checks above.

## Multi-Axis Deburr

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-multiaxis-deburr" /> }} ![Section of a chamfer tool tilted onto an edge break, with one flank on the chamfer plane.](../../../operation-paths.svg#MultiAxisDeburr)

**For:** the [Deburr](@/guide/operations/operations-3d.md#deburr) edge
break with the tool axis tilted onto each break. One flank of the cone
lies on the chamfer plane, so edges that a vertical cone cannot reach get
the same break.

**Picks:** none; like the Deburr it finds the exposed edges of the model,
with the same edge filters and break size. The stock must be the source
model itself. The setup can hold other parts. Each move is checked against
them at its own tilt, and also while the tilt changes. The tool does not
steer around another part: a path that enters one is still made, but
verify marks it and the post refuses it. The same check runs again at the
post, so a part that you add or move later is also found.

A closed edge loop that turns toward the tool, such as the mouth of a
window or the rim of a pocket, is cut all the way round in one piece. At
each corner the tool turns where the tip lines of the two edges meet (the
mitre), not at the vertex, so the corner and both ends of each straight
edge get the break.

**Tool:** a chamfer mill. Another tool kind is refused ("Multi-Axis Deburr
lays a cone flank on the break - it needs a chamfer mill, ...").

| Tab | Setting | Default |
|---|---|---|
| Geometry | Break width | 0.5 |
| Geometry | Minimum edge angle | 40 |
| Geometry | Unreachable edges | Skip with note (or Refuse) |
| Passes | Axis mode | 5-axis tilt (or 4-axis rotary, A about X) |
| Passes | Lead / lag / max tilt | 0 / 0 / 30 |
| Passes | Shank and holder guard | Always on |

The tilt cap, the lead and the lag are each limited to 0 to 85 degrees,
and 0 is allowed. A value outside the range is refused by field name,
range and value, for example "max_tilt_deg must be from 0 to 85 degrees
(got 86)". A lean, the difference between lead and lag, above the tilt cap
is refused with the three values. MCP `list_operation_types` states the
range of the three fields.

**Reach.** Here the max tilt is measured from the natural pose of the
edge, and lead minus lag must stay inside it. An edge with no clear pose
inside the max tilt is out of reach: **Skip with note** leaves it and
breaks the others, **Refuse** stops the operation. The cone, shank and
holder are checked against the part on every pose. When edges are exposed
but no pose reaches any of them, the operation is refused with "no pose
reaches the picked edges" (or the exposed edges inside the programmed
window). The message gives the max tilt, the number of segments outside it
and the number blocked by the shank, holder or cone, each with its first
place. Raise **Max tilt**, use Axis5, use a tool that reaches further from
its holder, or break those edges in another setup.
