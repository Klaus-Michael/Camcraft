+++
title = "Plasma cutting"
description = "The Plasma Profile operation: kerf, cut direction, leads, small holes, the plasma table and post it needs, and the refusals you are most likely to meet."
weight = 5
aliases = ["guide/operations-plasma/"]
+++

This page is the reference for **Plasma Profile** and **Center Punch** in
the **Plasma** group of the [operations](@/guide/operations/_index.md) ribbon. For
the tabs themselves and what a click picks, see that page; for what a
refusal means in general, see [Reading a refusal](@/guide/reference/refusals.md).

Lengths are in mm (inches in an inch document), feeds in mm/min (in/min).

Blue shows the operation travel; dashed orange shows approach and retract; gray shows the workpiece. These schematics are not generated NC paths and have no scale.

## The machine, the tool and the post

**A plasma table.** Plasma Profile needs a setup whose machine is a
plasma table, such as the built-in **Tormach 1300PL**; a mill, a lathe or
a mill-turn (live tooling) machine is refused ("a Plasma Profile operation is plasma cutting work;
the setup's machine is a ... - mount a plasma table first"). A plasma
table in turn takes no other kind ("... the setup's machine is a plasma
table, which cuts only plasma operations (a Plasma Profile)").

**A torch.** The tool is a plasma torch, and its diameter is the kerf
width. Anything else is refused ("a plasma profile mounts a plasma torch,
not a ... - its diameter is the kerf width"); a torch states no rpm ("a
plasma torch turns no spindle - its rpm must be 0 ...").

**A plasma post.** The **Tormach PathPilot Plasma** post serves plasma
tables, and only them. The machine check judges X/Y travel and feed
against the table, and refuses a spindle word, a tilted or turned move, or
more tools than the table carries. Z is the torch lifter: the control sets
pierce and cut height, so cutting depth and Z travel are not judged, and
the 3D stock simulation does not run for a torch. The through-cut is
judged instead by the plasma laws at the post gate (below).

## Plasma Profile

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-plasma-profile" /> }} ![Top view of torch travel from a pierce point along the lead and outer plate profile.](../../../operation-paths.svg#PlasmaProfile)

Plasma Profile takes a start point and an exit point. The pierce is at
the lead-in that lands on the start point. The lead-out and the torch off
are at the exit point. A pick that a plasma law cannot hold is refused by
name.

### Stored torch recipes

A plasma torch can store cut-data recipes by material and exact plate
thickness. Each recipe states its cut feed and kerf. It can also hold cut,
pierce and transfer heights, pierce delay, puddle-jump percentage and dwell,
amperage, arc voltage, pierce capacity and an edge-start flag. Blank
optional values mean the controller's own table; no cut-chart values are
supplied or inferred.

Recipes enter through a project, a tool library or an MCP tool definition.
The tool editor preserves them but has no recipe editor yet. **Stored
recipes do not set operation parameters, toolpaths or posted output yet.**
Continue to set the operation or controller table explicitly.

A bad recipe is refused by tool name. Thickness, kerf and feed must be
positive. Duplicate material-and-thickness entries are refused. A plate
thicker than the stated pierce capacity requires an edge start. Material
alone never selects a thickness recipe, and no nearest thickness is used.

### Operation settings

**For:** cutting parts out of flat plate: one through-cut per contour,
with the kerf offset to the waste side, arc leads, holes before the
outline that frees the part, and a slower centre-pierced cut for small
holes.

**Picks:** the closed contours and open runs to cut, on the Geometry tab.
Without picks it cuts the model's through-silhouette. A closed contour is
cut with the kerf on the scrap side; an open run is cut on its centre
line, with no kerf side and no leads.

| Tab | Setting | Default |
|---|---|---|
| Geometry | Kerf width | Torch: the torch's diameter |
| Geometry | Compensation | In computer (offset path); or In control (G41/G42) |
| Geometry | Direction | Outer CW, holes CCW; or Reversed: outer CCW, holes CW |
| Heights | Clearance (torch off) | 25 above the stock top |
| Heights | Top of plate / Bottom of plate | model top / model bottom |
| Heights | Pierce height / Cut height | Controller (blank) |
| Passes | Small hole below | 32 |
| Passes | Small hole feed | 65 % |
| Passes | Overburn | 0 |
| Passes | Hold with tabs | off |
| Lead in / Lead out | Lead-in length / Lead-out length | 5 / 3 |
| Feeds | Cut feed / Pierce delay | AutoFS (blank: the controller's material table) |

**Kerf.** The path is the torch centre: every lit move stands half the
kerf off the part on the waste side. **In control** posts the part
outline with G41/G42 and lets the control offset it; it needs straight
leads at least the kerf radius long.

**Direction.** The default runs outer contours clockwise and holes
counter-clockwise, so the arc's square edge falls on the part and the
bevelled edge on the scrap. **Reversed** swaps both, and the path says so.

**Leads.** Arcs on the scrap side. A lead with no room beside the part is
shortened, and the path names it ("lead-in shortened to ... mm - the
stated ... mm found no room beside the part"). The room is tested along
the whole lead, chord by chord, so a thin neighbour part between two
points of the lead is never crossed: the lead is shortened, or refused by
name when no length fits. The same test holds for waterjet and laser
leads, the small-hole lead-in and the pierce line.

**Small holes.** A hole under **Small hole below** across, or under 1.5x
the plate thickness, leads in from near its centre, takes no lead-out
(the **Overburn** runs past the start instead) and is cut at **Small hole
feed** of the cut feed.

**Tabs.** **Hold with tabs** leaves uncut gaps of **Tab width** that hold
a part in the plate, so that it cannot tip up into the torch.
**Automatic tabs** lays a count of tabs, or a tab each spacing, evenly
around each outer contour, clear of sharp corners. With a spacing, no
cut between two tabs is longer than the spacing: if a tab must move off
a corner, CamCraft adds one more tab. A tab position holds
the contour nearest its X, Y. A contour override gives the contour
nearest its point its own automatic tabs, or none. A tabbed contour is
cut in stretches: the torch goes out at each tab and is struck again
after it, with straight leads. A tab on a small hole, or on a contour
with a start or exit point, is refused by name. Each stretch takes the
lead lengths of its contour, the lead override included; a lead style
that would run over the tab is laid square to the cut. With an edge
start, each stretch starts off the plate edge on its own, and a stretch
that no straight path from the plate edge reaches is refused by name.

**Suppressing one automatic tab.** The tab rows of the Passes tab show
**Suppress an automatic tab** while a contour has automatic tabs. Give it
a point: the automatic tab whose gap middle stands nearest that point, within
the tab width plus the kerf radius, is left out, and the other tabs keep
their places. **Remove suppressed tab** takes the point away again. A point
that names no automatic tab, two points that name the same tab, a
point that is not finite and a suppression on an operation with no
automatic tabs are refused by name. MCP `edit_operation` sets the list with
`{"tabs": {"suppress": [[x, y]]}}` and clears it with an empty list.

**Moving the automatic tabs.** **Automatic tabs start offset** (Passes
tab, shown while a contour has automatic tabs) moves the first automatic
tab of each contour this far along its cut, counter-clockwise, from the
middle of the contour's longest edge. The other tabs follow at the same
pitch, and the count does not change. The offset wraps around the
contour, and each tab still moves off a sharp corner or a manual tab as
before. 0 (the default) lays the tabs where they always were. A value
that is not a number, a negative value, a value over 100000 mm, and an
offset with no automatic tabs are refused by name. MCP `edit_operation`
sets it with `{"tabs": {"start_offset": 10}}`.

**Corner loops and overcut.** Each outside corner that turns the cut by a
stated angle or more can get a loop in the scrap, as a triangle or as an
arc: the cut runs straight on past the corner, turns in the scrap and comes
back onto the next edge, so that the torch does not slow and dwell on the
part at the corner. **Overcut** cuts each closed contour on past its start;
the lead-out leaves from the end of the overcut. Both are set through MCP
(`corner_loops` with `min_angle`, `size` and `shape`, and `overcut` in mm);
the Passes tab does not show them. Each loop is tested against the part and
its neighbours grown by the kerf radius. A loop with no room is shortened
(four tries in all, the stated size first), and the path notes say so; if no try fits, the operation
is refused by name. The path note gives the largest reach of the loops
laid: check it against the plate edge and the clamps. Both are refused with
**In control** compensation. A tabbed contour takes no loop and no
overcut, and a small hole takes no loop (a small hole keeps **Overburn**).
A plasma exit point must be at or
past the overcut.

**Path rules and action points.** Rows on the Passes tab and the Lead in /
Lead out tab show and edit rules that change the feed along the cut. Each
rule is a switch row; its rows show only while it is on, and a feed factor
shows as a percent of the cut feed.

- **Lock THC on small holes** holds the torch height control on small
  holes.
- **Corner rule:** a corner under **Corner under angle** is cut at **Corner
  feed**, from **Corner before** ahead of the corner to **Corner after**
  past it, with an optional **Corner THC lock**. **Corner dwell** (off by
  default) stops the lit torch at each such corner for **Corner dwell
  time**, 0.001 to 60 s. The Tormach PathPilot plasma post writes
  `G4 P<seconds>` there; a post that cannot write a dwell refuses it by
  name. A corner dwell does not combine with corner loops.
- **Cut end rule:** the last **Cut end distance** of a cut runs at **Cut end
  feed**, with an optional lock.
- **Lead-in rule** (Lead in / Lead out tab): the lead-in runs at **Lead-in
  feed**, with an optional lock.
- **Action points:** **Add action point** gives a point (X, Y), a length, a
  feed factor, a THC lock and an optional signal name (A-Z, 0-9, `_`). The
  point acts on the stretch of the cut nearest its position, for its
  length. At most 256 points are kept; **Remove action point** deletes one.

The rules need the computer's kerf offset, not G41/G42. Apply commits them
as one undoable edit.

**Heights and feeds.** One through-cut at the plate top; there are no
depth steps. Blank heights, feed and pierce delay are left to the
controller (AutoFS); a stated one must be positive ("a stated feed must
be positive - leave it blank for the controller's").

**The plasma laws.** Generation refuses any lit move whose kerf would
reach the part, and any edge the kerf can never reach. At the post gate,
cut order and cut crossing refuse; a kerf crossing and a tip-up warn,
named on the line:

- "contour C...: move ... would carry the kerf into the part near X... Y...
  - refused";
- "contour C...: the torch never comes within a kerf of the part edge near
  X... Y... - a slot, notch or keyway narrower than the kerf (... mm) is
  bridged by the offset, not cut; widen it past the kerf or use a narrower
  kerf";
- "cut order: contour C... is cut after contour C..., which encloses it -
  a hole after its outline (or an island after its hole) cuts into a part
  already freed";
- "cut crossing: contour C...'s cut crosses contour C...'s - the kerf runs
  through a part already cut";
- "kerf crossing: contour C... comes within a kerf of contour C...'s cut -
  the torch height control can dive into the open kerf".

The two warnings do not hold the post. Verify lists each one as a finding
of the kind `plasma_kerf_crossing` or `plasma_tip_up`, with
`blocks_post: false`. The same text is in the operation's warnings. Read
them before you post: a clean verify result does not mean that there are
no plasma warnings.

**Common refusals:** "plasma profile: no contour to cut"; "picked contour
... crosses itself - a cut path cannot cross its own kerf"; "picked
contour ... has no area (a zero-length or collinear ring) - there is
nothing to cut around"; "control compensation (G41/G42) needs a straight
lead-in of at least the kerf radius (... mm) - the control builds the
offset over it; the lead-in is ... mm"; "the clearance plane (...) must
stand above the cut plane (...)"; "plasma profile: the plate's bottom
(...) stands above its top (...)".

## Center Punch

<!-- catalog:examples:start -->
**Example cases**

No catalog case yet.
<!-- catalog:examples:end -->

{{ <icon name="op-center-punch" /> }} ![Top view of the head at the centre of each small circle, with one mark at each centre and no mark in the large circle.](../../../operation-paths.svg#CenterPunch)

Center Punch marks the centre of each hole that is too small for a clean
pierce. A drill follows the mark later. The operation cuts nothing.

- **Geometry.** Pick the circles, or use the model: each closed circle of
  the model's outline is a candidate. **Minimum diameter** and **Maximum
  diameter** make a band. A circle with a diameter in the band gets one
  mark at its centre. Other circles and other contours get no mark. If no
  circle is in the band, the operation is refused by name.
- **Dwell.** The time of each mark, from 0.001 s to 60 s.
- **Mark with.** **Torch** fires the torch for the dwell: the post writes
  `M200`, `M209 P<dwell>`, `G15`, `G16` and `M205`, with no cutting move.
  **Marking head** uses the second head of the machine. The machine file
  states that head (see [Machines](../../check-and-post/machines/)). The
  post sends the torch to the mark minus the head's offset, and writes
  the head's on code, `G4 P<dwell>` and its off code. The torch does not
  fire.

Put Center Punch before the cuts of its setup. The program posts in the
order of the tree. A Center Punch that is after a Plasma Profile is
refused by name at the post gate: the cut has freed the part, so a later
mark is not safe.

The machine check judges where the torch goes for each mark, with the
head's offset applied. A mark that puts the torch outside the X or Y
travel is refused by name. A marking head that the machine file does not
state is refused by name too.

Waterjet and laser setups do not have this operation yet.
