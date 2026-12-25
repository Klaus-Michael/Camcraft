+++
title = "3D milling operations"
description = "One section per 3D milling kind: what it is for, its key settings and defaults, what it picks, and the refusals you are most likely to meet."
weight = 2
aliases = ["guide/operations-3d/"]
+++

This page is the reference for the kinds in the **Milling 3D** group of
the [operations](@/guide/operations/_index.md) ribbon: 3D Pocket, 3D Finish and
Deburr. For the tabs themselves and what a click picks, see that page; for
what a refusal means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min).
The defaults below are what a freshly created operation starts with: feed
1200, plunge feed 300, climb milling on, clearance 25 above the stock top,
top at the model top, bottom at the model bottom, stepdown 5 and stepover
3. A retyped operation keeps the numbers it already had. A new 3D Pocket
created with a tool sizes its entry helix to 0.4 x the tool radius, rounded
to 0.01 mm and limited to the tool radius. Without a tool, the initial
helix radius is 1.

The three kinds work from the model itself: the
area they work in is the model's shadow seen from above, and the levels,
surfaces and edges come from the model's facets. Deburr can narrow its
edge set with picked chains, as described below. 3D Pocket and 3D Finish take
the Boundary settings on the Geometry tab (containment, offset, extra
boundaries) to work a smaller area; **3D Pocket** also supports **Do not
touch** protected faces and edges (keeping flutes, shank and holder
clear across every cut, entry, shell lift, rest pass and rapid link at the
configured **Clearance** plus **Stock to leave**, highlighted in the
viewport while selected). Deburr has no area to bound.

**Breaking file change:** Do not touch protection uses project format
version 73. Builds that read only version 72 or earlier refuse the newer
file instead of dropping the protection. Older projects load with empty
protection. Keep an older copy when you need an older build.

In a part-aligned milling setup, **3D Pocket**, **3D Adaptive** and
**3D Finish** read the model, heights and area controls in that setup's
frame. Picked source faces and Boundary controls are supported there.
This does not enable operation-plane tilt or other unverified kinds;
those still receive named refusals. See [Setups](@/guide/set-up/setups.md).

Every kind checks its tool: 3D Pocket cuts with a flat end mill, ball-nose
or bull-nose, 3D Finish with a ball-nose (or, in its Waterline pattern
only, a flat end mill or bull-nose), Deburr with a chamfer mill.
A wrong tool is refused by name ("'<tool>' is a <kind>; a <operation>
operation cuts with a ..."), and a document with no suitable tool is told
to add one to the tool library.

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## 3D Pocket

<!-- catalog:examples:start -->
**Example cases**

- [3d/rest](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/3d/rest)
- [3d/rough-finish](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/3d/rough-finish)
<!-- catalog:examples:end -->

{{ <icon name="op-pocket3d" /> }} ![View of roughing passes at successive levels around a 3D model.](../../../operation-paths.svg#Pocket3D)

**For:** roughing a 3D part level by level, from Top Z down to Bottom Z.
At each level the tool clears around the material that stands above it,
so the levels follow the model's shape rather than one flat floor. Choose
it over 2D Pocket when the part is a 3D shape, and leave stock for a
3D Finish to take.

**Picks:** none needed; it roughs around the whole model. Operations ahead
of it in the program count: it only cuts where their material is still
standing.

A whole-model roughing path clears out to the stock outline, including
stock far outside the model's silhouette. At an open-sided notch it runs
past the open edge so it does not leave a tool-radius ridge. Other parts
remain protected; a path that cuts one produces a warning and cannot post.
Picked and Boundary-controlled areas keep their stated limits. **3D
Adaptive** uses this same roughing path with its adaptive strategy.

| Tab | Setting | Default |
|---|---|---|
| Heights | Stepdown | 5 |
| Heights | Hop below clearance (Retract Z) | off: every link climbs to Clearance Z |
| Passes | Stepover | 3 |
| Passes | Stock to leave | 0 |
| Passes | Strategy | Auto (Zigzag, Waterline, Adaptive, Offset rings) |
| Passes | Pass starts at | Auto (Inside, Outside: read by Waterline, Offset rings, and Adaptive fallback levels) |
| Passes | Optimal load (% of D) | about 14.6 (used by Adaptive and Offset rings) |
| Passes | Method (Adaptive only) | Spiral (Trochoidal) |
| Passes | Offset shells | off |
| Passes | Rest roughing | off |
| Passes | Feed optimization | off |
| Lead in / Lead out | Entry | Helix, tool-sized radius (1 without a tool); Plunge, Ramp and Arc are also available |
| Lead in / Lead out | Between passes / Between levels | Keep down / Clearance plane |

Adaptive plans each level at a constant load; a level its planner refuses
is cut with Offset rings, and the path says so. Such a level starts its
rings where **Pass starts at** says (Inside or Outside); with Auto it keeps
the Offset rings order, and a path note names the side. Under Adaptive, **Method**
chooses Spiral or Trochoidal. Trochoidal clears each level with loops
that stay inside the area of that level. The loops enter by their own
bore helix and link over the retract plane, so the Entry and link
settings are not read on a trochoidal level. A level that the loops
cannot cut is cut by the Spiral plan, and the path names its Z. Offset
shells and Rest roughing keep Offset rings. **Offset shells** lets the
rings follow the model's surface between levels, so a steep wall is cut
like a waterline instead of a staircase. **Rest roughing** adds a closing
ladder at half the step for what the levels leave standing. **Feed
optimization** slows heavier bites below the programmed feed (never
above it).

**The widest stepover.** A wider stepover than the tip of the tool clears
leaves ridges between the rows of Zigzag and Auto, or a post in the middle of
the rings of Waterline. Thus the limit depends on the tip, and rings take half
the stepover of rows:

| Tool | Zigzag and Auto | Waterline |
|---|---|---|
| Square end mill | the diameter | half the diameter |
| Bull-nose | the flat (the diameter less two corner radii) or 0.6 of the diameter, the larger one | half of that |
| Ball nose | 0.6 of the diameter | 0.3 of the diameter |
| Indexable mill with a lead angle below 90 degrees | the flat at the tip: 48.4 mm for the 45-degree face mill, although its stated diameter is 60 mm | half the flat at the tip: 24.2 mm |

A ball nose, or a bull-nose with a large corner radius, leaves at its limit
ridges of at most a tenth of its diameter.

A wider stepover is refused by name ("stepover ... mm leaves bands the tool
cannot reach (at most ... mm for the ... strategy: ...)"). Rotary
Offset and Multi-Axis Rough have the same limits.

When **3D Adaptive** falls back to Offset rings, it raises an
**Adaptive fell back to Offset rings** warning counting one for each
fallback level (and area).
The operation page's status lists each fallback note under the warning:
the notes name each area and why the adaptive planner could not cut it. For example, an offset
shell keeps Offset rings because the adaptive plan's lifted returns are
proved on a plane. The fallback warning is advisory: **the post is not
held**, because the rings still undergo verification. A collision or
gouge warning still blocks posting. To change the plan, inspect the named
area and adjust its strategy or parameters, then regenerate.

**Links beside leftover stock.** Where an earlier operation left stock on a
wall (for example a stock to leave, or a tool too wide for a corner), a
link that goes down beside that wall does not rapid through it. It
rapids down to just above the leftover stock and goes on at the plunge
feed, on the same line. With a ball or bull-nose tool, the corner of the
tool counts as well: a rapid whose rounded corner would sweep through the
leftover stock beside the wall is fed in the same way. The path notes say
so, and Verify refuses by name a rapid through such stock that is still
left in a program.

**Common refusals:** "nothing to cut: the model fills the pocket at every
level"; "nothing left to cut - the operations ahead in the program already
machined this area"; "helix radius must be positive and at most the tool
radius"; "optimal load must be in (0, 50] % of the tool diameter";
"retract plane sits inside the material".

When space remains but the cutter cannot fit, the refusal names the tool
diameter and stock to leave. Use a smaller tool or reduce the allowance
only if the job permits it. This differs from a model that fills every
level, where there is no target to clear.

Before generating an upright 3D Pocket, CamCraft checks whether a wider
shank or holder would reach material at **Bottom of Part Z**. Contact is
also refused. The message names the tool and its shank or holder band:
raise Bottom of Part Z or use a longer-reaching tool. This conservative
depth check does not credit lateral room or material removed earlier,
so a deep job can refuse even where there appears to be side clearance.

3D Pocket takes a start point and an exit point. Each level descends on
its first ring at the point nearest the start point. Zigzag rows start
from their nearer end. The operation ends on its last ring at the point
nearest the exit point. An impossible pick is refused by name. Adaptive
and Rest roughing refuse the picks by name.

A round level under Adaptive takes the short spiral. Offset rounding noise
in the outline no longer gives a plan three times too long.

A rest operation (3D Pocket, Multi-Axis Rough, rest 2D Pocket or 2D
Adaptive) simulates the operations ahead in its background job. The GUI
and MCP calls stay responsive while the operation is staged.

When a pass restarts inside a level after a hop over Retract Z or Clearance Z
(for example, on the far side of an island), CamCraft checks whether an earlier
straight cutting move at or below that depth already passed over the restart
point to prove the full tool disc clear (arcs do not prove full-disc
clearance). If the full disc is not proved clear and **Entry** is not
**Plunge**, CamCraft tries these descents in order without crossing an earlier
move or plunging into solid: the operation's own **Entry** (**Helix**, **Ramp**
or **Arc**) from the cut plane above; a zig-zag ramp along the pass (note
`entry: a pass start inside the level has no room for the entry - ramp along the pass instead`);
or a straight plunge (note
`entry: a pass start inside the level has no room for the entry or a ramp - plunged there`).
When **Entry** is **Plunge** with a centre-cutting tool, or when the full disc
is proved clear, the restart plunges without a note.

If the tool has **Centre cutting (may plunge into solid)** turned off, a pass
restart inside a level also checks whether earlier cutting moves at or below
that depth cleared the tool's core (within half the tool radius, or a quarter
of the tool diameter, of the restart axis). When the core is still in solid,
CamCraft tries a **Helix** or a zig-zag ramp along the first cut and refuses
the operation by name if neither fits
(`entry refused: the tool is not centre-cutting - a pass start inside the level, and no helix or ramp fits onto Z <z>`).
When earlier cuts cleared the core, CamCraft still tries a clean **Helix** or
**Ramp** first; if neither fits, it does not refuse the operation and plunges
over the cleared core with the note
`entry: a pass start inside the level has no room for a helix or ramp - the tool is not centre-cutting, plunged over its cleared core`.

**Picked faces limit the clearing.** A 3D Pocket with a face selection
clears only the footprint of the picked faces, found as 3D Finish finds
them and cut to the machining region. A selection that cannot limit the
clearing is refused by name, not read as the whole model: no face, a wall
seen edge-on along the tool axis, picks on several models, or a footprint
outside the machining area. A 3D Pocket with no picks, or on the whole
entity, clears the whole model. A pocket open to the part edge is cut past
its open edge, as in 2D Pocket; a notch narrower than the tool is refused
by name.

**A tool that is not centre-cutting (a face mill).** CamCraft enters each
level, in this order: from the air, clear of the part, then a feed in
sideways; else a ramp; never a plunge into metal. A whole-model 3D Pocket
enters each level by a plunge in the air outside the stock for every such
tool, on Adaptive plans, and on Offset rings and Waterline started
**Outside**. **Stock to leave** widens that air band, so a level is still
entered from the air when stock is left. Inside a level, a pass restart
after a lift first goes down at the nearest end, within one tool diameter,
of an earlier straight cut, where the disc is already cleared, and feeds in
from there; where no such end is proved, the entry law above stands. A join
or restart link never crosses a feed already made at the level's depth.
The tool may also plunge where the program ahead (or the operation's own
rest leg, in its coarse pass) has cleared everything under its disc, so a
face mill finishing after a rough dives straight where the rough cleared
the stock, instead of ramping from the top.

On Offset rings and Waterline levels started **Outside**, a ring that the
air beside the stock reaches is entered from the side: the tool goes down
in the air beside the stock and leads in straight from the nearest stock
edge, in place of a ramp or a helix. The lead is only used where it is
proved clear against the whole stock outline and does not cross the
level's own cut; else the ring keeps the entry above. The rings of these
levels are posted as fitted arcs, not as many short lines.

With **Entry positions (pre-drilled)** on, each level of the plain ladder
plunges straight down a proved hole of a Drill ahead in the same setup;
see [Pre-drilled entry](@/guide/operations/operations-2d.md#pre-drilled-entry).

![CamCraft 3D pocket roughing waterline levels clearing stock above a curved dome surface](../../../images/guide/op-3d-pocket-roughing.png)

## 3D Finish

<!-- catalog:examples:start -->
**Example cases**

- [3d/rough-finish](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/3d/rough-finish)
<!-- catalog:examples:end -->

{{ <icon name="op-finish3d" /> }} ![View of parallel finishing passes following a curved surface.](../../../operation-paths.svg#Finish3D)

**For:** finishing 3D surfaces with a ball-nose, to a stated tolerance.
One kind carries every finishing pattern; choose the pattern by the
ground. Use it after a 3D Pocket has roughed the part.

**Picks:** none needed; the path covers the whole model. With Boundary
settings, the whole-model path is clipped to the area, and it leaves and
re-enters through the clearance plane.

**Do not touch** on **Geometry > Boundary > Boundaries** also protects
model faces or edge chains on 3D Finish. Choose **Pick protected**, pick
the items, choose **Done**, set **Clearance**, then **Apply**. CamCraft
restricts the finishing area so the full tool assembly (flutes, shank and
holder) stays clear from the cut depths up to the clearance plane.
Clearance adds to positive **Stock to leave**. The final check includes cuts,
entries, lifts and rapid links; an unsafe path is refused and cannot post.
Protected items stay highlighted while the operation is selected.

| Tab | Setting | Default |
|---|---|---|
| Heights | Top Z / Bottom Z | model top / model bottom: the first ring's plane and the last level's |
| Heights | Hop below clearance (Retract Z) | off |
| Passes | Pattern | Parallel |
| Passes | Cusp height | 0.05 |
| Passes | Chord tolerance | Auto: a quarter of cusp height |
| Passes | Stepover | Auto: from cusp height and tool by the scallop law |
| Passes | Minimum step | Auto |
| Passes | Ramp between lines / Ramp ring entries | off / off |
| Passes | Ramp angle (when ramping) | 45° |
| Passes | Steep stepover (Steep and shallow only) | Auto |
| Passes | Reference ball (Pencil only) | None: every concave corner |
| Feeds | Boundary pass first (Parallel only) | off |
| Feeds | Boundary feed (with the boundary pass) | Auto: the operation's feed |

**Boundary pass first** cuts one pass along the edge of the Parallel raster
before its lines, at the **Boundary feed**. Each line then starts in material
that the pass has already cut, so it takes only its stepover. The pass follows
the rectangle around the raster lines. It has these limits:

- It runs with the Parallel pattern only. Each other pattern is refused
  while the box is on.
- It needs a ball tool. A flat end mill or a bull-nose is refused while
  the box is on.
- The rectangle must be the edge of the area that the lines cut. A round
  or L-shaped area, or a direction that is turned away from the sides of
  the area, is refused: the pass would leave a part of the edge uncut. The
  message names the point that the pass does not reach.
- Start and exit points are refused while the box is on.
- Boundary settings, picked faces and **Do not touch** items clip the
  pass like each other move. The pass does not follow the edge that they
  make. If they cut into the raster, the operation is refused while the
  box is on: relax them, or turn the box off.

Turn the box off to generate the operation without the pass.

**Chord tolerance** limits the error when fitted lines and arcs follow the
model. It is separate from **Cusp height**, which controls the spacing of
passes. The row is hidden for Pencil, Corner and Geodesic, which do not use
this setting.

For patterns that add wall rings after the shallow passes, **Passes >
Steep flanks** defaults to **Waterlines**. Select **Leave uncut**
(`waterlines: false`) to skip the rings on flanks steeper than 45°.
The operation warns that the steep flanks remain uncut. Check the
remaining stock before the next operation. Generation refuses the
operation if there is no shallow cut. Waterline, Blend and Morph
require the rings.

**Fill openings** is **Off** by default: the path follows the model,
holes and all. Give it a width, and closed holes and pockets that a disk of
that width cannot enter are covered with a lid at their rim, so the passes
fly over them and their walls stay uncut. The lid follows the surrounding
surface across the opening, so the passes stay smooth over it. Where the
rim is too tall, too wide or has too few points for that fit, the opening
keeps a flat lid, and the path note says how many did. The gouge check
still uses the real model. Geodesic, Pencil and Corner cannot fill
openings and are refused by name; clear **Fill openings** or pick another
pattern.

With **Ramp ring entries** on, a ring ramp that cannot be made refuses the
operation; it is not replaced by a straight plunge, because nothing proves
that the plunge clears the remaining stock. The refusal names the height of
the refused ramp ("ramp entry at z ... refused"). Use a proved clear
approach or another finishing strategy.

**Gap link** (`gap_link`) chooses how 3D Finish crosses a gap between
surface runs. **Jump**, the default, keeps the retract hop. **Straight**
tries a feed link at the runs' tip heights and checks the swept ball
against the model. Where that line would cut the model, CamCraft keeps
the Jump link. Straight therefore does not guarantee a continuous feed
across every gap. This choice applies to the raster runs; geodesic rings
keep their hops. Older projects keep Jump.

With **Hop below clearance (Retract Z)** on, a link between two rings at
the same level travels at the retract height. CamCraft checks that link
against the model with the swept ball. If the link would touch the model,
it travels at the clearance height instead. Only the height of that link
changes. A link that clears the model keeps the retract height. The
descent to the next ring is checked from the height that the link uses.

With a ball-nose there is no stepdown: the levels drop by 2 x sqrt(tool
radius x Cusp height), so the cusp under the ball is about the Cusp
height (a little more at a coarse Cusp height).

**Flat end mill or bull-nose (Waterline only).** Pick the Waterline
pattern and state a **Stepdown**. Every level from Top to Bottom is cut as
whole loops around the part with straight moves, planned with the cutter's
own shape, so shallow ground between levels keeps step marks. The tool
rapids no lower than 1 mm over the top of the model and stock, and feeds
down and up from there. The levels are planned on the imported mesh and
checked against it, as the ball's are: a default STEP mesh can stand up to
0.005 mm inside the true surface, so a path clear of the mesh can be up to
that far into the CAD. Verify checks these cuts for gouges with the real
cutter and measures the stock they leave. Step marks between levels show
as a scallop note and do not hold the post, so a clean Waterline posts.
Stock in a corner tighter than the cutter is named ("... mm left near move
<n> where the flat or bull-nose cannot form the model") and holds the
post: use a tool whose radius fits the corner. Every other pattern refuses these
tools by name. Fill openings, ramped entries, straight gap
links, a stated chord tolerance, area controls, picked faces, 'Do not
touch' items and start or exit picks are refused by name for them too.

![CamCraft 3D parallel finishing passes flowing smoothly over a spherical dome with a ball-nose cutter](../../../images/guide/op-3d-finish-parallel.png)

The patterns, in the Pattern list's order:

- **Waterline:** level rings on the walls only.
- **Parallel**, **Parallel - multi**, **Scallop:** lines over the flat
  ground first (along one axis, both axes, or the diagonals), then the
  rings take the walls. **Ramp** is Parallel with the sloped entries
  always on.
- **Radial**, **Spiral**, **Morphed spiral:** chords through the centre,
  one curve winding in, or that curve spaced by the slope under it.
- **Contour**, **Project:** concentric loops of the model's outline, or the
  outline lifted onto the surface.
- **Steep and shallow:** the rings stay off shallow ground, and the walls
  take their own spacing (Steep stepover).
- **Blend:** the lines keep the flat ground and the rings every run on
  ground past 30 degrees, so the band up to 45 degrees is cut by both and
  the border's staircase is shaved away.
- **Flat:** the floors only.
- **Pencil**, **Corner:** along each concave corner, cleaning what a
  fatter reference ball (Pencil) or the operation's own ball (Corner)
  leaves there.
- **Geodesic:** rings that march out from the model's open edge along the
  surface. A closed solid has no open edge and is refused.
- **Morph:** the waterline rings plus a guide halfway between each pair
  of levels.
- **Flow:** lines along the surface's own grain; on ground with no grain
  they become the straight raster.

**Common refusals:** "3D Finish needs a ball-nose tool, '<tool>' is a
..."; "'<tool>' is a flat end mill: the Parallel pattern of 3D Finish cuts
with a ball-nose - pick the Waterline pattern and state its stepdown, or
use a ball-nose"; "3D Finish Waterline with the flat end mill '<tool>'
steps down by a stated amount - set the stepdown"; "3D finish tolerance ... mm reaches the scallop ceiling"; "no surface
reaches within one ball radius of the requested depths"; "... needs ...
levels (cap ...): refine the spacing or the tolerance"; "raster needs ...
lines at stepover ... (cap ...): widen the stepover or the tolerance";
"geodesic needs an open boundary to march from - this model is a closed
shell"; "flat-area finishing found no floor flatter than one tolerance
inside the programmed depths"; "pencil reference diameter ... does not
exceed the op's ball".

3D Finish takes a start point and an exit point. They choose the corner
of the Parallel raster where the cut starts and where its last pass ends.
A pick that the raster cannot keep is refused by name. A finish pass that
ends on a wall can retract: the check no longer reads that retract as a
rapid in the part.

## Deburr

<!-- catalog:examples:start -->
**Example cases**

- [2d/edge-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/edge-work)
<!-- catalog:examples:end -->

{{ <icon name="op-deburr" /> }} ![View of a toolpath following exposed edges of a 3D model.](../../../operation-paths.svg#Deburr)

**For:** breaking exposed edges of the model with a chamfer mill:
an open model's rim, or a convex crease where two faces meet. The cone
lies on the break. Choose it over 2D Chamfer for a light break on the
model's own edges at any height; choose 2D Chamfer for a chamfer of a
stated width and angle on picked edges.

**Picks:** edge chains select only the exposed edges on those chains.
With a whole model, or picks containing no edge chain, Deburr finds the
edges automatically. Face picks name the model; they do not limit the
ride to that face. Boundary settings are refused: there is no area to
bound. Sizing and pass count live on Geometry; there is no separate
Passes or Lead in / Lead out tab.

| Tab | Setting | Default |
|---|---|---|
| Geometry | Break mode | Constant width (or Constant depth) |
| Geometry | Break width | 0.5; shown in Constant width mode |
| Geometry | Break depth | 0.25; shown in Constant depth mode |
| Geometry | Break profile | Chamfer (Round is refused with the current chamfer mill) |
| Geometry | Number of passes | 1 (1 to 100) |
| Geometry | Minimum edge angle | 40 degrees for a new operation |
| Geometry | Skip round holes | off; optional minimum and maximum hole diameter |
| Geometry | Unreachable edges | Skip with note (or Refuse) |
| Heights | Window Top Z / Window Bottom Z | model top / model bottom |
| Feeds | Feed / Plunge feed | 1200 / 300 |

On **Geometry**, **Constant width** holds the chamfer's **chord width**
across the edge. **Constant depth** holds the perpendicular depth from
the original edge to the chamfer face. Neither is a direct tool-tip Z
offset: CamCraft finds the cone's contacts with both adjoining faces.
An open rim uses an orthogonal virtual second face. A face without a
valid cone contact is refused rather than assigned an approximate cut.

For example, a 0.5 mm chord on a 90-degree edge has a perpendicular
break depth of 0.25 mm. Set **Number of passes** to 2 to approach that
break in two equal size steps, from shallow to full size. Each pass
retracts to clearance before entering again. **Constant width** skips
wedges sharper than 30 degrees; **Constant depth** skips wedges flatter
than 150 degrees. The path notes report these skipped edges.

The **Window Top Z / Window Bottom Z** planes limit the tool tip, not
the edge itself. An edge running outside the window is clipped along its
own line. Every pass must fit: "a pass leaves the tip window" means widen
the window or use fewer passes. **Round** remains unavailable with a
sharp-cone chamfer mill: "a Round break profile needs a ball-tipped
cutter"; choose **Chamfer**.

**Breaking file change:** project format version 76 stores the new break
sizing. Loading a version 75 or earlier Deburr multiplies its old width
by sqrt(2), converting the old setback to chord width on a 90-degree
edge, and selects one Constant width Chamfer pass. For example, an old
0.5 mm width becomes about 0.7071 mm. Older builds cannot read the newer
project format; keep an older copy if needed and regenerate the Deburr
to check its actual face contacts before posting.

On Geometry, **Exclude the picked edges** adds picked edge chains to the
excluded list. Excluded edges stay sharp, including when they are also
picked for cutting. A missing excluded chain is refused by name.

The minimum edge angle removes shallow convex creases from the automatic
edge set. The hole filter leaves recognized round-hole rims inside the
stated diameter range. These two filters do not remove an explicitly
picked edge. Each skipped group gives a toolpath note. Older files with
no minimum angle keep zero degrees, so their automatic edge set stays
unchanged. A stored edge-chain selection now cuts only those edges and
must regenerate once.

**Unreachable edges** controls edges steeper than the cone can reach.
**Skip with note** leaves them and reports the skipped count. **Refuse**
stops generation, names the count and leaves no toolpath. Edges outside
the height window do not count. Read the notes before posting.

**Common refusals:** "Deburr rides its cone over the edge - it needs a
chamfer mill"; "the break reaches ... mm up the cone's flank; '<tool>' has
... mm of flute"; "deburr found no exposed edge inside the programmed
window"; "deburr clearance plane below the window top - the plunge would
start inside the cut".

Deburr takes a start point and an exit point. The chain nearest the start
point is cut first, from its nearest end. The chain nearest the exit point
is cut last. An impossible pick is refused by name. This includes a start
point and an exit point on one chain while other chains remain.

## On a reduced-fidelity model

A STEP model imported coarser than the importer promises is marked as
reduced fidelity. 3D Pocket and 3D Finish are still checked against it,
with their tolerances tightened by how much coarser it is: stricter, never
looser. When the excess uses up a whole tolerance (for 3D Finish, its own
Cusp height), the post refuses the operation: "model '...' was imported too
coarsely to verify; re-import with a larger STEP facet budget". Deburr's
checks do not read the excess yet, so it is refused on any reduced-
fidelity model: "... this kind of operation cannot be verified against it;
re-import with a larger STEP facet budget".
