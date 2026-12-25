+++
title = "2D milling operations"
description = "One section per 2D milling and hole kind: what it is for, its key settings and defaults, what it picks, and the refusals you are most likely to meet."
weight = 1
aliases = ["guide/operations-2d/"]
+++

This page is the reference for the kinds in the **Milling 2D** and
**Drilling** groups of the [operations](@/guide/operations/_index.md) ribbon
(see [Probing](@/guide/operations/operations-probing.md) for Probe). For
the tabs themselves and what a click picks, see that page; for what a
refusal means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min).
The defaults below are what a freshly created operation starts with: feed
1200, plunge feed 300, climb milling on, clearance 25 above the stock top,
top at the model top, bottom at the model bottom, stepdown 5, stepover 3
and, where a kind has one, a retract plane 10 above the stock top. A
retyped operation keeps the numbers it already had. Pocket, 2D Adaptive
and 2D Offset size their entry helix to 0.4 x the tool radius when created
with a tool.

Every kind checks its tool. Face, Contour, Pocket, Adaptive, Offset, Slot,
Trochoidal slot, Circular and Bore cut with a flat end mill or bull-nose;
a Slot with a **Floor radius** (a round-bottom slot) cuts with a ball end mill;
Trace and Engrave take any mill or a taper tool; V-Carve takes a chamfer
mill (V-bit) only; Slot Undercut takes a
T-slot, keyseat, dovetail or lollipop cutter only. A wrong tool is refused by
name ("'<tool>' is a <kind>; a <operation> operation cuts with a ..."),
and a document with no suitable tool is told to add one to the tool
library.

Use Ctrl+click to build a feature selection from multiple edges. CamCraft
accepts the first edge even when that edge alone cannot define a region;
**Generate** checks the completed selection. An armed Boundary row accepts
faces and edges regardless of the toolbar's pick mode. Its open boundary
can hold separate chains that keep the area between them. Crossing,
touching or ambiguous chains are refused; Contour still rides one open
boundary chain. Include and Exclude boundaries must remain closed. An
Include or Exclude boundary can also be a closed chain or a whole layer of
a placed DXF sketch. An open chain there is refused by name ("an include /
exclude boundary must close - its picks spell an open chain; use it as the
open boundary instead").

A boundary limits the path or is refused. On a clearing operation such as
2D Pocket, an Include that lies wholly inside the area already machined
"adds no area, so it limits nothing" and is refused by name when you
generate: to keep the cut inside that loop, set it as the **Boundary**
instead. A boundary that is seen edge-on along the operation's tool axis
bounds no area there, and it is refused when you set it. A toolpath saved
before this rule reads **Stale** once and generates again.

On **Geometry > Boundary > Tool**, **Inside boundary offset** moves the
picked edge or face loop before tool containment: a positive value grows
the area outward and a negative value shrinks it. **Outside boundary
offset** moves only the stock-side limit of an open boundary; the picked
edge stays put. For example, Outside boundary offset -2 mm pulls the air
passes 2 mm inward without moving the part-side edge. A closed area has
no outer side, so that setting has no effect there. Crossing or ambiguous
boundaries still refuse; correct the picks rather than adding an offset.

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## DXF profiles

A DXF profile belongs to a setup's stock; it is not a solid model. See
[Place a DXF profile](@/guide/set-up/setups.md#place-a-dxf-profile).
A 2D operation can name the profile as its source. **2D Contour, 2D
Chamfer, Trace, Engrave, Slot, Trochoidal slot, 2D Pocket, 2D Adaptive
and 2D Offset generate from picked chains or layers.** Other 2D kinds,
including Face, refuse by name and leave no toolpath.
2D Contour, 2D Chamfer, Trace and Engrave also generate from a whole
profile. Chamfer requires closed drawn chains: an open drawing gives no
material side. To chamfer an open edge of the part, pick that edge on the
model instead; an open model edge takes its side from the wall under it.
Contour, Trace and Engrave also support open chains with their own
restrictions.
A whole profile is refused as the source of 2D Pocket, Adaptive and
Offset. Pick the intended closed chains or a layer instead.
Slot and Trochoidal slot require one picked slot outline or centerline,
not the whole profile. One operation cuts one chain: make one operation
for each slot of a layer. A centerline can be straight or curved (lines
and tangent arcs, see Slot below). A closed chain is always read as a
slot outline, never as a centerline. Wire Contour, outside the milling group, supports
one picked closed chain subject to its wire and stock checks.
A profile has no model top or bottom: use stock or fixed height
references. Tilted 3+2 operations on profiles are refused.

For [2D Chamfer](#2d-chamfer), a drawn chain gives no permission to bevel
a kept part. The selection-wide overlap check uses the sampled regions,
with the curve and grid allowance described below. It is not an exact
intersection test for the original curves. Identical chains and nested
chains sharing a boundary are also refused. These checks apply before
generation at every tip offset and material side, including Auto.
Separate, strictly nested, edge-touching and point-touching sampled
regions remain eligible, subject to the side, tool and offset-clearance
checks below. Analytically nested curves closer than their sampling error
can have crossing sampled boundaries and be refused. Tiny grid aliases
can also turn a real touch into a coincident-boundary refusal; this is
not a guarantee that every true touch or nested curve will generate.

## Floor stock

On **Heights** in **Face**, **2D Contour** or **2D Pocket**, set **Floor
stock** to adjust the last cutting level. A positive value leaves material
above **Bottom Z** or **Cut Z**. A negative value cuts below that height
where the part, stock and fixture checks permit it. Zero keeps the usual
cutting levels. **Stock to leave** still sets the radial wall allowance.
CamCraft refuses a last level at or above the operation's **Top Z**.
For a nonzero **Face** allowance, turn on **Stage down to Cut Z** and set
**Top Z** and **Stepdown**. **Top Z** gives CamCraft an explicit limit for
the last cut. For a single-plane **Face** without **Top Z**, leave **Floor
stock** at zero.

Older projects and cut recipes with no saved **Floor stock** load with
zero. A library containing any nonzero allowance uses cut recipe version
2. An older CamCraft refuses the whole library while any recipe in it has
a nonzero allowance. A library with only zero allowances uses version 1.

## Face

<!-- catalog:examples:start -->
**Example cases**

- [2d/first-part](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/first-part)
- [2d/qa-q01-plate](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/qa-q01-plate)
- [probing/probe-face](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/probing/probe-face)
<!-- catalog:examples:end -->

{{ <icon name="op-face" /> }} ![Top view of parallel facing passes across the stock top.](../../../operation-paths.svg#Face)

**For:** removing the stock above the part, usually the first operation. A new
Face cuts from the stock top down to the top of the part, in steps.
On the **Geometry** tab the Start point and the Exit point groups each have a
**Pick** button: a click on the part or the stock writes the point, and the
generator snaps it to a corner of the face. The pick is armed on that tab
only.
Choose it over a pocket when the area to clear is the whole stock top, not
a region inside the part.

**Picks:** none needed. It faces the whole stock outline by default; picks
bound it to a smaller area.

When you pick a face, the heights key in the viewport shows a **Picked
face** row under **Cut**: the height of the face and the stock above it.
The row changes no height. If the pick gives no plane, the row says why and
what to pick instead. For example, an "open body" has a hole in its mesh:
repair the mesh, or pick a face of a closed body. In a narrow view the row
uses two lines, or shows only the height or the cause.

| Tab | Setting | Default |
|---|---|---|
| Heights | Cut Z | model top + 0 (stock top + 0 when no part is loaded) |
| Heights | Stage down to Cut Z (Top Z, Stepdown) | on: Top Z empty (from the stock top), Stepdown 0.5 mm |
| Heights | Floor stock | 0 |
| Passes | Stepover (Y spacing) | 3 |
| Passes | Holes | Lift over (or Cut across air, lift over islands; Cut straight through) |
| Passes | Pass starts at | Auto, not used: the rows run edge to edge, so there is no inside or outside order |

On **Passes**, turn on **Arc turns at row ends** to round the turns
between facing rows. With **Arc radius = half the row spacing**, the
turn is a semicircle where it fits. To set a smaller **Arc radius**,
clear that checkbox. Where there is room, CamCraft joins two quarter
arcs with a straight move outside the facing area.

**Do not touch** is on **Geometry > Boundary > Boundaries**. Choose
**Pick protected**, pick model faces or edge chains, then choose **Done**
and **Apply**. **Clearance** adds space around the full tool assembly
(flutes, shank and holder). Facing rows stop short of protected items when
every level keeps safe room; the material there stays unfaced. When a
protected item blocks one or more lower facing levels so the face would stop
above **Cut Z**, CamCraft refuses the operation by name
(`cannot face down to Cut Z <floor> clear of protected 'Do not touch' <names>: <n> lower facing level(s) have no safe room, so the face would stop at Z <reached> - set Cut Z to <reached>, use a smaller clearance, or remove the item`)
instead of stopping short with a note alone. When no level has safe facing
room, CamCraft refuses with
`cannot face clear of protected 'Do not touch' <names>: no safe facing room remains`.
Protected items stay highlighted while the operation is selected.

**The widest stepover.** A Face refuses a stepover wider than its tool
clears in one row: a rib would stand between two rows. An end mill clears
its diameter. A bull-nose clears its flat, the diameter less two corner
radii: a 10 mm bull-nose with a 1 mm corner radius takes at most 8 mm. An
indexable face mill clears its cutting diameter at the tip (DC) less two
nose radii, not the wider diameter at the top of its cut: a 45 degree mill
with DC 50 and a 0.8 mm nose takes at most 48.4 mm. A
new Face starts at 3 mm for each tool, so set a smaller stepover for a
2 mm end mill. A face that takes only one row reads no stepover.

**What the flat does not reach.** A bull-nose or a mill with a lead angle
leaves material above Cut Z where its flat does not reach: along a wall,
along the edges of a face wider than the flat that takes one row, and
beside a bridged hole. The operation then reads incomplete, and its note
gives the size: the width of a band, the height and the width of a corner
ridge, or the area beside the holes. A flat end mill leaves no such ridge.

**Common refusals:** "stepover ... mm leaves bands the tool cannot reach
(at most ... mm for this tool)";
"staged facing needs a positive stepdown";
"Top Z (first cut level) is below Cut Z"; "clearance plane not above the
first cut level"; "cannot face down to Cut Z ... clear of protected 'Do not touch' ...".

## 2D Contour

<!-- catalog:examples:start -->
**Example cases**

- [2d/contour-tabs](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/contour-tabs)
- [2d/qa-q01-plate](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/qa-q01-plate)
<!-- catalog:examples:end -->

{{ <icon name="op-contour" /> }} ![Top view of one offset profile followed around a wall.](../../../operation-paths.svg#Contour)

**For:** one wall, inside or outside, followed at a set of levels: profiles,
bosses and bores. Choose it over a pocket when only the wall needs cutting.

**Picks:** faces or closed edge chains for the wall; an open chain can be
added as an open boundary.

**The Contour page.** 2D Contour has a one-column page, not tabs. A status
band at the top gives one state word: **Never generated**, **Up to date**,
**Needs regenerate**, **Review**, **Post refused**, **Failed** or
**Blocked**. Below it, six fold groups hold the settings: **Tool and
cutting data**, **Geometry**, **Heights**, **Passes**, **Lead in / Lead
out** and **Accuracy and output**. A folded group shows a one-line summary
of its values, and a group with a problem shows a warning mark. Each height
row (**Clearance**, **Retract**, **Top**, **Bottom**) shows its result under
it as the Z in the setup's work offset; where no work offset Z can be
claimed (a turned, flipped or part-in-spindle WCS), it shows the world Z
and says why. **Generate**, **Apply** and **Close** are at the foot of the
page; **Rename**, **Clear toolpath** and **Delete operation** are in its
more menu.

**Finish in this operation** (Passes group) cuts a finish sequence after the
rough pass. Off, the operation has no finish record. On, it starts from a
**Finish allowance** (`A`) of 0.25 mm (the radial material the finishing
passes remove on top of **Stock to leave** `S`), **Finishing passes** (`N`)
1 (1 to 64), and **Spring passes** 0 (0 to 4).

- **Radial bands:** the rough band cuts at `S + A`, each finishing pass
  `i` (`1..=N`) cuts at `S + A * ((N - i) / N)` so the last finishing pass
  lands at `S`, and each spring pass repeats that final wall path at `S`.
  Final **Stock to leave** (`S`) remains on the wall and floor. For
  example, `S = 0` mm, `A = 0.30` mm, `N = 2` and `1` spring pass give
  the band allowances `0.30, 0.15, 0, 0` mm: the rough band leaves
  `0.30` mm, finishing pass 1 leaves `0.15` mm, finishing pass 2 cuts to
  `0` mm (`S`), and the spring pass repeats that `0` mm wall path. With
  `S = 0.10` mm and the same `A`, `N` and spring pass, every band is
  `0.10` mm larger (`0.40, 0.25, 0.10, 0.10`) and `0.10` mm of stock to
  leave remains; the finishing allowance `A` is the material between the
  rough band and `S`, not the final stock.
- **Finish feed:** **Override finish feed** (Tool and cutting data group)
  copies the current **Feed** into **Finish feed** when enabled, and then
  holds it independent of later **Feed** edits; clearing it makes the
  finishing and spring passes inherit **Feed** again. The override stays
  in the operation while the sequence is off.
- **Leads, retracts, and refusals:** every band reuses the operation's
  lead settings and retracts to the clearance plane between radial bands.
  Existing cutter compensation (G41/G42) restrictions apply, and if a later
  band cannot be cut cleanly, the operation is refused by name.
- **When to use a separate operation:** use a separate rough and finish
  operation when finishing needs a different tool or entry strategy, and
  use a separate **2D Pocket** finish pass for pocket area clearing rather
  than repeating an area-clearing path. Apply sends the values through the
  same undoable edit as MCP, and a bad value is refused by name.

For a placed DXF profile, each open sketch chain has a **Centerline**,
**Left** or **Right** choice under **Per-chain overrides**. Left and Right
put the tool center one cutter radius plus **Stock to leave** from the
chain. The first primitive in import order belonging to the chain defines
its direction. Direct entities precede expanded INSERTs; a block's own
items precede nested INSERTs. Mirroring is applied before this choice.
Mixed primitive directions have no single drawn direction, so check the
reported endpoints and preview. Left and Right use that direction after **Reverse**;
changing the operation's climb setting changes cutting direction, not the
chosen physical side. Centerline keeps the existing ride on the chain.
An explicit Left/Right choice takes precedence over the operation Side
setting for that chain. Closed sketch chains keep their Auto, Inside and
Outside choices.

Re-picking geometry or changing the source removes inherited Left/Right
choices for chains no longer selected; Undo restores the source and its
choices together. Old inactive Inside/Outside or Reverse rows have no
effect. An explicitly supplied Left/Right row must name a selected open
chain; otherwise it is refused by name, including after opening a project.
If the selected profile cannot be read, CamCraft keeps its choices and
reports the read error rather than silently clearing them.

MCP uses the same setting in `set_operation_geometry`: a `sketch_chain`
pick may carry `"side":"left"` or `"side":"right"`, with optional
`"reverse":true`. Omit `side`, or give `null`, for an open centerline.
For an open sketch chain, `list_features` returns `drawn_start` and
`drawn_end` in world coordinates. Choose Left/Right looking from
`drawn_start` toward `drawn_end`, then apply Reverse. Both fields are null
for a closed chain. The older `start` and `end` fields keep their canonical
order for existing clients and unchanged unset centerline travel; they do
not identify the drawing direction.
Inside/Outside on an open chain and Left/Right on a closed chain are
refused by chain name. These per-chain choices do not change the
**Boundaries** material-side controls or apply to 2D Chamfer.

A sided sketch chain that self-touches, retraces or has a folded offset
is refused by chain name. Its main ride, plunge, leads and lead extensions
must clear the selected closed walls and sided open walls at cutting depth
by cutter radius plus **Stock to leave**. The grazing allowance is the
smaller of 0.01 mm and half that offset; actual contact still refuses.
A lead that crosses another leg of that wall is refused even on stock-only
jobs. Closed-chain paths are checked against the sided open walls too,
including their source-top height when carried into the cut. A refusal
names the wall and the chain being cut, or says it is a group when several
closed loops are cut in one pass. Unset open centerlines are not walls
and keep their requested motion, but their final cuts must also clear a
sided wall in the same operation. Use a separate centerline operation for
an intentional crossing. With no sided open chain, existing behavior is
unchanged.
Unset centerlines also retain their existing refusal messages.
Tabs and source start/exit picks are also refused for that ride. Existing
open-chain control/wear compensation checks still apply; leads, depth
levels, entries and links keep their existing behavior. Inspect the
preview and generated path before posting.

These added wall checks use chord approximations, not exact curve distance.
CL arcs request 0.001 mm chord sagitta; DXF chain samples request
0.0001-0.0005 mm, depending on operation tolerance. Each sampler caps an
arc at 1024 segments. When those requested errors are achieved, actual
clearance can be about 0.0015 mm less than the sampled result, beyond the
grazing allowance. On a very large arc the sampler's limits can make its
chords less accurate. The check then requires more clearance, so this
limit still holds. A vertical (XZ or YZ) entry arc can be refused just
above the material, within twice its own chord error. If the chords of a
sided open chain are too far off to check its own ride, the chain is
refused by name. Split that curve into shorter arcs. A closed chain is not
refused for this alone, only when a sided cut comes near it.

Changing the imported geometry, layers or drawing order in a source
drawing makes an operation with a Left/Right chain out of date. This
includes chains you did not select, and changes that keep every chain ID.
Generate it again.

With **Do not touch**, the preview still shows the nominal ride. It reads
the protected items to match generation's decision; Generate checks the
cutting path that remains after protected areas clip it. In a setup with a
tilted work offset, the preview can show a ride that Generate refuses.

| Group | Setting | Default |
|---|---|---|
| Geometry | Side | Auto (Inside, Outside); Auto may resolve to Inside from the picked rings, and says so |
| Heights | Retract (between passes) | stock top + 10 |
| Heights | Stepdown | 5 |
| Heights | Floor stock | 0 |
| Passes | Stock to leave | 0 |
| Passes | Tab count / width / height | 0 / 5 / 1 |
| Lead in / Lead out | Lead in/out | Linear, length 8 (None, Arc, Tangential, Perpendicular) |
| Lead in / Lead out | Entry | Plunge, helix radius 1 |
| Accuracy and output | Tolerance | 0.01 |

A tab must not be taller than the cut. With tabs on, a tab height above
the cut depth (Top Z minus Bottom Z) is refused by name, for example "tab
height 14.7 mm is more than the cut depth 5 mm (top minus bottom)", so a
tab hop can never rise past the clearance plane.

**Tab positions.** By default the tabs are spread evenly round
each closed ring. To put each tab where the job needs it, state its
position as a model X/Y point: on MCP, `edit_operation` with
`"params": { "tab_count": 2, "picks": { "tabs": [[10, -20], [30, 5]] } }`
(the count must be the number of positions); the project file keeps them
under `picks.tabs`, and such a file is saved as version 104 so that an
older CamCraft refuses it rather than space the tabs evenly. The Contour
page shows only the tab count for now. Each position belongs to the closed ring nearest it -
pick on the wall or beside it, within one and a half tool diameters plus
the stock to leave of the cutter path - and one tab is centred there.
Every ring that the tab count would tab - each ring cut under the tab top,
on a whole-model contour the rings of every depth band - needs at least one
position: a ring without one could cut its part free, so the contour is
refused and the refusal's location marks that ring. Only a ring where no
tab fits stands whole under the tab top, as it does with the tab count. A refusal
names a tab by its number in the list. The tab keeps
the same law as a counted tab: its width plus the tool diameter is left
uncut under the tab top, wider where a corner or a lead needs it to keep
the width, never moved. A position the law cannot hold is refused by name
and nothing is cut: off every ring, two tabs that overlap or grow into one,
a tab longer than its ring, a ring not cut under the tab top, a tab another
cut cuts into. A start point beside stated positions, a tilted (3+2)
contour, a DXF sketch source, open runs and **Do not touch** items refuse
stated positions for now; picking them in the viewport and a list on the
Contour page come in the next slice.

**Side Auto on a picked ring** reads the part at the ring's own level. It
looks just under the top and just over the bottom of the picks' height
span and asks which side holds material. A blind-bore rim is therefore cut
from inside, even though the bore floor fills the part's outline from
above. If the two levels disagree, or material is on both sides, Auto
refuses by name: "Side Auto cannot tell which side of the picked ring holds
the material at Z ...: ... - set Side to Inside or Outside". Set Side
yourself then. If no level shows material either side (a sheet part), the
part's outline decides.

A picked ring whose chosen side stands in the part at every level is
refused too, instead of cutting only the top plane in air. For example,
Outside on a hole wall: the message names the ring, the part top and the
fix: "the picked ring at (x, y) meets its wall at no level below the part
top Z ...: the cutter Outside this ring stands in the part material - if
the ring bounds a hole, set Side to Inside; else check the tool
containment". A whole-model Contour is unchanged. Where a whole-model
Contour leaves stock standing between the sweeps of two outlines, a note
names the place and the height ("whole-model contour: stock stays near (x,
y) between the sweeps of two outlines, up to Top Z ... - the contour does
not clear it, and a thin wall there can break off"). The toolpath is the
same; clear that stock with a pocket, or check that the wall can stand.

An open run picked on a part cuts on its air side, offset by the tool
radius plus stock to leave. For a run picked on the stock instead,
**Side** chooses the offset: Inside goes toward the stock and Outside
goes away from it. Auto goes away from the part; it needs a part whose
side is clear at every level. An ambiguous side is refused. Inspect the
generated path before posting.
CamCraft refuses an open run whose air side changes or whose offset cuts
the kept part. A part-source run with no part material beside it keeps a
centreline ride and the path notes say so.

On **Passes**, turn on **Arc turns at corners** to round corners that
turn toward air. Corners that turn toward the part stay sharp, and the
path notes identify them. **Arc radius = tool radius** is the automatic
setting. Clear it to enter an **Arc radius**.

An inside **Ramp** entry descends along the lead and ring at the entry
angle. An unset entry angle means 3 degrees, independently of the link
angle. If there is too little room for that ramp, the path reports its
substitution and uses the plunge feed. Read the generated entry notes.

On an outside contour, **Ramp** also descends along the lead-in and ring
onto each level. **Helix** uses the same ramp, not a helical orbit; a path
note explains the substitution once. The default **Plunge** is unchanged.
Where tabs stand at the level, or the lead-in and ring are too short for
the ramp angle, the path instead uses a grazing dive at the lead-in and
names the reason. Inspect these notes and the generated descent. This does
not promise a ramp between every ring at the same depth.

An **Arc** entry on an outside contour goes down beside the wall, on an
arc that ends in the direction of the first cut. The rapid stops at the
**Plunge height** above the stock top (2 mm by default), as for the other
entries. The tool then moves down to the start of the arc at the plunge
feed. The full arc runs at the cutting feed, its steep first part
included. To make the arc slower, set **Entry feeds > Ramp / helix / arc
feed**.

A ramp over a curved or arc lead-in stays inside the lead-in air when the
drop fits there, and runs on the ring only when the lead-in is empty or too
short. Arc legs of the ramp are written as helical arcs at the operation
tolerance, not as many short straight chords; the ramp angle holds on
both. This replaces the earlier ramp that ran on to the wall.

With control or wear compensation (**In control (G41/G42)** or
**Wear (G41/G42)** under **Accuracy and output > Cutter compensation >
Compensation**), Ramp and Helix entries (**Entry > Type**) or level
transitions (**Linking > Level to level**) are refused by name
(`<control|wear> compensation does not ride a <Ramp|Helix> <entry|level transition> - its descent runs on the lead-in and the ring before G41/G42 engages, so the register does not apply to it; pick the Plunge or Arc <entry|level transition>, or Computer compensation`).
Because the ramp descends along the lead-in and the ring before G41/G42
engages, the control's cutter-radius or wear register does not apply to that
descent and could cut into the finished wall. Use a **Plunge** or **Arc**
entry and transition, or switch to **In computer** compensation; do not
remove the compensation check to obtain a path.

**Control and wear compensation on an open contour.** **In control** and
**Wear** also work on an open contour whose material side is known: a
sketch chain set to Left or Right, an open boundary with Inside or Outside
containment, and an open edge run picked on a part with material beside
it. An open centreline has no wall to offset against and stays refused by
name: an unset sketch chain, an open boundary on its centreline
(containment On), or a run with no part material beside it. Choose **In
computer** for those. G41/G42 engages on the way in and G40 cancels on the
way out, so the leads need room: a Perpendicular or Linear lead at least
the tool radius long, or, with an Arc or Tangential lead, a **Before
lead-in** and **After lead-out** extension (**Lead in / Lead out >
Extensions**) of
at least the tool radius each. A Linear lead extends past the open ends in
air, so a narrow open slot can still enter and leave on parallel lanes.
Tabs, corner blends, **Overlap past the start**, keep-down links, Ramp and
Helix entries and tilted (3+2) setups stay refused under control or wear
compensation, as do a trim by **Do not touch** and an inside corner or arc
too tight for the cutter in control mode.

<div class="guide-pair">

![2D contour toolpath without lead-in plunging directly onto the workpiece corner](../../../images/guide/op-2d-lead-before.png)
*Before: Lead set to None plunges directly onto the contour.*

![2D contour toolpath with six millimeter arc lead-in curving tangentially into the wall](../../../images/guide/op-2d-lead-after.png)
*After: Arc lead-in enters tangentially from clear stock.*

</div>

**Common refusals:** "the bore is narrower than the tool - switch Side to
Outside or pick a smaller tool"; "cannot cut the gap at (x, y): it is
narrower than the tool's ... diameter"; "a Contour's open boundary must be
an open chain"; "<control|wear> compensation does not ride a <Ramp|Helix> <entry|level transition>".

2D Contour takes **Do not touch** faces and edges (Geometry group,
**Boundaries**). The full tool stays clear of them on cuts, leads, links
and plunges. A cut that cannot stay clear is refused by name.

**Finish sequence.** With **Finish in this operation** on (Passes group) the
Contour cuts a finish sequence on picked closed rings, on picked open runs
and on whole-model and stock sources. The rough band cuts at stock to
leave plus the **Finish allowance**. The finishing passes then step down
in equal parts to stock to leave, and each spring pass cuts at stock to
leave. The floor stays at stock to leave in every band. The rough band
cuts at **Feed**; the finishing and spring bands cut at **Finish feed**,
or at Feed when no override is set, and the lead feeds follow the feed of
their band. Each band is planned afresh with its own leads and depth
levels, and the tool rises to the clearance plane between bands. One
radial band is cut completely, with every ring, run and depth level of it,
before the next band starts. A band that cannot be cut refuses the
operation by name, with the band and its distance from the wall, for
example `rough band 1 of 2 at 6.0000 mm from the wall`.

One pick list can hold closed rings together with open runs. Each radial
band then cuts its rings first and its runs after them, and the tool rises
to the clearance plane between the two. Tabs, **Do not touch** items,
Control or Wear compensation, a 3+2 tilt and a DXF sketch source are
refused with the sequence, by name, and not cut as a single pass.

**Start point on an open run.** A start point that you pick on an open run
of the part or of the stock is taken at the end of the run where the cut
starts. The point is a point of the run, not of the tool path. A pick on
the other end, along the run, or on a start that two ends could own is
refused by name, and the refusal names the end to pick.

**Unreadable parts refuse.** A Contour no longer reports a cut, or "the
part is solid below it", when a depth section of the part cannot be read.
Whole-model, part, avoid and picked paths refuse by name that the section
cannot be read (for example an open or non-manifold shell). An exterior
outline that normalises to nothing is no longer read as clear. Repair or
re-import the model, then generate again.

**Non-centre-cutting tools.** A tool that is not centre-cutting dives at a
lead-in, or from level to level, only where its whole disc is clear of the
declared setup stock. CamCraft proves this against a conservative cover of
the stock, grown by the stock mesh error (a round bar includes the true
round between the mesh chords). Without declared stock, or where the
disc overlaps the cover, the dive is refused by name, and so is a stock
whose mesh fidelity is unknown.

**Feed start height.** The **Feed start** group on the Lead in / Lead out
tab, where a plunge changes from rapid to feed, is read by 2D Contour and
2D Pocket only. Any other operation kind refuses a stated height by name
(`only 2D Contour and 2D Pocket read the feed-start height - set it to
Auto for this operation`). **Auto** stays accepted on every kind. A project
saved by an earlier release with a stated height on another kind opens
with the height read as Auto and a load note that names the operation.

## 2D Pocket

<!-- catalog:examples:start -->
**Example cases**

- [2d/adaptive-pocket](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/adaptive-pocket)
- [2d/first-part](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/first-part)
- [2d/qa-q01-plate](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/qa-q01-plate)
- [multiaxis/indexed](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/multiaxis/indexed)
<!-- catalog:examples:end -->

{{ <icon name="op-pocket" /> }} ![Top view of passes clearing the inside of a pocket.](../../../operation-paths.svg#Pocket)

**For:** clearing the inside of a closed area down to a floor, with islands
left standing. **Detect pockets / slots** on the Model page finds pockets
and creates one per row.

**Picks:** a floor face or a closed edge chain; an open chain is refused
for an include or exclude boundary.

On a DXF profile, pick closed chains or a layer of the profile. A chain
inside another picked chain of the same profile is an island. Chains of
different profiles never make islands in each other. A picked loop of one
profile that lies around an island of another profile clears that island
too. Open chains and partly overlapping chains are refused by name when
you pick them. A pocket on DXF chains takes no tilt. Clear the tilt. Set
the heights from the stock, because a DXF profile has no model heights.
2D Adaptive and 2D Offset take the same picks.

| Tab | Setting | Default |
|---|---|---|
| Passes | Strategy | Auto (Zigzag, Waterline, Offset rings); Auto takes Waterline for a round outline, Zigzag otherwise |
| Passes | Stepover | 3 |
| Passes | Stock to leave | 0 |
| Passes | Optimal load (% of D) | about 14.6 (used by Offset rings) |
| Passes | Pass starts at | Auto (Inside, Outside); used by Waterline and Offset rings |
| Heights | Stepdown | 5 |
| Heights | Floor stock | 0 |
| Lead in / Lead out | Entry | Helix, radius 1 (Plunge, Ramp, Arc) |

**A step too small to post.** The pass spacing (the stepover, or the step
that **Optimal load** gives) must be at least 0.001 mm, the smallest step
that a posted coordinate can show. A smaller step would post moves that
round to the same word, so it is refused by name before any geometry is
built ("stepover ... mm is below the 0.001 mm posting lattice", or
"optimal-load step ...").

**Ramp with no ramp angle.** A **Ramp** entry with no ramp angle set
descends at 3 degrees along the first cut, never steeper. Where that ramp
does not fit, a helix stands in and the path note names it. Where no helix
fits either, the operation is refused by name ("entry refused: no ramp at
the default ramp angle and no helix fits"); try a smaller helix radius or
another entry. The entry never plunges into solid stock in place of the
ramp.

![2D pocket operation selected with Passes parameter panel and multi-level pocket toolpath in the viewport](../../../images/guide/op-2d-pocket-params.png)

<div class="guide-pair">

![2D zigzag pocket toolpath with wide four point five millimeter stepover leaving coarse pass spacing](../../../images/guide/op-2d-stepover-before.png)
*Before: wider stepover (4.5 mm) spaces passes further apart.*

![2D zigzag pocket toolpath with fine one point eight millimeter stepover filling dense floor passes](../../../images/guide/op-2d-stepover-after.png)
*After: smaller stepover (1.8 mm) packs passes closely across the floor.*

</div>

<div class="guide-pair">

![2D pocket waterline toolpath using direct vertical plunge entry straight into the pocket floor](../../../images/guide/op-2d-entry-before.png)
*Before: Plunge entry dives straight along Z.*

![2D pocket waterline toolpath using helical spiral entry ramping gradually into each pocket depth](../../../images/guide/op-2d-entry-after.png)
*After: Helix entry spirals down along the programmed radius.*

</div>

**Pass starts at** (Passes tab) sets where each level of rings starts.
It is the same option as on 2D Offset:

- **Auto** cuts the rings from the middle of the area outward. When the
  area has an island and its outer edge lies outside the stock all
  round, Auto starts at the outer edge, as **Outside** does. Then a
  through cut does not free the strip of stock between the island and
  the stock edge.
- **Outside** starts at the outer edge of the area and works in. With an
  Outside containment, the outer edge is the stock edge.
- **Inside** starts at the island or part wall and works out.

Only the ring strategies (Waterline, Offset rings) have a ring order. For
ring passes around a part, a ring link that cannot stay at depth lifts to
the **Between passes** plane (**Lead in / Lead out > Linking > Between
passes**): **Clearance plane** lifts to the clearance height, and **Retract
plane** or **Keep down** lifts to the retract plane, with the plane named in
the grouped lift note. Selecting **Helix**, **Ramp** or **Plunge** with
**Inside** or **Outside** on Waterline or Offset rings keeps that entry and
raises one advisory warning (`entry_not_recommended`) recommending **Arc**.
Zigzag rows and rest machining keep their own order and their earlier links.
When you set Inside or Outside on them, the path notes say that the option
is not used.

**Do not touch** also applies to 2D Pocket, including rest machining.
On **Geometry > Boundary > Boundaries**, choose **Pick protected** and
pick model faces or edge chains. Choose **Done**, set **Clearance**, and
choose **Apply**. The keep-out protects the flutes, shank and holder on
cuts, entries, keep-down links, rapid links and the final clearance lift.
Clearance adds standoff to **Stock to leave**. A cut with no safe room is
refused by name; inspect the remaining stock around protected items.
The MCP tool `set_operation_do_not_touch` sets the same protection.

A planned corner relief that no pass can reach is not a completed cut.
The operation notes identify the boundary corner:
`corner relief at (x, y) is not cut: no pass vertex reaches the relief spur`.
Each missed corner is named once, even across several levels. The
material remains at that corner. Inspect the path and change the tool,
boundary or relief choice as needed; regenerate and verify before posting.

**Entry positions (pre-drilled)** (Lead in / Lead out tab): the switch's
hover text says that the tool plunges straight down a pre-drilled hole
from an earlier drilling operation in this setup when the hole clears the
tool to that level; other levels keep the Entry method above it.

**Edit-time tool fit warning:** when a 2D Pocket's tool has no position
inside the exact region that Generate will cut (after subtracting tool
radius and **Stock to leave**), CamCraft warns at edit time instead of
waiting for a generation refusal. The same advice appears on the operation's
**Geometry** tab in the app and as a top-level `warning` field on MCP
`add_operation`, `edit_operation`, `set_tool` and `set_operation_area`
replies (`<op>: the tool '<tool>' is <d> wide and has no position inside the pocket[ with <leave> left on each wall]; Generate will refuse it as narrower than the tool - choose a smaller tool or less stock to leave`).
The edit still succeeds and stays undoable. No warning is raised when the
tool fits (for example with **Outside** containment that cuts from air),
when rest machining is on, or when the generator region cannot be built at
edit time (such as a tilted 3+2 frame, a rotated WCS or a sketch contour),
so a legal pocket is never warned by a rough estimate.

**Common refusals:** "pocket is narrower than the tool" (for a stock-source
band around a part, the refusal names the stock band, tool diameter, stock
to leave per wall and, on a rectangular band, the minimum side width, and
suggests a smaller tool, a wider stock margin or a 2D Contour); "stepover
leaves bands the tool cannot reach"; a pick that "projects to a line from
above and bounds no area".

Pocket, 2D Adaptive and 2D Offset can also use two open part edges as the
walls of a band. The stock outline closes its ends. Both walls must be
level at the same height and run alongside one another without crossing.
**Extend past** extends the band's open ends along the walls, without
widening it. With zero extension, the tool centre stops a radius inside
the stock edge; an extension of at least one radius clears that edge.
Mixed open and closed picks, ambiguous bands and tool containment On or
Outside are refused.

A U-shaped blind slot can use its floor face or all three rim edges.
The two side walls and closed end define the slot; the stock outline
closes its open mouth. **Extend past** opens that mouth beyond the stock
edge. A missing wall, unequal wall heights or an ambiguous mouth is refused.

**Arc turns at corners and links** rounds pocket-family corners.
Its optional **Arc radius** defaults to the tool radius when unstated.
A stated radius must be at least 0.01 mm and no larger than the tool
radius. The path notes report corner material left by the rounding.
Adaptive's Trochoidal method refuses this option because its loops
already supply the arc motion.

**Rest machining** on **Passes** lets a smaller tool cut what earlier
roughing left. Enable it, choose **Rest stock from > Previous operations**,
then **Apply**. CamCraft reads the stock left by earlier operations of this
setup at every cut depth; it hides the entered previous-tool dimensions.
**Rest allowance** grows the rest area to overlap the earlier cut.
For example, rough a pocket with a 12 mm cutter, then place a 6 mm Pocket
after it to clear the remaining corners. Generate the program in order.
If earlier operations cleared nothing at those depths, the whole pocket
is cut; if nothing remains, generation reports "no rest material".

Rest supports Waterline, Offset rings and Zigzag; Auto uses Waterline.
The old Pocket Adaptive strategy is refused. Missing or stale earlier
toolpaths are refused by name: "generate the program in order" or
"regenerate the program in order". An earlier suppressed operation with
a recorded cut also refuses; unsuppress it or choose **Entered tool**,
which trusts the dimensions you type instead of reading previous cuts.
Previous-operations rest is refused on a tilted Pocket; clear the tilt or
use Entered tool. Pre-drilled entry and rest cannot be combined; turn
off one of them.

**A hole through the floor is not an island.** A hole that opens through
the picked floor of a pocket is cut over, not left standing as an island:
a counterbore over a through hole is pocketed with a tool that fits the
counterbore, and a slot with holes through its floor has no ribs left
across it. **Detect pockets / slots** (and the MCP tool `detect_pockets`)
count only the inner rings with material standing above the floor as
islands, and list the others as `holes`.

**An open pocket is cut past its open edge.** A 2D Pocket on a picked
floor passes each open edge, where no part material stands beyond it: the
tool centre goes past the edge by half a tool radius, so the cutter passes
it by one and a half radii and leaves no skin along the edge or material
in the corners where a wall meets it. **Stock to leave** applies to the
walls only, not to the open edge. A closed pocket is unchanged, and so is
an area that you drew yourself with **Boundaries**. An open notch that is a
little wider than the tool is cut; a notch narrower than the tool is
refused by name (so is an open picked floor with a sharp inside corner of
under about 84 degrees). 3D Pocket reads the same law on its picked faces.

### Pre-drilled entry

With **Entry positions (pre-drilled)** on, the 2D Pocket, 2D Adaptive,
3D Pocket and Slot plunge straight down a hole that a Drill operation
ahead of them in the same setup made. Any other kind refuses the switch by
name. The hole is used only when it is proved:

- the drilled hole is at least the tool diameter plus 0.1 mm on each side;
- the stock left by the program ahead is open under the tool disc, down to
  the level that is entered;
- the cone of the drill point counts only where it is wider than the disc.

An unproved hole is never read as air. Where no hole is proved (no Drill
ahead, a drill too narrow, a hole that stops above the level, a tool that
is not centre-cutting, a 3+2 pose), the Entry method that you chose
stands, and a note on the path says why.

- **2D Pocket:** the proved hole that the cut can leave is used; each level
  plunges down it.
- **Slot:** the walk is split at its point nearest the hole: the tail is
  cut forward, then the head is cut in reverse after a new entry down the
  hole. A round-floor slot (a **Floor radius** above 0) does not read the
  holes yet and says so by name.
- **2D Adaptive:** the Spiral plan grows from the hole, with the tool disc
  as its bore, and each level plunges down it with no helix and no ramp.
  This needs a hole proved open to the last cut level, a centre at least
  0.05 mm inside the cutter-centre area, a centre-cutting tool and **Pass
  starts at** Auto. Rest machining, the Trochoidal method and **Do not
  touch** items do not read holes yet, and each says so in a note.
- **3D Pocket:** on the plain ladder each level plunges down a hole that is
  open to the plane of the level, whose centre lies inside the cutter-centre
  area of the level, and from which one chord inside that area reaches the
  plan without crossing a planned pass. **Pass starts at** Inside or
  Outside, and the levels that an HSM plan serves, keep their own entry.

**A typed entry point (2D Pocket).** A hole that no Drill made can be
stated by hand, through MCP `edit_operation` with
`links.approach.predrilled_point` (`x`, `y`, `diameter`, `bottom_z` and
`hole_exists`). The point is accepted only with the explicit choice
`hole_exists: true`, which says that the hole is really there, and only on
a 2D Pocket with pre-drilled entry on. Without that choice, on another
kind, or with a number that is not usable, it is refused by name. At
generate, the point is refused with the numbers when the diameter is below
the tool diameter plus 0.1 mm on each side, when its centre lies outside
the region that the pocket cuts, when `bottom_z` is above the deepest cut,
when the pocket is 3+2 posed, or when its plunge column enters a **Do not
touch** keep-out. A point that passes joins the holes of the Drills ahead;
the path has one note that names the point and says that it rides your
choice, because no operation proves it. Editing the point makes the path
stale.

## 2D Adaptive

<!-- catalog:examples:start -->
**Example cases**

- [2d/adaptive-pocket](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/adaptive-pocket)
<!-- catalog:examples:end -->

{{ <icon name="op-adaptive2d" /> }} ![Top view of looping pocket passes with small radial engagement.](../../../operation-paths.svg#Adaptive2D)

**For:** roughing a pocket with a constant side load on the tool, so it can
run deeper and faster than a fixed stepover allows. Choose it over Pocket
for hard materials or deep roughing; it is Pocket's machinery with the
spacing set by the load.

**Picks:** as Pocket. On a DXF profile, the picks and refusals of 2D
Pocket apply.

| Tab | Setting | Default |
|---|---|---|
| Passes | Optimal load (% of D) | about 14.6 |
| Passes | Stock to leave | 0 |
| Heights | Stepdown | 5 |
| Lead in / Lead out | Entry | Helix, radius 1 |

Adaptive and Offset rings space their passes by **Optimal load** x the tool
diameter, not by a stepover. An MCP or script call that states a `stepover`
for 2D Adaptive, or for a 2D or 3D Pocket on Adaptive or Offset rings, is
refused by name: set `optimal_load` (stepover / tool diameter, at most 0.5)
and leave `stepover` out. A stepover that an earlier call stored is not
refused.

A helix entry is kept shallow enough that the first lap after it stays
inside the planner's load limit. A steeper pitch is held at that limit,
and the toolpath says so ("adaptive: helix pitch held at ... mm"). When
the limit asks for more turns than a helix can post, the pocket is refused
by name; use a ramp or plunge entry, or a deeper level.

The Trochoidal clean-up passes of 2D and 3D Adaptive are checked against
the engagement limit. If a clean-up pass takes more than the limit, the
pass steps down by itself and the toolpath shows a named advisory
warning.

With **Entry positions (pre-drilled)** on, the Spiral plan can start at a
proved drilled hole of an earlier Drill operation in the setup; see
[Pre-drilled entry](#pre-drilled-entry).

**Method** chooses Spiral or Trochoidal. Trochoidal follows the pocket's
medial lanes, including parallel branches around islands, then cleans up
corners. With **Method = Trochoidal**, these additional controls appear:

| Tab | Setting | Default |
|---|---|---|
| Passes | Max engagement | 90 degrees; the forward step tightens to hold this limit |
| Passes | Loop width | All the room; optionally limit the band swept by loop centres |
| Passes | Return | Auto: a 0.3 mm microlift if clearance permits, otherwise Retract |
| Passes | Microlift height | 0.3 mm when Microlift is selected |
| Feeds | Return feed | Cutting feed; optionally state another feed |

Max engagement must be above 0 and at most 180 degrees. A stated loop
width must be positive; the available channel limits its actual width.
A microlift above clearance is refused.
Choose Retract when the return must rise higher. These controls do not
apply to Spiral.

**Pass starts at** (Passes tab) sets where each level starts. It is the
same option as on 2D Offset:

- **Auto** is the plan that 2D Adaptive always cut.
- **Outside** starts at the outer edge of the area and works in. Where
  the area reaches past the stock edge with room for an entry in air,
  the adaptive plan cuts the band from the air inward and ends on the
  part wall. Where it does not (for example an Outside containment that
  stops where the tool touches the stock, or a closed pocket), Offset
  rings cut the area from its outer edge in, and the operation's notes
  say so.
- **Inside** starts in the middle of a pocket without islands and grows
  out to its wall (the adaptive plan). An area with islands or a part in
  it is cut with Offset rings from the island or part wall out, and the
  notes say so.

The Trochoidal method has no ring order: it refuses Inside and Outside.

**Do not touch** (Geometry tab, **Boundaries**): as 2D Offset, with both
methods. 2D Adaptive plans one area for all levels, so its keep-out covers
each level from the floor up to the clearance height. Beside a protected
item that is lower than the top of the cut, it leaves more stock than
2D Offset, which keeps out level by level.

**Common refusals:** as Pocket. With **Method = Trochoidal**, a **Pass
starts at** other than Auto.

## 2D Offset

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-offset2d" /> }} ![Top view of concentric offset passes inside a pocket.](../../../operation-paths.svg#Offset2D)

**For:** roughing a pocket in concentric rings from the boundary inward at a
fixed stepover. Choose it over Adaptive when an even offset pattern is
wanted rather than a constant load.

**Picks:** as Pocket. **Settings:** Stepover 3, Stepdown 5, Stock to leave
0, Entry Helix radius 1.

On a DXF profile, 2D Offset takes the same picks as 2D Pocket.

**Known issue in 0.26.0:** **Inside** and **Outside** on 2D Offset can
produce ramped linear cuts and lifts instead of the intended level rings.
Inspect these paths before posting; use **Auto** if this affects the job.
This release note applies until a build with the fixes ships.

**Pass starts at** (Passes tab) sets where each level starts:

- **Auto** cuts the rings of a closed pocket from the middle of the area
  outward. This is the order that 2D Offset always cut. Round a part,
  **Auto** selects Inside or Outside (see below).
- **Outside** starts at the outer edge of the area and works in. Each
  ring is one stepover in from the ring before. The part wall comes
  last. With an
  Outside containment, the outer edge is the stock edge: each level
  starts outside the stock and ends on the part wall. Use it to stop
  full-width slots in the stock.
- **Inside** starts at the part or island wall and works out. Each ring
  follows the walls, and the outer edge comes last.
- Where the offset rings of two lobes merge, the rings no longer cut a
  full-width pass at the merge.
- Some cuts still take the full tool width. The toolpath then shows a
  **Pass start** warning that names the case:
  - **Outside** on a closed pocket: the first ring runs along the pocket
    wall.
  - **Inside** on an Outside containment: the first ring runs along the
    part wall.
  - **Inside** round an island: the first ring runs along the island wall.
  - A place narrower than the tool plus one stepover, or stock that the
    start edge does not reach.
- Material inside a hole (the bore of a hollow boss, the stock inside a
  ring-shaped part) starts from its own edge. With **Inside** it has no
  hole to start from, so it is cut from the middle outward, as **Auto**
  cuts it, and a note says so.
- If the rings from the start side would leave material standing, that
  area is cut in the **Auto** order instead, and a **Pass start** warning
  says how much area the rings would have left.

Where the area goes round a part (an Outside containment), Auto, Inside
and Outside cut the same rings. The rings are offsets of the part,
clipped to the area that the tool centre can reach. Where the rings from
two sides of the part merge, fill rings at a smaller step cut the band
between them. The choice changes only the start side and the ring order:

- **Inside** cuts the part wall first and works out.
- **Outside** cuts the same rings in the opposite order. The outer edge
  is first and the part wall is last. No ring stops on the part wall.
- **Auto** selects Outside when the stock is known and the outer edge of
  the area is in air all round. In each other case it selects Inside.

Each cut of the full tool width is named on the path. Read these notes
before you post.

**Start point and Exit point** (Lead in / Lead out tab) set where each
level enters and leaves. Type model X and Y, or click **Pick start** or
**Pick exit** and then click the viewport.

- The first ring of each level starts at its point nearest the start
  point. A plunge, a helix or a ramp goes down there. An Arc entry goes
  down in air outside the stock, and its arc meets the ring there.
  **Pass starts at** selects which ring is first.
- The last ring of each level runs on to its point nearest the exit
  point, and the tool lifts there.
- A point can be up to 1.5 tool diameters from its ring. A farther point,
  or an entry that does not fit there, is refused by name. The point is
  not moved.
- A tilted (3+2) 2D Offset does not take these points.

**Approach distance** (**Lead in / Lead out** tab, group **Approach**)
applies when **Pass starts at** is **Inside** or **Outside**. It is the
distance outside the stock edge at which the tool goes down to the cut
depth, in air, before it moves in to the first cut. The default is 2 mm,
and zero is permitted. The row is hidden for Auto. 2D Pocket and 2D
Adaptive have the same row. An edit is one undo step, and the project
file keeps the value. Agents set it as
`links.approach.approach_distance` with `edit_operation` or
`add_operation`. A negative value is refused by name: "the approach
distance outside the stock must be zero or a positive length in mm".

**In-plane ring links and named lifts:** for Waterline and Offset rings
passes around a part (on 2D Offset, 2D Pocket and 2D Adaptive ring
fallback) with **Pass starts at** set to **Inside**, **Outside** or
**Auto**, rings stay at depth and link in the cut plane. On **Inside** and
**Outside**, where the stock edge sits near a curved part wall, CamCraft
reads the part wall as one wall (using a 10 um boundary tolerance that
covers arc-flattening differences on both sides) instead of splitting off
tiny wall stretches; this avoids lifting across the part to tiny stretches
and plunging into material there. CamCraft proves either a straight feed
chord through air or already-cut material, or a walk along the edge of the
area within **Max stay-down distance** that does not cut the full tool
width. The tool lifts only when no in-plane link can be proved, following
**Lead in / Lead out > Linking > Between passes**: it lifts to the
clearance height when **Between passes** is **Clearance plane**, or to the
retract plane when **Between passes** is **Retract plane** or **Keep down**.
Lifts are grouped by reason and plane. Each group adds one note that names
the plane (`the tool lifted to the clearance height` or
`the tool lifted to the retract plane`), lift count, first lift position and
the reason (leaving the clear area, hitting a Do not touch fixture, crossing
a planned cut, cutting uncut stock at full tool width, exceeding the maximum
stay-down distance, or no certified area). Closed pockets, Zigzag rows and
Adaptive spirals keep their earlier links.

**Arc entry in air:** on ring passes around a part with **Pass starts at**
set to **Inside** or **Outside** (or **Auto** once resolved), choosing
**Entry > Type = Arc** gives an **Arc** entry that plunges in air outside
the stock box by tool radius plus **Approach distance**, feeds down to cut
depth, and moves in the cut plane onto the first ring with a tangent G17
arc. **Arc radius** defaults to the tool diameter (`Auto`) and **Arc
sweep** defaults to 90 degrees (`Auto`, up to 90 degrees); if the nominal
radius does not fit, CamCraft tries up to four successive halvings and
adds a note when it uses a smaller radius. The nominal radius and these
four smaller radii give at most five trials. When no air entry fits on
**Outside** with **Arc**, generation refuses by name
(`entry refused: no air room for an Outside entry...`) instead of falling
back to a helix or ramp; on a re-entry after a lift onto material, it tries
an air lead first, then plunging onto the floor already cut at that depth,
and refuses by name if neither fits. The air room is the stock's whole
silhouette seen along the tool, so a thin flange of a model stock counts:
2D Offset, and a 2D Adaptive that falls back to its rings, never go down
through it. Where no lead from the air reaches the part past the flange,
the level is refused by name ("no air room for an Outside entry"). A
one-sided flange wider than the body is refused for **Outside**, and a 2D
Offset on **Auto** near such a flange refuses too, with no fallback to
Inside. On **Inside** with **Arc**, when no air
entry fits, CamCraft uses a named Helix or Ramp stand-in (advisory warning
`entry_stand_in`) or refuses by name if neither fits.

**Stand-in plunge warning:** on 2D Pocket and the other planar level
ladders, where the selected entry (a helix, ramp or arc) does not fit at a
level, an axial plunge at the plunge feed stands in for it. The operation
then carries one advisory warning (`stand_in_dive` over MCP) that counts
the levels and names the first move; the toolpath notes name where each
plunge dives. Before, only the notes said so. The post is not held,
because the cut is still verified. Use a smaller helix radius, ramp angle
or arc radius, or a wider area, so that the selected entry fits, and a
tool that can plunge cut if you keep the stand-in.

**Automatic switch to Arc on 2D Offset:** changing **Pass starts at** from
**Auto** to **Inside** or **Outside** while **Entry > Type** is still the
default **Helix** switches **Entry** to **Arc** automatically when you
choose **Apply** or **Generate** (one Undo step restores both **Auto** and
**Helix**). The same switch applies on MCP `add_operation` and
`edit_operation` when `"entry"` is omitted. CamCraft keeps your chosen entry
when `"entry"` is set explicitly in the same MCP call, when a cut recipe is
applied, when **Plunge** or **Ramp** was already chosen, when you switch
back to **Auto**, or when you select **Helix** again after moving to
**Inside** or **Outside**.

**Explicit Helix, Ramp or Plunge entry:** all four entry types (**Plunge**,
**Ramp**, **Helix** and **Arc**) stay selectable on **Lead in / Lead out >
Entry > Type**. When **Pass starts at** is **Inside** or **Outside** and you
keep **Helix**, **Ramp** or **Plunge**, CamCraft runs the selected entry as
chosen (there is no automatic dead-end ramp fallback), shows the Arc
recommendation directly below **Type** on the **Lead in / Lead out** page of
**2D Offset**, and raises one non-blocking advisory warning at generation
(`entry_not_recommended`: `Pass starts at <Inside|Outside>: the <Plunge|Ramp|Helix> entry is used as selected, but Arc is recommended, because an Arc entry starts in the air outside the stock where it fits and never plunges into the material`).
The post is not held for this advisory warning once the cut is verified.

**Do not touch** (Geometry tab, **Boundaries**): pick faces or edge chains
to protect from every cut, plunge, ramp, helix, keep-down and rapid link
across the full tool assembly (flutes, shank and holder). **Clearance**
sets extra 3D standoff in addition to **Stock to leave**. Protected
faces and edges stay highlighted in the viewport while the operation is
selected.

**Breaking file change:** protected operations require project format
version 73. An older build that supports only version 72 or earlier
refuses the newer file. It cannot open it and ignore the protection.
Older projects load with no protected picks. Keep an older copy if you
must return to an older build.

**Common refusals:** as Pocket; picking an item already in the
operation's machining selection or Include boundary; or leaving no safe
cutting room around a protected item.

## Slot

<!-- catalog:examples:start -->
**Example cases**

- [2d/slots](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/slots)
<!-- catalog:examples:end -->

{{ <icon name="op-slot" /> }} ![Top view of straight passes between the slot endpoints.](../../../operation-paths.svg#Slot)

**For:** a straight slot of a given width between two points. The slot is
typed in or seeded from suitable picked slot geometry;
**Detect pockets / slots** can create one along a recognised slot's centreline.

| Tab | Setting | Default |
|---|---|---|
| Geometry | A X, A Y / B X, B Y | (-20, 0) / (20, 0) |
| Geometry | Slot width | 4 |
| Geometry | Extend past A / Extend past B | 0 / 0 |
| Geometry | Floor radius | 0 (flat floor) |
| Passes | Stepover / Stock to leave | 3 / 0 |
| Passes | Pass starts at | Auto (fixed) |
| Heights | Stepdown | 5 |
| Lead in / Lead out | Entry | Plunge, helix radius 1 |

Slot cuts one continuous pass at each depth. It follows the centreline
when the cutting width equals the tool diameter. A wider cut joins the
rows and finishes with a lap along the walls.

**Curved centerline from a DXF profile.** Pick one open chain of lines
and tangent arcs. The slot ends seed from the chain ends, and the typed
width stands. Slot and Trochoidal slot follow the chain, and the machine
area is the channel that the width sweeps along it. These are refused by
name: a sharp corner in the chain ("the picked centerline has a sharp
corner"), an arc tighter than half the slot width ("the picked
centerline bends at a radius of ..."), and a slot narrower than the
tool. On a curved centerline, end extensions, a round floor, start or
exit picks, a pre-drilled entry and arc turns at row ends are not
available yet. On a bend, Trochoidal slot can refuse loops that fill the
whole channel ("the centre line turns too tightly for loops this
wide"): set a loop width a little under the channel.

On **Passes**, turn on **Arc turns at row ends** to round the corners
where the slot rows join. **Arc radius = tool radius** is the automatic
setting. Clear it to enter an **Arc radius**. A single-row slot has no
turn to round. On wider slots, read the path notes for material left by
rounding.

On Face, 2D Contour and Slot, arc turns are off by default. An explicit
radius must be at least 0.01 mm and at most the tool radius.

The A and B fields sit in their own **Manual** section on the Geometry tab;
Slot width and the extension rows stay outside it. While the Geometry tab
is open on the operation, with nothing picked and Properties visible,
the viewport marks A and B with crosses and draws the line between them.
The marks follow each edit before you choose Apply. They are display only;
the committed edit is the undoable parameter change.

**Edit-time width and allowance check:** changing **Slot width**, **Stock to
leave** or **Floor radius** checks tool fit when you commit the edit (in the
app on **Apply** and through MCP `edit_operation`), leaving the document
unchanged if the tool cannot fit. The available room is
`width - 2 * stock_to_leave`; a full-width centreline cut where the tool
diameter equals that room is allowed, and any wider tool is refused by name
(`the tool '<tool>' is <d> wide and the slot is <w> wide[ with <leave> left on each wall]: choose a tool of <room> or less`,
or `no tool fits - make the stock to leave smaller` when
`width - 2 * stock_to_leave <= 0`). Editing unrelated fields such as feeds
or heights on an existing narrow slot still succeeds so older operations
stay editable.

**Common refusals:** "slot is narrower than the tool"; "slot width must be
positive"; "the tool '...' is ... wide and the slot is ... wide: choose a
tool of ... or less".

**Floor radius** makes a round-bottom slot (a radius groove), cut with a
ball end mill. Zero is a flat floor. Bottom Z is the lowest point of the
round floor: the ball tip reaches it on the centreline, and the ball
centre is one ball radius above it. A floor radius equal to the ball
radius gives one pass along the centreline at each depth. A larger floor
radius gives rows no more than the **Stepover** apart. One row is always
on the centreline, and the rows on the two sides mirror it. Each row is
cut to the depth where the ball touches the floor, and the tool lifts to
the clearance height between rows. A smaller stepover leaves lower cusps
on the floor. **Stock to leave** stays on the walls and on the round
floor, measured normal to the floor.

At the two ends, each row runs at its full depth to the round end wall.
The round cross-section therefore continues to the end wall: the end of
the floor is not a revolved (spherical) shape. Use a 3D operation if the
part needs a spherical end.

Refused by name: a ball end mill on a flat floor (the floor corners stay
uncut), a flat end mill or bull-nose on a round floor, a floor radius
smaller than the ball radius, a floor radius smaller than half the slot
width, and a slot too shallow for its round floor.

With **Entry positions (pre-drilled)** on, a Slot plunges down a hole that
a Drill ahead of it in the same setup proves open; otherwise the Entry
method that you asked for stands, and a note says why. See
[Pre-drilled entry](#pre-drilled-entry).

**Extend past A** and **Extend past B** run the pass beyond each end,
along the slot's length. Values must be finite and non-negative.
Extensions still pass through the part checks. An extension into kept
material blocks posting.

## Trochoidal slot

<!-- catalog:examples:start -->
**Example cases**

- [2d/slots](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/slots)
<!-- catalog:examples:end -->

{{ <icon name="op-trochoidal-slot" /> }} ![Top view of overlapping loops progressing along a slot.](../../../operation-paths.svg#TrochoidalSlot)

**For:** a slot wider than the tool, cleared with small looping passes that
keep the tool's engagement low. Choose it over Slot in hard material or
when a full-width slotting cut would overload the tool.

**Geometry:** typed in like Slot.

| Tab | Setting | Default |
|---|---|---|
| Geometry | A / B | (-20, 0) / (20, 0) |
| Geometry | Slot width | 16 |
| Geometry | Loop width | All the room (the width less the tool) |
| Heights | Stepdown | 5 |
| Passes | Forward step | 1 |
| Passes | Max engagement | 90 deg |
| Passes | Return | Microlift, height 0.3 (or Retract) |
| Passes | Smoothing radius | 1 |
| Passes | Pass starts at | Auto (fixed) |
| Feeds | Return feed | 2 x the cutting feed |

At each depth, the tool opens an entry bore and cuts overlapping loops
along the slot. A Microlift return retraces the arc it just cut at a
slightly higher Z. The cut advances in this sequence so each loop starts
from material cleared by the preceding cut.

**The longest forward step.** Between two loops a small cusp stays on the
wall, and the gap from the entry bore to the first loop is wider still: on
a wide channel it is wider than one tool radius. The operation refuses a
forward step whose cusps are higher than 6.7 % of the tool diameter
(0.67 mm for a 10 mm tool) and names the longest step that fits. A step of
one tool radius fits a narrow channel; a wide channel needs a shorter
step, and in a very wide channel no forward step fits - the refusal names
a larger tool, or a Pocket or an Adaptive. The default engagement limit of
90 degrees cuts a longer step short. A note names the cusp when a
finishing contour is worth it.

**Common refusals:** "the channel ... is too narrow for a ... tool to loop
in - cut it as a plain Slot"; "a loop width of ... leaves the channel";
"forward step ... mm leaves bands the tool cannot reach (the cusp law
holds at steps of at most ... mm for this tool and channel; in a very wide
channel: no forward step holds - a larger tool, or a Pocket or an Adaptive,
cuts it)";
"a ... mm microlift would feed the return above the clearance plane ...
use the Retract return to hop higher".

## Slot Undercut

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-slot-undercut" /> }} ![Section view of the cutter going down outside the wall, feeding sideways under the roof and back out.](../../../operation-paths.svg#SlotUndercut)

**For:** the part of a slot that is wider below than at its mouth: a
T-slot, a keyseat, a dovetail, a round undercut groove. The cutter's head
is wider than its neck, so it cannot go down into the slot from above. It
goes down outside the wall, feeds sideways into the slot at depth, cuts
every pass there, feeds back out the same way and only then lifts.

**Tool:** a T-slot, keyseat, dovetail or lollipop cutter. In the tool
library the diameter is the head's, the flute length is the head's height,
and the shank diameter and length are the neck's. A dovetail's tip angle
is the angle between its bottom face and its flank (60 for a 60 degree
dovetail). A lollipop's flute length is where the neck leaves the ball.

**Geometry:** typed in. A and B are the ends of the slot's centre line.
Bulge 0 is a straight slot; any other value makes the centre line an arc
from A to B (the tangent of a quarter of its angle, positive
counter-clockwise).

| Tab | Setting | Default |
|---|---|---|
| Geometry | A / B | (-20, 0) / (20, 0) |
| Geometry | Bulge | 0 (straight) |
| Geometry | Undercut width | 20 |
| Geometry | Entry run-in | 15 |
| Geometry | Neck slot width | 0 (nothing above the neck) |
| Heights | Bottom Z | the undercut's floor (the cutter's tip) |
| Passes | Stepover | 3 |

The undercut width is measured at the cutter's widest point: the rim of a
T-slot or keyseat cutter, the tip corner of a dovetail, the equator of a
lollipop. The first pass runs on the centre line. Each pair of passes
after it widens the undercut by the stepover.

**The widest stepover.** Slot Undercut refuses a stepover that leaves a
strip between two passes. A T-slot or keyseat cutter clears the flat at
its floor: its head diameter less two corner radii, so a 10 mm cutter
with a 1 mm corner radius takes at most 8 mm. A dovetail clears the
narrow end of its head: a 20 mm, 60 degree dovetail with a 5 mm high
head takes at most 14.226 mm. A lollipop takes at most its ball
diameter; the ball leaves ridges on the floor, and a note names them
when they are high. A slot too narrow for a strip takes any stepover.

The entry run-in is the distance from A, back along the slot's line, to
the point where the cutter goes down and comes up. Put that point outside
the stock, or in a pocket that an earlier operation cut.

Cut the slot for the neck first, with a Slot operation, and give its width
as the neck slot width. A dovetail or a keyseat that is open above needs
no neck slot.

**Checks that hold the post:** a Z move while material stands in or over
the cutter's head ("moves the undercut cutter in Z with material in or
over its head"); the neck or the holder in material above the head ("shank/
holder ... collides with the uncut stock"), which is what a missing or too
narrow neck slot gives; the head or the neck inside the part.

**Common refusals:** "entry slot ... mm is too narrow for the ... mm cutter
neck"; "undercut width ... mm is narrower than the ... mm cutter head";
"stepover ... mm leaves bands the tool cannot reach (at most ... mm for
this tool, ...)";
"Slot Undercut cuts with a T-slot, keyseat, dovetail or lollipop cutter".

**Simulation:** the stock view removes the true head and neck shape, so
the undercut shows under its roof. The program check that runs before a
post reads the stock from above and leaves an undercut's stock as it
stood; the checks above judge the undercut instead.

## Trace

<!-- catalog:examples:start -->
**Example cases**

- [2d/edge-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/edge-work)
<!-- catalog:examples:end -->

{{ <icon name="op-trace" /> }} ![Top view of a centreline path following a picked chain.](../../../operation-paths.svg#Trace)

**For:** running the tool's centre exactly along picked edges at a depth:
grooves, scribed lines, cutting along a chain. No tool offset is applied,
so any mill or a taper tool may be used.

**Picks:** edge chains, open or closed. **Settings:** Top Z, Bottom Z and
Stepdown 5 on Heights, feeds on Feeds. It has no Passes tab. **Common refusal:** "empty trace
region" when nothing usable is picked.

To mark stock without a 3D part, place a sketch on the stock and pick the
profile, individual chains or a layer. Trace and Engrave follow open and
closed chains and keep circular arcs. The tool lifts between separate
strokes. Verification checks the mark against the stock and can block
posting if the cut is unsafe.

**Do not touch** on **Geometry > Boundary > Boundaries** protects model
faces or edge chains. Choose **Pick protected**, finish picking, and
**Apply**. Trace splits the cutting runs around protected items and
checks entries, lifts and rapid links against the full tool assembly.
**Clearance** adds standoff; a completely blocked cut is refused by name.
The refusal names every protected item that the tool meets, not only the
first one, so you can fix them all in one pass.
Do not put the same item in the machining and protected selections.

Trace takes a **Start point** and an **Exit point**, typed in model X and
Y (the same rows as 2D Contour) or set through MCP `edit_operation`. The
loop nearest the start point is traced first, from the point where the
point meets it; the loop nearest the exit point is traced last, and
stops where the exit point meets it. A pick only moves the starting
points of closed loops and the order of the loops, so the cut is the same
as without picks. A pick is refused by name when it is out of reach
(more than 1.5 tool diameters from a loop), when it is the same distance
from two places, when one closed loop cannot hold both the start and the
exit, and on a tilted Trace or one picked from a sketch.

## Engrave

<!-- catalog:examples:start -->
**Example cases**

- [2d/edge-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/edge-work)
<!-- catalog:examples:end -->

{{ <icon name="op-engrave" /> }} ![Top view of an engraving path following the marking centreline.](../../../operation-paths.svg#Engrave)

**For:** the same centreline ride as Trace, named for engraving text and
markings with a V-bit. Choose Engrave when the job is marking, Trace when
it is a functional groove; the path is the same.

**Picks and settings:** as Trace.

**Do not touch** on **Geometry > Boundary > Boundaries** also applies
to Engrave. Pick protected model faces or edge chains and set **Clearance**
as on Trace. The path leaves gaps around them and keeps the flutes,
shank and holder clear, including on entries, lifts and rapid links.
A cut with no safe room is refused. Choose **Apply** to commit the picks.

Engrave takes the **Start point** and **Exit point** of Trace, with the
same reach of 1.5 tool diameters and the same refusals: the loop nearest
the start point is cut first, from where the point meets it, and the loop
nearest the exit point is cut last. A pick together with **Do not touch**
items, on a sketch-stroke Engrave or on a tilted (3+2) Engrave is refused
by name, not dropped. Without a pick the path is unchanged.

### Typed text

To engrave a part number or a label, type it on the Engrave page. In
the **Source** list, choose **New text…**. A form opens under the
Source row: the text, the cap height, the letter spacing, the stock X
and Y and the angle. **Pick on stock** fills X and Y from a point on the
stock top. **Engrave this text** places the text as a profile on the
stock top and makes it the Source of this operation, in one undo step.

The form refuses the same inputs as the Stock page, and names each one:
an empty text, a character with no glyph (lower-case letters too), a
height or spacing out of limits, or no stock. A refused text stays in
the form for you to correct.

With a typed text as the Source, **Update text** changes that profile
in one undo step. A new place is a move of the profile; a new text,
height or spacing makes the profile again under the same name. The
profile is a normal stock profile: it is listed under **Stock →
Profiles**, and another operation can use it too. An update changes it
for each operation that uses it, and they need to be generated again.
**Close text** closes the form; **Edit text** opens it again. The form
knows the values of a text made in this session; after a project is
opened again, choose **New text…** to make a new one.

## V-Carve

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-v-carve" /> }} ![Top view of the V-bit tip following the centre line of a picked outline.](../../../operation-paths.svg#VCarve)

**For:** carving letters, logos and other closed shapes with the cone of a
V-bit. The tip follows the centre line of each picked outline and goes as
deep as the shape is wide at that place, so the cone touches the two walls
together. Choose it over Engrave when the shape has width, not only a
stroke.

The centre line is the **medial axis**: centres of circles that fit inside
the outline and touch its walls. Their local radius and the V-bit's
included angle set the tip depth below Top Z. For example, a 90-degree
V-bit in a straight 2 mm wide stroke needs about 1 mm depth (the path
keeps a small wall allowance); a narrower stroke rises toward the
surface. **Bottom Z** on **Heights** caps that depth.
If Bottom Z is only 0.5 mm below Top Z, this stroke keeps an uncleared
floor unless **Flat clearing** on **Passes** is enabled. Pick closed
outlines and a V-bit; the tool and missing-height refusals below name what
must be corrected.

**Tool:** a chamfer mill (V-bit). Its tip angle sets the cone, and its
flute must cover the deepest cut.

**Picks:** closed outlines. The V-bit cuts inside them.

| Tab | Setting | Default |
|---|---|---|
| Heights | Top Z | the model top (the start depth) |
| Heights | Bottom Z | 2 under Top Z (the maximum depth of the tip) |
| Heights | Stepdown | 5 |
| Passes | Flat clearing | off |
| Passes | Floor stepover | 0.25 (shown only with flat clearing on) |

Where the shape is wider than the cone at the maximum depth, the tip stops
at Bottom Z. Flat clearing then cuts that floor flat at the floor
stepover; with it off, the wide places keep the material that the cone
does not reach.

**The widest floor stepover.** Flat clearing refuses a floor stepover that
can leave a rib of the full depth. The limit is half the width that the
cone cuts at the maximum depth: a 90-degree V-bit 2 mm deep takes at most
1.990 mm. The sharp tip leaves small ridges at each stepover; a note names
them when they are high.

**Common refusals:** "V-Carve cuts with the cone of a V-bit - it needs a
chamfer mill (V-bit)"; "the cone of ... has ... mm of flute, short of the
... mm maximum depth of this V-Carve"; "floor stepover ... mm leaves bands
the tool cannot reach (at most ... mm for this carving: ...)"; "V-Carve needs Top of Part Z: set
the height".

## 2D Chamfer

<!-- catalog:examples:start -->
**Example cases**

- [2d/edge-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/edge-work)
- [2d/qa-q01-plate](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/qa-q01-plate)
<!-- catalog:examples:end -->

{{ <icon name="op-chamfer2d" /> }} ![Section view of the chamfer tool cone lying along the chamfer face.](../../../operation-paths.svg#Chamfer2D)

**For:** breaking a top edge with a chamfer mill in one pass: the tool's
cone lies on the chamfer face. Choose it over Deburr for a chamfer of a
stated width on 2D edges.

**Picks:** the edges or faces whose top edge gets the chamfer. Needs a
taper (chamfer) tool whose cone matches the angle.

An upright 2D Chamfer on closed loops with a tip offset of zero takes a
**Start point** and an **Exit point**, on the operation page and through
MCP. Each loop is still cut in a full circuit in its own direction, entered
and left at the picked seam. When the two picks land on different loops,
the start loop is cut first and the exit loop last. Two separate seats on
one loop, open or mixed runs, sketch input, a tilted tool and a tip offset
are refused by name.

On an upright setup with stock, a placed DXF profile or selected closed
sketch chains can drive the operation without a part model. **Auto** reads
nesting within each profile: outer loops are boss edges and holes are bore
edges. **Inside** and **Outside** use the specified material side.
Every selected chain must be closed and retain a nonempty region on the
0.000001 mm grid. An open or grid-collapsed chain refuses the entire
selection by name rather than silently disappearing beside another chain.

A sketch grants no permission to cut a kept part. The existing cone,
reach, tip-offset, clearance and post checks apply. Circular sketch chains
use tolerance-bounded XY arc fitting and can post G2/G3; straight sides
stay linear. Before generating any path, every selected pair is checked
at all tip offsets and material sides. Coincident chains, conflicting
sampled boundaries and contained chains sharing an edge refuse by both
names. Choosing another side does not bypass the check.

The check uses the sampled, grid-rounded outlines, not exact relations
between the original curves. A connected boundary that is strictly outside
another region somewhere and farther than the pair allowance inside it
elsewhere refuses, even if Boolean cleanup loses its thin clipped area.
The existing intersection-depth and inward-penetration checks also apply.
Invalid or overflowing checked grid arithmetic refuses by name.

The pair allowance adds both chains' actual chord errors, placement
arithmetic pads and 0.000016 mm for grid effects. The requested chord
error is 0.0001 to 0.0005 mm, but the 1,024-step cap can make a large arc's
actual error greater. At tolerance 0.01, equal R4 circles have an allowance
of about 0.001012884 mm; equal R200 circles about 0.001898476 mm.
Some sub-allowance crossings remain accepted; every overlap is not found.

Touching and strict nesting are not universally accepted. In particular:

- R4 circles overlapping by 0.0001 mm can have separate samples and post.
- A shape drawn inside another, touching it or with a tiny gap, can
  refuse when sampling any supported curve type into straight segments
  makes the outlines cross before grid rounding. At tolerance 0.01 mm,
  R4 at `(0,0)` and R2 at `(1.19994,1.59992)` have a drawn 0.0001 mm gap,
  yet their sampled outlines cross and refuse. There is no promised
  largest gap or guarantee that every larger gap works; large curves at
  the 1,024-step cap can have larger sampling errors.
- Tiny real straight-edge touches can round to coincident grid boundaries
  and refuse.
- A straight-sided shape **as drawn** can touch another from inside or
  have a positive gap smaller than the grid, then round partly outside.
  If that same connected outline reaches farther than the allowance
  inside, it refuses. A small drawn gap can be lost; no exact largest
  lost gap or guarantee for every touch or nested shape is given. This
  concerns grid rounding, separately from curve sampling. Outside-only
  touches and a sampled shape that stays inside after rounding are not
  newly refused by this rounding limit.

The straight-wall, stay-in slanted-edge, separate and nested grid controls
can generate and post. The arc/slanted-wall controls also post at default
and 0.00001 mm join tolerance. An internal axis-touch circle control
generates but the existing "cross in XY at shared depth" finding blocks
its post. An off-grid inside slant and a nonsampled-direction internal
circle touch refuse. These are specific controls, not a promise for every
drawing with the same broad description. Review the named refusal and
generated motion; generation alone does not guarantee permission to post.

At a nonzero tip offset, an offset ride that overlaps a neighboring
selected ride is also refused by chain name; the existing clearance
check is not relaxed by the sampling allowance.
The existing offset-band test also has a grid limit: a sub-grid band
overlap or gap can round away. For walls at X=0 and X=2 and minimum cone
radius 1.0000002 mm, an ideal 0.0000004 mm band overlap is below that grid.
The new selection check does not change this existing limit.
Keep **Boundary**
settings at their defaults: a chamfer's cone lies on the picked wall, so
its ride cannot be offset or clipped. This existing refusal applies to
model and sketch sources alike; select other chains instead.

Through MCP, name the profile as the `add_operation` source, or use
`list_features` and `set_operation_geometry` to select its chain or layer
IDs. Side and direction remain operation parameters. Generate and verify
before posting. Save and reopen preserve the selected chains and path.
The new sketch-Chamfer-only stamp term makes paths saved by earlier PR
builds stale, so an old overlapping path cannot post merely because its
inputs are unchanged. Regenerate it under the new selection checks.
Sketch Chamfer also fingerprints each used drawing's exact primitive
geometry once. Replacing a drawing under the same name can no longer
leave the old path current just because its chain IDs are unchanged.
Editing any other part of that same drawing can also make the operation
stale; regenerate it. Chain IDs used for selection stay stable.
Model Chamfer, Deburr and other operation stamps are unchanged.

To chamfer only part of a solid model's edge loop, pick one or more open
chains. Connected picks make one run. Separate chains get separate runs.
The cutter enters and leaves each run on the air side. Each run needs
a model wall at the chamfer depth. When **Top of Part Z** stands above the
picked edge and no wall is found at the chamfer depth under it, the run
reads the wall just under the picked edge instead, and the cone works from
the edge's own height. A run with a wall at neither place is refused: "the
selected open chamfer edge has no model wall at the programmed chamfer
depth". Leave area-shaping **Boundary** settings off for open chains.

**Do not touch** on the Geometry tab protects model faces or edge chains
from a 2D Chamfer. Choose **Pick protected**, pick the items and
**Apply**. **Clearance** adds standoff. The other Boundary settings still
do not apply. The cone's ride is the picked edge, so it is not moved or
trimmed around an item. Every cut, plunge and link is checked against the
whole tool: the cone, the flutes above it, the shank and the holder. The
cone is read as a cone, not as the cylinder around it. Rapid links rise
over a protected item on an upright setup. A ride that still comes nearer
than the clearance is refused by name
(`2D Chamfer: violates 'Do not touch' <item> at move <n> ...`) and nothing
posts. Pick open chains to chamfer only the edges that keep clear. A face
of the chamfered edge itself cannot be protected: the cone cuts it, and
the refusal names it.

| Tab | Setting | Default |
|---|---|---|
| Geometry | Chamfer width | 0.8 |
| Geometry | Chamfer angle | 45° |
| Geometry | Side | Auto |
| Geometry | Tolerance | 0.01 |

The floor is not set: it follows from the width and angle. It has no Passes
tab.

**Common refusals:** "2D Chamfer rides its face on a cone - it needs a
chamfer mill"; "a 45-degree chamfer takes a 90-degree cone; 'T5' has ...
degrees"; "the cone of ... is ... mm of flute, short of the ... mm depth
this face stands at".

On a closed pass from a model source, 2D Chamfer writes arcs with
circular interpolation (G2/G3) where the fit stays within the tolerance.

## Circular

<!-- catalog:examples:start -->
**Example cases**

- [2d/hole-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/hole-work)
<!-- catalog:examples:end -->

{{ <icon name="op-circular" /> }} ![Top view of concentric passes clearing a circular pocket.](../../../operation-paths.svg#Circular)

**For:** a round pocket of a given centre and radius, cut in rings, with a
flat floor or a domed one (**Vault - dome floor**). Choose it over Pocket
when the circle is a dimension, not a model face.

| Tab | Setting | Default |
|---|---|---|
| Geometry | Center X / Center Y | 0 / 0 |
| Geometry | Radius | 25 |
| Geometry | Vault - dome floor | off |
| Passes | Stepover / Stock to leave | 3 / 0 |
| Heights | Stepdown | 5 |
| Lead in / Lead out | Entry | Plunge, helix radius 1 |

A flat Circular cuts all the rings of one level in one walk at depth, with
one entry for each level, on the first ring of the **Pass starts at**
order. The link from a ring to the next is a radial feed in the cut plane,
proved clear by the ring law, so the tool does not climb and enter again at
each ring. A link that cannot be proved lifts instead, and a note on the
path names the reason. The ring radii and the arcs of each ring do not
change.

A flat Circular takes a start point and an exit point (the Geometry tab, or
a click in the viewport). Each point is read as a ray from the middle of the
circle; only its X and Y count. The first ring of the **Pass starts at**
order starts on the start ray, and each next ring starts on the opposite
ray. On the last level, the last ring cuts a full turn and then runs on, in
the cut direction, to the exit ray. A point at the middle, outside the
circle, or on a vault Circular, or on a tilted Circular, is refused by name.
With no point set, the path does not change.

With a **Perpendicular** lead-out, the last ring of each level leaves the
wall at the cutting feed, straight toward the middle of the circle, before
the tool lifts. A ring too small for the lead has no room to leave
sideways: there the tool feeds straight up out of its own cut, and the path
says so. With no lead-out set, the path does not change.

A lifted link comes back down by the Ramp or Helix that you chose. Where
that is not possible the tool plunges instead. If that plunge enters a
column that no earlier cut has cleared, the path warns with
`EntryStandIn` (counting each such plunge), and the note says "plunged into
material at the plunge feed". The warning is advisory: the post is not
held. A tool that is not centre-cutting never gets that plunge; its lifted
links come back down by a helix. A centre that is off the micron grid by a
fraction of a micron links its rings in the plane like any other.

A **Vault** floor keeps the ring-by-ring order: each ring has its own
depth ladder, and Circular climbs vertically to the **Clearance** plane set
on **Heights**, crosses there, and enters the next ring. For example,
with Top Z 0 and Clearance Z 10 mm, the transfer between vault rings
crosses at Z 10 even when the rings cut below Z 0. A "clearance plane
below the first cut level" is refused; raise Clearance before generating.

**Common refusals:** "circle radius must be positive"; "stepover must stay
within the cutter radius - the last ring could leave an uncut core".

## Thread

<!-- catalog:examples:start -->
**Example cases**

- [2d/hole-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/hole-work)
<!-- catalog:examples:end -->

{{ <icon name="op-thread" /> }} ![View of the helical tool travel around an internal thread.](../../../operation-paths.svg#Thread)

**For:** milling an internal thread with a helical thread mill. Choose it
over a tap cycle for large threads, hard materials, or a machine without a
rigid-tap spindle. The pitch comes from the tool.

**Picks:** holes, found with **Detect holes**. Tool: a thread mill (a tap
tool carrying the pitch).

| Tab | Setting | Default |
|---|---|---|
| Heights | Bottom Z | each hole's own floor (override optional) |
| Passes | Radial infeed per pass | 0.1 |
| Feeds | Climb milling | on (a right-hand thread) |

**A thread under a counterbore** is cut from the floor of the counterbore
down, in the narrower bore below it. Three cases are refused by name,
with the hole's X Y: a bore that does not run unbroken down to the
thread's floor ("thread milling cuts only a bore it can see"); a thread
that reaches into the step, where the narrow bore is less than one pitch
deep above the thread's floor; and a step that stands inside the thread's
major diameter, where the mill's teeth would cut it.

**Common refusals:** "thread milling needs at least one hole"; "a thread mill
needs a positive pitch to time its helix against"; "infeed must sit between
0 and the ... mm thread depth this pitch stands at"; "the thread at (...)
reaches into the step ..."; "the step above the thread at (...) stands
inside the thread's ... mm major diameter ...".

## Drill

<!-- catalog:examples:start -->
**Example cases**

- [2d/drill-overfeed](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/drill-overfeed)
- [2d/first-part](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/first-part)
- [2d/hole-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/hole-work)
- [2d/qa-q01-plate](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/qa-q01-plate)
<!-- catalog:examples:end -->

{{ <icon name="op-drill" /> }} ![Side view of an axial drilling stroke and retract.](../../../operation-paths.svg#Drill)

**For:** drilling, spot drilling, tapping and cycle boring with canned
cycles. **Detect holes** fills the hole list from the model; a new Drill
starts empty and refuses to generate until it has holes.

| Tab | Setting | Default |
|---|---|---|
| Heights | R plane (feed starts here) (`top_z` in MCP) | model top + 2 mm |
| Heights | Bottom Z | each hole's own floor; **Override the hole floors** to set one |
| Passes | Cycle | Auto: the tool decides (a tap taps, a boring bar bores, a drill chooses by the depth in material against its diameter); or Spot, Drill, Peck, Tap (rigid), Bore, Back bore, Tap (floating holder), Ream, Fine bore, Deep peck (full retract), Tap (rigid, chip break) |
| Passes | Peck depth | Auto (by the cycle) |
| Passes | Dwell at bottom | 0 s |

Tools: drill, tap or boring bar.

In MCP (`add_operation`, `edit_operation` and `list_operation_types`),
`top_z` is the R plane of the drilling cycles: the height where the rapid
move stops and the feed move starts, not the hole mouth. A new Drill
defaults `top_z` to 2 mm above the model top so the tool approaches clear
of the face and a tap gets run-in. If you set the R plane on the top of a
hole, CamCraft still generates and posts the operation, and adds a note
(`R plane on hole top:`) to warn that there is no approach gap or tap
run-in.

Auto measures each hole's depth from its mouth, not from the R plane. The
air between the R plane and the hole does not count. A drill takes the
Drill cycle (`G81`) to one diameter of material, the chip-break Peck
(`G73`) to four diameters, and the full-retract peck (`G83`) past that.
Choose **Deep peck (full retract)** to get `G83` on any hole, for example
in a gummy material that packs chips.

Choose **Tap (rigid, chip break)** (`chip_break_tap` in MCP) for a tap
that must break its chip in a deep hole or a stringy material. The tap
cuts one **Peck depth**, backs out of the thread and cuts on. This is
safe only on a control that keeps the spindle and the feed synchronized
while the tap backs out. Thus it is never automatic, and it needs an
entered peck depth: Auto is refused by name. Only the Fanuc post writes
it, as `Q` on `G84` after `M29 S`, and only with its **Rigid tap M29
before G84** option on. Each other post refuses the operation by name
and writes no file. The control decides how far each back-out goes (a
short distance or the R plane; Fanuc parameter 5200 bit 5). The toolpath
and the simulation show each back-out to the R plane, which is the
longer of the two.

Drilling refuses a non-finite hop height, bottom, peck or resolved bottom
by name, before it plans the pecks. A Cross Drill also checks each rapid
that enters the feed against the stock radius, and refuses a rapid that
crosses the spindle or puts the drill edge inside the stock radius.

Cross holes are live-tooling work: they need a lathe or a mill-turn with
a turret. On a mill, plasma, waterjet, laser, wire EDM or sinker EDM
machine, **Generate** refuses a Cross Drill by name ("cross holes are
live-tooling work - the mounted machine is a ... with no turret").
**Detect holes** on a mill skips a radial hole and says where it is and
what to do: "the ... mm radial hole at (x, y, z) along (dx, dy, dz) was
skipped: the machine is a mill with no turret - drill it in a setup that
faces it".

A cross drill can use a reduced-fidelity model when its mesh error leaves
a positive verification tolerance. CamCraft increases the required
stand-off, entry, reach and holder clearance to account for that error.
It also tightens the part and radial rapid checks. If the error uses the
full tolerance, import the model again at a higher step budget.

The **Bore** cycle (an expanded bore: feed in, then rapid out) needs a
spindle stop before the retract. Heidenhain, TinyG and Carvera cannot do
that, so they refuse it, with or without a dwell: "bore (G86) requires a
spindle stop before rapid retract - expanded boring is not supported by
this post; refused, not posted". Ordinary drilling stays available on
those posts. Choose another post, or another cycle.

Hole detection keeps coaxial holes in separate plates apart. Two bores
that line up across an enclosed cavity (a wall wider than the walls on each
side of it, so no straight tool reaches it from either end) are two holes,
each blind at the cavity, and not one stepped through hole across the air.

On Drill, Bore and Thread, each Start point and Exit point group has a
**Pick** button: a click on a hole writes the centre of that hole. A click
on no hole writes nothing, and the status line says so.
A Drill that taps (**Tap (rigid)**, **Tap (floating holder)**, or Auto
with a tap) refuses a hole that nothing has drilled. CamCraft reads the raw
stock inside the thread's minor circle from the top down to the tap's
lowest point, and the stock that the earlier operations of the setup leave
where the raw stock is in the way. A hole that is still closed is refused
by name, with its position, the height that stands in the way and the minor
diameter to drill: "add a drilling operation of at least the ... mm minor
diameter, deeper than the tap, before the tap". Nothing cut ahead, or a
program ahead that cannot be read, counts as not open. A setup with no
stock is never air, so only the program ahead can open the hole there.
Moving the Drill after the tap marks the tap out of date.

Drill, Bore and Thread no longer report a gouge at every move when a
blind hole has a thin floor that stands over a lower opening and the tool
fits the hole. The thin floor no longer shows the opening below as a
wall of the hole. A wall that stands in the hole, such as the flat of a
D-bore, or a model hole narrower than the declared one, still holds the
post.

**Common refusals:** "no holes to drill"; "the tip meets steel ... past the
mouth, short of the ... mm asked - ... match the depth and size to the
model"; "tap leaves no thread core"; a tap into a hole that is not drilled.

## Bore

<!-- catalog:examples:start -->
**Example cases**

- [2d/hole-work](https://github.com/NeoTech/Camcraft/tree/main/examples/catalog/2d/hole-work)
<!-- catalog:examples:end -->

{{ <icon name="op-bore" /> }} ![View of circular interpolation inside a hole.](../../../operation-paths.svg#Bore)

**For:** clearing and finishing a hole with an end mill smaller than the
hole. The **Rings** strategy cuts wide holes in concentric rings, level
by level: at each level the tool dives at the centre, radial sweeps open
each ring band, and the last ring finishes the wall. The **Helical** strategy cuts a counterbore or a hole
up to twice the tool diameter without a plunge (see below). Choose Bore
over a Drill boring cycle when there is no boring bar of the right size.

**Picks:** holes, found with **Detect holes**.

| Tab | Setting | Default |
|---|---|---|
| Heights | Stepdown (Helix pitch for Helical) | 5 |
| Heights | Bottom Z | each hole's own floor |
| Passes | Strategy | Rings (level by level) |
| Passes | Spring pass (Helical only) | off |
| Passes | Pass starts at (Rings only) | Auto |
| Passes | Stock to leave | 0 |
| Passes | Tolerance | 0.01 |

**Pass starts at** sets the order of the rings at each level. **Auto**
cuts from the centre out and ends on the wall. A hole has no inner wall,
so **Inside** is the same order. **Outside** cuts the wall ring first and
then works in to the centre. Each level still starts with the dive at the
centre.

**Common refusals:** "boring needs at least one hole"; "clearance plane
below a hole entry".

For a blind hole, the ring spacing uses the cutter's reach at the floor,
so a bull-nose does not leave an interior floor ridge. Small holes keep a
single ring when its floor bands meet. A plan needing more than 4,096
rings is refused before generation; review the hole and tool sizes.

The Bore page has an **Entry** group: plunge (the default), **Ramp** or
**Helix**. The approach ramp and helix angles cap each descent. A ramp or
helix entry works down to a hole 0.025 mm wider than the tool. An Arc
entry is refused by name.

A Bore **Ramp** entry zig-zags along the first radial sweep. An unset
entry angle means 3 degrees. A separate link angle does not steepen it.
If the sweep is too short, the path states that it substitutes a plunge
at the plunge feed; the return descent to a ring is also named in the
entry notes.

### Helical strategy

Set **Strategy** to **Helical** on the Passes tab. For each hole, the
tool moves over the hole at the clearance height and goes down to the
plunge height above the material. Then it cuts one continuous helix with
the cutter's edge on the finished wall, from there to the hole floor.
At the floor it runs one full flat circle to remove the ramp step. Then
it moves off the wall to the centre and retracts. **Spring pass** adds
a second floor circle with no extra depth. A through hole's helix
continues past the floor by the break-through.

The Heights tab calls the stepdown **Helix pitch**: the drop for each
turn of the helix. **Climb milling** on the Feeds tab sets the
direction (climb is counter-clockwise, G3). The helix uses the ramp feed
of the Lead-in tab when you set one, or else the cutting feed. When the
**Engagement** limit of the Lead-in tab is on, the helix feed and the
feed of the first floor circle are scaled to the limit, and the path
notes say so. The spring pass keeps the cutting feed. The level links of
the Lead-in tab do not apply, because the helix has no levels.

One helix clears the floor only when the inner edge of the cutter
reaches the centre. With a flat end mill, the largest hole is twice the
tool diameter (plus twice the stock to leave): a Ø6 end mill cuts holes
up to Ø12. **Detect holes** skips a wider hole and names it. Use the
Rings strategy or a larger tool for that hole.

A cutter that is not centre-cutting has an uncut core at its axis
(a quarter of its diameter, the same rule as for a plunge). The helix
cuts the hole's axis only when the wall circle stays at least that far
from it, so the smallest hole for such a cutter is its diameter plus half
its diameter (plus twice the stock to leave): Ø9 with a Ø6 end mill.
A centre-cutting tool has no such limit.

**Pass starts at** does not apply to the Helical strategy, because one
helix per hole has no ring order. Keep it at **Auto**.

Example: an M6 counterbore, Ø11 x 7 deep, with a Ø6 flat end mill and a
helix pitch of 1 mm. The tool starts the helix 2 mm above the material
(the default plunge height) and makes nine turns to the floor. Then it
cuts one floor circle.

**Helical refusals:** "the ... mm hole at (...) is too wide for one
helix with a ... mm cutter: the helix leaves a ... mm core at the floor";
"the helix in the ... mm hole at (...) descends at ... deg, steeper than
15 deg: set the stepdown (the helix pitch) to ... mm or less" (the value
is rounded down, so you can type it as shown). A helix
steeper than 15 degrees is close to a plunge. It occurs in a hole only a
little wider than the tool. "the ... mm hole at (...) is too small for a helix
with a ... mm cutter that is not centre-cutting"; "Pass starts at ... is
not available with the Helical strategy".
