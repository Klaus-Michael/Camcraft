+++
title = "Troubleshooting"
description = "Find the message you see, learn what it means and how to fix it."
weight = 4
aliases = ["guide/troubleshooting/"]
+++

<!-- Maintainers: every `### ` heading holds the message(s) as backticked
spans. Text between angle brackets and `...` are placeholders. Each
remaining fragment of 8+ characters must still appear in the sources under
crates/ - the test crates/app/tests/docs_troubleshooting.rs fails on a stale
one. Never write a message here that was not copied from the code. -->

This page is organised by what you see. Find the message (or its start; the
parts in angle brackets are filled in with your operation, tool or numbers),
read what it means, then follow the fix. For the rules behind the
refusals, see [Reading a refusal](@/guide/reference/refusals.md).

## The app will not open a window

### `no GPU adapter could render to this window`

**Means.** CamCraft draws with the graphics card, and none of the adapters
it tried could present to the window. The message goes on to list what was
tried and what was skipped.

**Causes.** An old or missing graphics driver; a remote desktop or virtual
machine with no GPU; a driver that works on one graphics backend only.

**Fix.**
1. Update the graphics driver and start the app again.
2. Pick a backend: start CamCraft with `--gpu-backend dx12`, `metal`,
   `vulkan` or `gl`, or set the environment variable `CAMCRAFT_GPU_BACKEND`
   to one of them. The flag wins over the variable.
3. If one card is wrong, name the one you want with `--gpu <part of its
   name>` (or `CAMCRAFT_GPU`).

### `unknown GPU backend '<name>' (expected dx12, metal, vulkan or gl)`

**Means.** The backend you asked for is not one of the four. CamCraft
refuses by name rather than silently picking another.

**Fix.** Correct the spelling in `--gpu-backend` or `CAMCRAFT_GPU_BACKEND`.
A flag with no value (`--gpu-backend needs a value ...`, `--gpu needs an
adapter name ...`) is refused the same way: give it one.

## The desktop freezes or restarts when CamCraft opens (Linux, two GPUs)

**Means.** You have more than one graphics card, and CamCraft drew its
window on a discrete card that has no monitor plugged in, while your
monitors are on the other card (often the one built into the processor).
Some Wayland desktops fail to take the picture from a card that drives no
monitor. It was seen with KDE Plasma 6.8 and an Intel Arc card on a desktop:
the desktop logs `Vulkan device lost` and can crash, which closes every open
window. Other programs on the same card do the same, for example `vkcube`,
so the cause is the desktop and the graphics driver, not CamCraft.

The log (`camcraft.log`) says which card was used. When a second card was
available it also holds a line that starts `gpu: drawing on the discrete`.

**Fix.** Pick the card your monitors are plugged into:
1. Start CamCraft with `--gpu <part of its name>`, for example
   `--gpu "UHD Graphics 630"`, or set `CAMCRAFT_GPU` to the same text. The
   names are in the `gpu: seen` lines of the log.
2. Or run it through X11 instead of Wayland, which keeps the discrete card:
   `env -u WAYLAND_DISPLAY WINIT_UNIX_BACKEND=x11 camcraft`.

## GPU compute falls back to the CPU

The log can report `uncaptured GPU error` or `GPU compute device lost`.
The shared compute device then stays disabled for the rest of the process.
CamCraft keeps the first failure reason, logs it once, and uses the CPU
path for later stock-cut calculations. It does not repeatedly recreate
the failed compute device.

To start with compute disabled, set `CAMCRAFT_GPU_COMPUTE=off` before
starting CamCraft. This does not select the adapter that draws the window.
A compute fallback is not recovery from every graphics driver failure:
if the window cannot render, use the window troubleshooting steps above.
The CPU fallback does not bypass verification or establish machine safety.

## Posting

All of these appear in the **Post refused** window; nothing was written to
the file.

### `no operations to post`

**Means.** The document has no operation to write.

**Fix.** Add an operation, then generate it and post again.

### `no operations to post: every operation is suppressed`

**Means.** There are operations, but every one is switched off, so the
program would be empty.

**Fix.** Un-suppress the operations that should be in the program.

### `<operation>: no toolpath yet - generate it first`

**Means.** The operation was never generated, so there is nothing to post.

**Fix.** Select the operation and click **Generate**, then post again.

### `<operation>: inputs moved since generation - regenerate before posting`

**Means.** The operation's toolpath is out of date. The model, stock, tool,
work offset or the operation's own settings changed after it was generated.
The operation page shows the same state as `Stale`, with its reason.

**Fix.** Select the operation and click **Generate**. To find every stale
operation, look for `Stale` on the operation pages. A same-named tool
loaded from a tool library file also makes the operations that use it
stale: regenerate them.

### `<operation>'s tool '<tool>' is gone; ...` / `... - fix the tool before posting`

**Means.** The tool the operation was built with was deleted, is no longer
a tool, or cannot cut this kind of operation (the message names what the
operation needs). Regenerating would not help, so the post is blocked by
name.

**Fix.** Open the operation, pick a suitable tool on its Geometry tab (or
re-add the tool), and **Generate** again.

### `<operation>: tool <n> is not in the library`

**Means.** The operation's tool number is not in the document's tool
library.

**Fix.** Add the tool, or pick another one for the operation, then
regenerate.

### `post blocked - <operation>: <n> warning(s): ...`

**Means.** The operation's own checks found something unsafe in its
toolpath. The flagged moves are marked in the viewport. The rows below
explain the common warnings.

**Fix.** Read the warnings, fix the setting or geometry each names, and
regenerate.

### `gouge: program cuts below the model in <n> cell(s), worst ...`

**Means.** Simulating the whole program found material removed from the
part, in a number of grid cells, with the worst depth and where.

**Causes.** A stock-to-leave that is too small or negative; a tool too big
for a corner; stock or model placed wrongly relative to each other; an
earlier operation's toolpath that cuts into the finish surface.

**Fix.**
1. Run **Simulate** and **Deviate** to see where.
2. Fix the operation that cuts there (check its stock to leave, tool and
   depths) and regenerate it.
3. Post again.

### `stock sim did not judge this program: ...`

**Means.** The stock simulation could not check the program, so CamCraft
cannot say it is safe. When no other check covers the operations either,
the post is refused rather than passed unjudged.

**Fix.** Read the reason after the colon. Typical reasons are missing
stock (see the `no stock yet` entry below) or an operation without a fresh result: set the stock, regenerate
the named operations and post again.

### `<operation> carries no generator-time verify verdict`

**Means.** The operation's toolpath was generated without the safety check
that runs at generation, so nothing judged it.

**Fix.** Regenerate the operation.

## Operations go stale after an update

A new build can fix a defect in a toolpath generator. When such a fix
changes the toolpath, each cached toolpath that a project saved before the
fix reads stale once. Generate those operations again before you post. An
old wrong move can then never post silently.

## Verify warnings (collisions)

These show on the operation page and in the viewport, and block the post.

### `shank/holder at move <n> collides with the uncut stock` (or `... the part or an island`)

**Means.** The tool's shank or holder reaches into material at that move:
the tool is too short for the depth, or the holder is too wide for the
space.

**Fix.** Use a longer tool or more stickout (**Tools**, the tool's
holder and length), a slimmer holder, or a shallower step-down, and
regenerate.

### `holder body at move <n> rubs the <part or uncut stock> - <x> mm short of clearance`

**Means.** The holder comes within less than its clearance of the part or
uncut stock.

**Fix.** The same as above: more stickout or a smaller holder.

The NC simulation of an external program (a program that CamCraft did not
generate) reads the tool as it is installed too: its stick-out, its drawn
neck and its holder body, judged against the part, not a plain cylinder.
So a holder collar that strikes the part in such a program is reported
as a body finding of the simulation, and is not a silent pass.

### `rapid move <n> travels through stock (below the clearance plane, or at it below the stock top)`

**Means.** A fast move would run through stock instead of above it. The
move is under the clearance plane, or it is at the clearance plane and the
plane itself is inside the stock. In the second case the operation also
carries the note `Clearance in stock: ...` with the heights.

**Fix.** Raise the clearance height on the operation's Heights tab to the
stock top or above, and regenerate. Facing the stock down in an earlier
operation does not fix a clearance plane that is inside the stock: the
first move of the operation still has to clear the stock as it was at the
start (see the first-rapid entry below).

The NC simulation of a posted or external program cuts the stock in program
order and judges each rapid against the stock that the earlier moves leave,
so a rapid into stock that is not cut yet is found there too. A rapid that
the check could not reach within its budget reads "rapid move <n> was not
judged (station budget spent)". That is not a pass.

### `tool meets the part on rapid move <n>`

**Means.** The tool, its shank or its holder touches the finished part
on a fast move. The move can be a lift or a drop, not only a traverse.
This is not the stock message above: the clearance plane can be correct.
The diagnostics show the part rapids in their own group, apart from the
stock rapids, each with its move number. MCP `verify` reports the kind
`rapid_in_part`. The finding blocks the post.

**Fix.** Select the named move in the viewport. Move the entry or the
link away from the part, raise the retract or clearance height, or use a
shorter or slimmer tool assembly. Then regenerate.

### `the first rapid (move <n>) comes from an unknown X/Y at the clearance height Z<h>, under the <stock|fixture> top at Z<t> - raise the clearance height above Z<t>`

**Means.** After a tool change the machine does not know where the tool
stands across the table. It first goes up or down to the clearance height,
and then moves across to the start of the operation at that height. That
move can pass over any part of the stock or any fixture. (The Haas post
goes up to the machine's safe height instead when the machine file states
one, and comes down at the start of the operation. The check is the same.)
Here the clearance
height `Z<h>` is lower than the top of the stock or of a fixture (`Z<t>`),
so the move could run into it. The check reads the whole stock as it was
at the start and every fixture in the setup, wherever they stand, because
the place the tool comes from is not known. On a tilted (3+2) operation
the heights are measured along the tilted tool, from the origin of the
tilted plane.

**Fix.** Raise the clearance height on the operation's Heights tab above
`Z<t>`, and regenerate. This also applies to an operation in a pocket that
an earlier operation already cut: its clearance height must still clear
the top of the stock as it was at the start, and the top of each fixture.

Posting and **Verify** read this check again against the fixtures and the
stock as they stand now, without a regenerate. A fixture that you add or
raise after Generate is caught at the post, and a fixture that you move
clear of the first move no longer holds it. Where that new read cannot
finish, or cannot judge the machine table, the verdicts of the last
Generate stay, and the post line says so. The operation page shows the
verdict of the last Generate until the operation generates again.

### `the first rapid (move <n>) comes from an unknown position at the clearance height <h> mm, under the <stock|fixture> top at <t> mm (both measured along the tilted tool axis) - raise the clearance height by at least <d> mm`

**Means.** The same check as the entry above, on a tilted (3+2) operation.
The heights are measured along the tilted tool. `<h>` is the clearance
height as the operation sets it, and `<t>` is the highest corner of the
stock or of a fixture, measured the same way. The highest corner is on the
side that the tilt lifts, so it can be higher than the top of the stock
when the stock is upright.

**Fix.** Raise the clearance height on the operation's Heights tab by at
least `<d>` mm, and regenerate.

### `<shank|holder|spindle housing|rapid|flute> at move <n> strikes a fixture`

**Means.** The tool, holder or a rapid hits a vise, clamp or other fixture
in the setup. The check uses the tool as it is installed: the stick-out,
the drawn neck and the holder body. The NC simulation of a posted program
judges the same installed shape against the fixtures.

**Fix.** Move or resize the fixture on the setup's Fixtures page, or change
the operation so it keeps clear (a longer tool, a different approach), and
regenerate.

### `spindle housing not checked against the workholding: <machine '<model>'> states no spindle body diameter and length (<operations>) - only the tool, shank and holder were checked`

**Means.** The setup has workholding, and the fixture check ran without the
spindle housing, because the machine file states no size for it (or no
machine is mounted: the line then says "no machine is mounted"). The tool,
the shank and the holder were checked. CamCraft never assumes a housing
size. The verification report and the NC simulation both give this line.
It is a "not judged" line, not a pass.

**Fix.** State the spindle body diameter and length on the machine's head
(`body_diameter` and `body_length` in the `.mch` file), or mount a machine
that states them, and verify again. Until then, check the clearance between
the spindle housing and the workholding at the machine.

### `spindle head above the nose not checked against the workholding: <machine '<model>'> states the spindle nose only (<operations>) - the tool, shank, holder and spindle nose were checked`

**Means.** The setup has workholding, and the machine file states only the
spindle nose (`body_nose_only: true`). The fixture check judged the tool,
the shank, the holder and the nose, but not the wider spindle head above
the nose. The Tormach PCNC 770 and PCNC 1100 files give this line: Tormach
publishes their nose size, but not the full shape of the head. It is a
"not judged" line, not a pass.

**Fix.** Check the clearance between the spindle head and tall workholding
at the machine. If you know the shape of your head, state a body that
contains it in your own copy of the machine file and remove
`body_nose_only`.

### `flat or bull-nose rest unmeasured from move <n>`

**Means.** The Envelope verifier checked straight, upright flat end mill or
bull-nose cutting moves against the model solid for gouges (arc or tilted
moves fail closed as gouges), but it did not measure remaining stock for
those cutters. It measures it for a 3D Finish Waterline at its stated
Stepdown; you still see this warning there when the model has more faces
than the check samples, or a face looking down inside the levels. MCP
`verify` reports this as kind `rest_unjudged`.

**Fix.** Because unmeasured remaining stock is never treated as zero, this
warning holds the post. Use a ball-nose cutter for Envelope finishing
operations, or check the operation mode and tool kind before posting.

### `<mm> mm left near move <n> where the flat or bull-nose cannot form the model (a corner tighter than the cutter)`

**Means.** A 3D Finish Waterline with a flat end mill or bull-nose leaves
stock the cutter cannot reach: posed to touch the model there, it would
cut into a neighbouring face. The usual cause is an inside corner with a
smaller radius than the tool. The number is the worst stock left, measured
from this operation's cuts. MCP `verify` reports this as kind
`rest_unformed`.

**Fix.** The warning holds the post, even when a later operation would take
the corner. Use a tool whose radius is no larger than the corner's.

## Machine limits

### `machine <name>: <n> limit problem(s): ...`

**Means.** The program asks for more than the mounted machine states it can
do. Each problem is named. Two you will see often:

- `<operation>: tool <n> runs <rpm> rpm, above the machine's <max>` (or
  `below`): the spindle speed is outside the machine's range.
- `<operation>: move <i> reaches <v> in <axis>, the stroke is <lo>..<hi>`:
  a move goes past the end of an axis.

**Causes.** The program really is outside the machine's range, or the
machine file's number is wrong.

**Fix.**
1. For rpm, change the operation's spindle speed (or the tool's).
2. For a stroke, move the work offset or the part so the move stays inside
   the stroke, or choose another machine.
3. If the machine file's number is wrong, correct it in the machine
   editor against the machine's manual.

## Stock, setups and fixtures

### `(unresolved: no stock yet - set it up in Setup > Stock)`

**Means.** The operation needs stock to compute against and the setup has
none.

**Fix.** Go to Setup > Stock and define the stock (see
[Setups](@/guide/set-up/setups.md)), then generate again. The vise dialog says
the same in other words: a vise grips the stock, not the imported model.

### `the stock reaches <n> mm into the fixed jaw - place the vise against the stock first`

**Means.** The vise and the stock overlap, so the vise cannot be placed.

**Fix.** Move the vise clear of the stock (or fix the stock's size or
position on the Stock page) and place it again.

### `the stock band around the part ... is narrower than the tool (<d> diameter, <leave> stock to leave per wall): no cutter position fits.`

**Means.** A stock-source 2D Pocket, 2D Adaptive or 2D Offset around kept
part material cannot place the cutter anywhere in the stock strip after area
controls and stock to leave. On a rectangular stock-and-part band, the
message includes `(minimum side width <w>)`; curved, concave or multi-island
bands omit that width. All lengths are in document units.

**Fix.** Use a smaller tool, increase the stock margin on Setup > Stock,
reduce stock to leave, or cut the outside of the part with a **2D Contour**
instead.

## Tools

### `tool '<tool>' states no lathe orientation (1-9) - set it in the tool editor`

**Means.** A lathe tool has no insert orientation, so CamCraft cannot tell
which corner is touched off.

**Fix.** Open the tool in the tool editor and set its lathe orientation to
the number 1 to 9 that matches the insert.

### `holder not set: <reason>` / `holder profile not set: <reason>`

**Means.** The holder you drew, imported or picked from the library was not
accepted. The reason follows. For a library holder it can be
`a Ø<d> mm shank does not fit - the holder takes <sizes>` or
`there is no holder '<name>' in the holder library`; for a tool body,
`the tool body reaches into the flutes`.

**Fix.** Choose a holder that takes the tool's shank, or correct the
profile so it starts at the end of the shank, and apply it again. The
tool keeps its holder cylinder until a profile is accepted.

## The program is not written

### `cannot write <path>: <reason>`

**Means.** The NC program could not be saved to the place you chose.
Nothing was posted.

**Causes.** The folder does not exist or is read-only, the file is open in
another program, or the disk is full.

**Fix.** Close the file elsewhere, pick a folder you can write to, and post
again.

### `<operation>: no post resolved for its setup`

**Means.** The operation's setup has no post processor.

**Fix.** Open the setup's Post page and choose a built-in post, or load a
`.cps` post script with **Load post (.cps)**.

## Importing a model

### `file is empty`

**Means.** The file you chose has no content.

**Fix.** Re-export the model from your CAD program and import the new file.

### `corrupt STL: <reason>` (also `corrupt OBJ: ...`, `corrupt STEP: ...`)

**Means.** The file could not be read as the format its extension claims.
The reason after the colon says where it went wrong. Nothing was imported.

**Causes.** A file cut short by a failed copy or download; a file renamed
to another extension; an export that wrote something other than a model.

**Fix.** Re-export from the CAD program, and check the file opens there.

### `STEP model not meshed: <reason>`

**Means.** The STEP file was read, but CamCraft could not make a mesh of
one body that stays within the import tolerance. The reason names the body
and what stopped the mesh. Nothing was imported: a mesh that is off its
tolerance is never used for a toolpath.

**Causes.** Most often a limit of the mesher, not a fault in the file. For
example `face 0 capped at 2.702e-1 mm sag, tolerance 5e-3 mm` says that the
mesher stopped refining face 0 while its triangles were still 0.27 mm off
the surface, and the import needs 0.005 mm. Other reasons name a body that
is too large for the tolerance, or a mesh that does not close.

**Fix.** For a face or an edge that was `capped`, export that surface or
curve again in a simpler form (for example as a degree 3 B-spline), or
import an STL of the part. For the other reasons, re-export the model, or
import an STL.

### STEP curve subdivision refused

**Means.** An edge or swept curve is discontinuous, produces non-finite
points, or exceeds the bounded evaluation budget. The message names the
edge and shell, or the swept face. CamCraft stops that import instead
of spending unbounded time subdividing it.

**Fix.** Repair or re-export the source geometry. A joined B-spline knot
can be valid; an actual jump cannot be made safe by a coarse tolerance.

A shell that lists the same face more than once is refused when the
shell is read, before any face is meshed. The message names the face, for
example "face #53 is used twice". Fix the source model; do not widen a
tolerance to get past it.

### `open sides inside the sheet: the free edges of <the faces> run side by side within <d> mm, not stitched (a crack in the mesh)`

**Means.** A note, not a refusal. A surface model (a sheet, not a closed
solid) has two faces whose open edges run side by side but are not
joined: a crack inside the sheet. The note names each pair of faces once
(the first eight, then "and N more") and the widest gap. The sheet is
imported as before. A very large sheet gets "the free edges of the sheet
were not checked for gaps between its faces" instead.

**Fix.** If the crack matters to the toolpath, stitch or sew those faces
in the CAD program and import the file again.

### `the partial mesh left out no face, though the strict mesh left one out: the missing faces cannot be named`

**Means.** A solid could not be meshed closed, and CamCraft could not name
the faces that stay open. It refuses the import rather than give a model
with a hole that no message points to.

**Fix.** Repair or re-export the solid in the CAD program.

### STEP import refused for a vertex off its edges

**Means.** After healing, the solid still has an endpoint gap larger than
the import limit. The limit is 0.001 mm when the file states no tolerance;
a file that states one gets that tolerance, within 0.001 to 0.01 mm. The
refusal states the limit it used, gives the gap and the
coordinates of the worst-gap vertex in millimetres, for example
`vertex (40.000000, 40.000000, 60.500000) mm`, so you can find it in the
CAD program.

**Fix.** Repair or re-export the model at that vertex.

Some files are read with less trouble than before. A solid is no longer
refused when the kernel ends a made curve on a face a rounding short of
its edge (a Fusion ellipse edge on a corner radius). A file whose curved
edges lie off their surfaces and that states a tolerance can be meshed
once more at a coarser tolerance than the one asked, as far as its edge
gaps allow. That model has reduced fidelity, and the checks treat it so;
a file that cannot be meshed even then is refused, and the message names
the tolerance asked. Cancelling a STEP read
now also stops inside the curve making of a face with many edges.

### model '<model>' was `imported incomplete - <hole> - so it has walls missing and no gouge check against it can be trusted; ...`

**Means.** The model loaded for inspection, but a closed STEP shell has
missing walls after meshing. The model page and import status name the
hole. Every operation on the model is refused at the post because no
gouge check against it can be trusted.

**Fix.** Re-export the model or import a sound STL. A higher facet budget
addresses coarse surfaces, not these missing walls. Tool-body and fixture
imports still refuse such shells instead of loading them incomplete.

### `unsupported file type: <ext>`

**Means.** CamCraft reads STEP, STL and OBJ files; this extension is none
of them.

**Fix.** Export the model as STEP (best, it keeps exact surfaces), STL or
OBJ.

### `'<ext>' import is not supported yet; import a STEP, STL, or OBJ file instead`

**Means.** IGES files (`.iges`, `.igs`) and native CAD files (for example
`.sldprt`, `.f3d`, `.ipt`, `.iam`, `.catpart`, `.prt`, `.3dm`, `.sat`) are
refused by name: CamCraft has no reader for them. The desktop app has a
**cadmpeg program** row in **Settings > Tools and import** for a converter
from native files to STEP, but no native format is converted through it yet.
In the browser build, the same files are refused before the import starts.

**Fix.** Re-export the model from your CAD program as STEP.

### `model exceeds the import limit`

**Means.** The model has more facets than an import may hold.

**Fix.** Export a coarser mesh, or a STEP file (it is tessellated to a
budget on import).

### `imported mesh contains non-finite coordinates`

**Means.** The file holds a coordinate that is not a number, so the model
cannot be trusted.

**Fix.** Repair or re-export the model in the CAD program.

### `the STEP file states no length unit`

**Means.** The STEP file has no length unit in its unit contexts.
CamCraft does not read the model in a guessed unit, because a wrong guess
makes the part 25.4 times too large or too small.

**Fix.** In the desktop app, choose the unit in the **Length unit**
question that the import shows. A script or an MCP client imports the file
again with `units` set to `"mm"` or `"in"`. For a tool holder or a fixture,
export the file again with its unit stated. CamCraft does not keep the
answer: the next import of the file, including the import that follows a
change to a linked file, asks again.

### `the file states two length units (<a> mm and <b> mm per unit)`

**Means.** A STEP file declares more than one length unit and they
disagree. CamCraft refuses rather than guess your part's scale.

**Fix.** Re-export the STEP file with a single length unit. A file in
inches that arrives 25.4 times too small or large was exported without a
stated unit: check the size on the model page and re-export in millimetres.

### A machining mesh is refused or retried

A machining mesh is the surface that gouge checks read. If its measured
deviation from the model exceeds the requested tolerance, CamCraft retries
it once at half the chord, keeping every acceptance check, and records the
finer chord in the mesh report. Deviation on spline and revolved faces is
measured by orthogonal projection, and the bound covers the surface between
sample points, not only the sample points. A mesh whose bound still exceeds
the tolerance is refused by name. Re-export a model with simpler faces, or
accept a looser tolerance only if the part allows it.

### `Reduced fidelity: surfaces are approximated to within <tolerance>`

**Means.** The STEP model was tessellated more coarsely than the usual cap
to stay within the facet budget, and the model page says so.

**Fix.** If you need tighter checks, raise the **STEP facet budget** on the
model page and import again. Where a face hit the refinement evaluation cap,
or a curved face could not be measured, a larger budget does not help:
export the model again, or import an STL.

### `<operation>: model '<model>' was imported at reduced fidelity (...) and this kind of operation cannot be verified against it; ...`

**Means.** The operation's safety checks need a finer model than the one
imported, so the post is blocked rather than passed unjudged. A related
form ends `imported too coarsely to verify; re-import with a larger STEP
facet budget`. Two other forms name their cause: `imported too coarsely to
verify because a face hit the refinement evaluation cap` and `imported too
coarsely to verify because a curved face could not be measured`. The cause
is kept with the model through edits, undo and the project file.

**Fix.** Do what the message says. For the general form, re-import the model
with a larger **STEP facet budget**, then regenerate. For the evaluation cap
or an unmeasured curved face, a larger budget does not help: export the
model again from your CAD program, or import an STL, then regenerate.

## Turning

### `Facing needs a turning insert, '<tool>' is a <kind>`

**Means.** A turning operation was given a tool that is not a turning
insert. The same wording starts for Profile Rough, Profile Finish,
Chamfering, Taper Turning and Multi-Pass Turning.

**Fix.** Pick a turning insert on the operation's Geometry tab.

### `the part's axis of revolution is not the lathe spindle: ...`

**Means.** The part leans, or sits off the spindle centre line, so turned
as posted it would cut a taper or an eccentric. The message gives the
lean and the offset.

**Fix.** Align the part's axis with world Z and move the work offset onto
the spindle, as the message says, then regenerate.

### `a Plasma Profile operation cannot be posted through a lathe post` (also Probe)

**Means.** A lathe post turns the work at the tool's speed; an operation
that is not turned would be written wrongly. A message starting
`a <kind> operation would be posted on the work spindle` is the same
refusal for a milling operation.

**Fix.** Post it through the post for its own machine, cut it as C-axis
live tooling where the machine has it, or suppress the operation.

## Plasma

### `a plasma profile mounts a plasma torch, not a <kind> - its diameter is the kerf width`

**Means.** The operation's tool is not a torch.

**Fix.** Pick a torch tool; its diameter is the kerf width.

### `<operation>: the plasma laws have no toolpath to judge - generate it first`

**Means.** A plasma operation has no toolpath, so the cut-order and kerf
checks had nothing to judge.

**Fix.** Select the operation, click **Generate**, then post again.

### `the 3D stock sim does not run for plasma`

**Means.** Not a failure: the report says a torch is judged by the plasma
laws (cut order, kerf crossing and the like) and not by the 3D stock
simulation.

**Fix.** None; if the plasma laws refuse the program the post names the
problem.

## Report a problem or request a feature

Open **Report an issue** on the status strip, next to **Debug info**.
Enter a short title, then choose **Report a bug** or **Request a
feature**. CamCraft opens a prefilled GitHub issue in your browser. The
title, diagnostic information and bug or enhancement label are filled in.
Add what happened and the steps that reproduce it, then submit the issue
in GitHub. Opening the browser does not submit it for you.

The same button asks for a screenshot of the whole application window
and copies it to the clipboard. Paste the image into the GitHub issue
description. The status line confirms the copy or reports that no
screenshot arrived. Check the open issues first to avoid a duplicate.
If CamCraft cannot read back the window picture, the status line says so
and does not stay at copying. The complete text report is kept.

## AI Chat connection settings

Open **AI Chat** from **View > Panels**. Choose a **Provider** and a
**Model**. Desktop builds support Anthropic, OpenAI (ChatGPT models),
Gemini, and Ollama. All local panel presets use Ollama. The panel has
no endpoint field. For other runtimes and external agents, see the
[AI guide](../../automate/ai/). Cloud keys come from `ANTHROPIC_API_KEY`,
`OPENAI_API_KEY` or `GEMINI_API_KEY` first, then the OS keychain. Use
**Set API key...** in the panel to save a key in the OS keychain; keys are
not saved in the project or preferences.

**Offline only** (in **Settings > AI**) is remembered between runs and permits only loopback
endpoints on this computer. Turn it off to use a cloud provider. A
nonlocal plain HTTP endpoint is refused. This is a short connection
pointer; see the [AI guide](../../automate/ai/) for the full setup steps.

## Not covered yet

Wire and sinker EDM refusals are not on this page yet. If you meet a
message that is not here, [report it](https://github.com/NeoTech/Camcraft/issues) with the text
and, if you can, the project file.
