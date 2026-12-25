+++
title = "Operations"
description = "The operation kinds, their settings tabs, and generating toolpaths."
sort_by = "weight"
weight = 3
+++

An operation is one machining step: a tool, an area to cut, and how to cut
it. The ribbon shows the operation groups the mounted machine can run, so a
mill document has no turning operations and a lathe document no 3D
milling. A mill-turn (a lathe with live tooling) shows both.

## Operation kinds

| Group | Operations |
|---|---|
| Milling 2D | Face, Contour, Pocket, Slot, Trochoidal slot, Slot Undercut, Trace, Adaptive, Offset, Engrave, V-Carve, Chamfer, Circular, Thread |
| Milling 3D | 3D Pocket, 3D Finish, Deburr |
| Drilling | Drill, Bore, Probe |
| Multi-axis | 5-Axis Contour, 5-Axis Parallel, Swarf, Adv. Swarf, Rotary Contour, Rotary Parallel, Rotary Offset, Rotary Flow, Rotary Guided, Multi-Axis Rough, 5-Axis Flow, Multi-Axis Contour, Multi-Axis Deburr |
| Turning | Facing, Profile Rough, Profile Finish, Groove Rough, Groove Finish, Part, Threading, Chamfer, Taper, Multi-Pass, Form, Bore |
| Plasma | Plasma Profile, Center Punch |
| Wire EDM | Wire Contour |
| Sinker EDM | Sinker Burn, Side Burn |
| Waterjet | Waterjet Profile |
| Laser | Laser Profile |

Each 3D milling kind has its own section, with its settings, defaults
and common refusals, in [3D milling operations](@/guide/operations/operations-3d.md).

Some kinds carry several strategies. The 3D kinds cover adaptive roughing
per level, waterline, parallel, scallop, radial, spiral, morph, flow,
pencil and steep/shallow finishing. Drill covers spot, drill, peck, deep,
tap and bore cycles, and **Detect holes** finds the holes in the model for
you. Milling operations can also be indexed (3+2) to a tilted plane on a
machine that can tilt.

Each 2D milling and hole kind has its own section, with its settings,
defaults and common refusals, in [2D milling operations](@/guide/operations/operations-2d.md).

## The settings tabs

An operation's page groups its settings on tabs. A kind shows only the
tabs it has settings for. 2D Contour is the exception: its page is one
column of fold groups with a status band at the top (see
[2D Contour](@/guide/operations/operations-2d.md#2d-contour)).

The tabs are:

- **Geometry:** the tool and what to cut. Pick faces, edges or loops in
  the viewport, then set containment, offset, extension and extra or open
  boundaries where the kind has an area.
  With **Source** set to Selection, the **Align WCS (3-2-1)** button shows
  only for kinds that take datum picks (a flat face, a straight edge chain
  and a vertex or bore). Rotary Flow, Rotary Guided, Multi-Axis Contour, Wire Contour,
  Sinker Burn and Sinker Side Burn take no such picks, so they show no
  button.
- **Heights:** clearance, retract, top and bottom heights, and where each
  is measured from.
- **Passes:** stepover, stepdown, stock to leave and the kind's own
  strategy settings.
- **Lead in / Lead out:** how the tool enters, moves between levels and
  leaves the cut, and the links between cuts.
- **Feeds:** spindle speed and feed rates.
- **Machine:** only on the few kinds that drive a machine function of
  their own.

Edits on a page are pending until you click **Apply** or {{ <icon name="act-generate" /> }} **Generate**.
Both are undoable with Ctrl+Z (Cmd+Z on macOS).

Each turning kind has its own section, with its settings, defaults and
common refusals, in [Turning operations](@/guide/operations/operations-turning.md).

## What a click picks

**Pick** buttons use a faint selection tint when idle. An armed button
uses the full selection colour and an outline. This marks the active pick
target. Hover a selected face, edge or corner in the viewport to highlight
its row on the Geometry tab.

Every page that takes a pick from the viewport (operation geometry,
boundaries, setup alignment, fixture mates, the work origin) follows the
same rule:

- **A face is the whole face.** Clicking anywhere on a flat face, or on a
  smooth curved wall, picks all of it, never one of the triangles the model
  is drawn with.
- **A click takes one face; a double-click takes the tangent faces.** A
  plain click picks the one face under the cursor. A double-click adds the
  faces that run on from it without a crease (a fillet and the walls it
  blends), in the same undo step as the first click. The Face mode hint
  says so: "Click: one face · Double-click: tangent faces". A box select
  takes one item for each flat or curved face. **Do not touch** follows
  the same rule: a click protects one face, and a double-click protects
  the tangent band.
- **An edge is a real model edge:** where two faces meet at a crease, or the
  open border of a sheet. The lines between the triangles inside a face, or
  around a smooth wall, are never pickable.
- **A point is a corner** where model edges meet, or the end of an open
  edge. A vertex inside a face or along a round edge is not a point.
- **Only what you can see.** A click takes the surface in front, and an
  edge or a corner only when it is visible there. Nothing behind the part
  is picked through it; turn the view to reach it.
- **Only what the page asks for.** Near a feature, a corner wins over an
  edge and an edge over a face, but only among the kinds the page takes: a
  plane is picked by a face, so it never snaps to an edge.

Edge mode picks the face between the edges when no edge is under the
cursor; Alt+click (Option+click on macOS) picks a single edge segment instead of the whole chain.
The same rule holds for picks an AI agent makes over MCP by feature id: an
id a click could not have picked is refused by name.

## Order

Operations post in the order the browser lists them. Which order to choose,
and why, is covered in [Order of operations](@/guide/check-and-post/order-of-operations.md).

## Cut recipes

A cut recipe keeps the settings of an operation that cut well, so that you
can use them again on other geometry. It holds the operation's kind, its
tool, every parameter (depths, stepdown, feeds, tabs, leads, ramps) and the
workpiece material in force. Recipes are kept in your own recipe library,
not in the document.

- **Save:** right-click an operation in the browser and choose **Save as
  Cut Recipe**. Type a **Recipe name** and click **Save**. A name that is
  already in the library asks before it replaces that recipe.
- **Apply:** right-click the **Operations** row and choose **Apply Cut
  Recipe…**. Pick a recipe, then click **Apply to Current Pick** to add the
  operation on the model or geometry that you picked before you opened the
  list, or **Apply to Stock**. The new operation is one undo step and is not
  generated until you generate it.

A recipe is refused by its name when its tool is no longer in the
document, or when its material is not the material in force; every check
of a new operation applies as well. Over MCP, `save_cut_recipe`,
`list_cut_recipes` and `apply_cut_recipe` do the same. In the open window,
an agent's `save_cut_recipe`, `rename_cut_recipe` or `delete_cut_recipe`
waits for you to allow the file write.

This recipe is not the same thing as the cut data of a waterjet or laser
tool (per material and thickness) on the
[Machines](@/guide/check-and-post/machines.md) page.

## Generating

{{ <icon name="act-generate" /> }} **Generate** computes the toolpath and checks it. An operation can be in
one of three states (shown by its browser icon):

- {{ <icon name="badge-never" /> }} **No toolpath yet:** it has never been generated.
- {{ <icon name="badge-stale" /> }} **Stale:** something it depends on (the model, the stock, the tool, the
  work offset or its own settings) has changed since it was generated.
  Generate it again.
- {{ <icon name="badge-ok" /> }} **Generated:** the cached toolpath matches its inputs.

In the desktop app, a toolpath generates in the background. While it runs,
a card at the top centre of the viewport shows **Generating** with the
operation's name, "(2 of 5)" when more operations wait their turn, the
seconds it has run, a progress bar and a **Cancel generation** button. The
card goes away when the toolpath lands, when generation is refused (the
reason stays in the **Issues** card), or when you cancel. Cancel keeps the old
toolpath and drops the operations that wait.

The window stays usable meanwhile: you can turn the view, select and edit.
If you edit, undo or delete the operation while it generates, its result is
discarded and a message asks you to generate it again, so an old
result never overwrites newer settings. **Regenerate all stale** uses the
same background worker and progress card. The batch lands as one undoable
step. **Cancel generation** stops the batch without replacing the old
toolpaths. A single Generate that you start meanwhile waits until the batch ends.

When CamCraft cannot compute a safe path for some part of an operation {{ <icon name="badge-warning" /> }}, it
does not hand you a partial or guessed one: generation stops with a
message that names the setting or the geometry at fault. Moves the checks
flag as unsafe are marked in the viewport, and a message that names a place
can be clicked to frame it.

### Failed state, progress and Cancel

A refused generation gives a fourth state, **Failed**: the operation stores the reason and the spot, shows the reason where it shows the operation's state, and never posts. See
[Reading a refusal](@/guide/reference/refusals.md) for what clears it.

While a job runs, the operation page and the progress card show how far
it is. A 3D operation shows a percentage, or "step 7" when only steps are
counted. A 2D operation shows no percentage: the card at the top of the
view shows the operation, the seconds it has run and an empty bar, and the
status line of the operation page says only "Generating". The bar fills, and
a percentage shows, only when the generator knows its total. The percentage
never goes back, and it reads 100 % only when the toolpath lands.

**Cancel generation** in the overlay stops the worker at its next check. A
cancelled job writes no toolpath and no history entry, so an operation that
was never generated stays so, and an old toolpath keeps its own word,
current or stale. Cancel also clears the jobs that wait in the queue and a
Regenerate All round. A 2D generator is stopped only at its two checks: a
cancel after the second one drops the result, but the computation may finish
in the background. Open issues of an operation, a failed one included,
also show on [The Issues card](@/guide/getting-started/first-run.md).

## Checking

- {{ <icon name="act-show-paths" /> }} **Paths** ({{ <icon name="act-hide-paths" /> }} when hidden) shows every cached toolpath at once.
- {{ <icon name="act-simulate" /> }} **Simulate** plays the program against the stock. The playback card at
  the bottom of the view has back, play or pause and forward, a timeline
  with one named segment for each operation, the time, the speed, and
  **Stop**, which leaves the simulation. Click or drag on the timeline to
  move the playhead; click an operation's name to go to its start. Hold the
  mouse over an operation's part of the timeline to read its name, its time,
  and its start and end. The times of all operations add up to the total
  time. The timeline does not count tool changes, pauses or setup changes. These
  are simulation times: they use the machine's rates, and the rapid to an
  operation counts in that operation. They differ from the estimates on the
  tool list, the operation page, the setup sheet and in MCP, which count each
  operation's own path at a 100 mm/s rapid and add 20 s for each tool change. In a
  window too short for the card, Pause and Stop stay in a small strip at the
  bottom right of the view. **Next op** (Page Down) and
  **Previous op** (Page Up) pause the playback at the start of an
  operation, with the stock that the earlier operations leave. The readout
  names the operation and the tool that cuts, with its T number. A thin
  mark on the timeline shows each tool change, and the tip of each segment
  gives the T number of its operation. When the window is too short for the playback
  controls, a small strip at the bottom right of the view keeps **Pause**
  (or **Play**) and **Stop**, so you can always stop the playback.
- {{ <icon name="tree-stock" /> }} **Deviate** compares the machined stock with the model and colours where
  material is left or where the program cut into the part. **Frame rest**
  and **Frame gouge** take the view to the worst spot of each.

The multi-axis kinds, Probe, Plasma Profile, Waterjet Profile, Laser Profile and the EDM kinds (Wire
Contour, Sinker Burn, Sinker Side Burn) each have their own reference, with settings, defaults and common refusals:
[Multi-axis operations](@/guide/multi-axis/operations-multiaxis.md),
[Probing](@/guide/operations/operations-probing.md),
[Plasma cutting](@/guide/operations/operations-plasma.md),
[Waterjet cutting](@/guide/operations/operations-waterjet.md),
[Laser cutting](@/guide/operations/operations-laser.md) and
[Wire and sinker EDM](@/guide/operations/operations-edm.md).
