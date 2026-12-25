+++
title = "Setups"
description = "Stock, work offsets, machines, posts and fixtures, per setup."
weight = 1
aliases = ["guide/setups/"]
+++

A setup holds the stock, work offset, machine, post, fixtures and tools
for one clamping. **Create first setup** (Setup > Setups) makes the document's
stock and work offset an explicit setup. **New setup** adds another. An empty
setup with no inherited machine uses the Machines Library's **Set as default** machine.
Failed and suppressed operations count. **Issues** explains skipped or refused
defaults while the setup is in the open project and has no machine.

## The setup in the browser

Each setup appears in the browser. Click the setup's own row
{{ <icon name="tree-setup" /> }} for its **Settings** page: whether it is
the active setup, where its stock comes from, how the part is aligned, and
the WCS label the post writes. Below it are the setup's rows:

- {{ <icon name="tree-wcs" /> }} **WCS:** the setup's work offset.
- {{ <icon name="tree-stock" /> }} **Stock:** the setup's stock.
- {{ <icon name="tree-op-group" /> }} **Operations:** the setup's operations.
- {{ <icon name="tree-machine" /> }} **Machine:** the setup's machine. It can follow the document's machine
  or carry its own. **Load machine (.mch)** loads a machine file. In the
  browser, a machine or post file that you load lasts for the session and
  is marked **(this session)** in the lists. Loading a file whose machine
  name is already taken, with different text, is refused and the original
  stays available. A single machine or post file over 32 MiB is refused
  before the browser reads it.
  On a machine that turns the work on a rotary, this page also states the
  setup's WCS origin from the rotary pivot, which the post needs: see
  [Index swing](@/guide/multi-axis/checks.md#index-swing).
- {{ <icon name="act-post" /> }} **Post:** the post processor the setup writes with: a built-in post, or
  **Load post (.cps)** for a script of your own.
- {{ <icon name="tree-fixture" /> }} **Fixtures:** vises, clamps and other workholding, imported or placed
  from the fixture library. See [Workholding and fixtures](@/guide/set-up/workholding.md).
- {{ <icon name="tools" /> }} **Tool list:** the tools this setup's operations use, in change order.

![CamCraft setup overview showing browser tree, part, stock outline, work offset, and generated 2D toolpaths](../../../images/guide/setup-overview.png)

## Browser groups

Models can be organised in persistent **model groups** in the browser. A
group has a stable key (`ModelGroup1`, `ModelGroup2`, ...) that never
changes and a display label that you can rename. A model belongs to at most
one group, and a group holds no geometry: it is never a source of an
operation, and it does not change stock, simulation or posted output.

Right-click a model and, under **Group**, choose **Add to group…** (it
offers **New model group…** and the existing groups), **Move to group…**
or **Remove from group**. Right-click a group row for **Rename**, **Add
models…**, **Hide group** or **Show group**, and **Delete group (keep
models)**. A group row opens the Model Group page; it selects the group
and not its members. An expand toggle on the row shows or hides the
members. **Hide group** hides the members in the view on top of each
model's own eye, so a model that you had hidden stays hidden when the group
is shown again. Deleting a group keeps its models, and undoing the delete
of a model puts it back at its place in its group.

Groups are saved in the project file, and a file without groups is
unchanged. The MCP tools `create_model_group`, `rename_model_group`,
`set_model_group_members`, `delete_model_group`, `move_model_to_group` and
`remove_model_from_group` do the same as the browser, each as one undo step.
Group transforms, copies, arrays and nested groups are not part of this
release.

## Place a DXF profile

A DXF drawing is a profile on the stock of one setup, not a solid model.
Create the stock first. On the **Stock** page, open **DXF profiles** and
choose **Add DXF profile…**. In the desktop app you can also drop one
`.dxf` file onto the window to import it onto the active setup's stock.
A drop without stock is refused: "make a stock first (Setup > Stock)".
Browser drops are refused; use the desktop app for this workflow.

The automation commands `import_dxf` (MCP) and
`cam.importDxf(path, { setup, units, join_tol, name })` (script) place it
on the stock top at the stock origin. For box and cylinder stock, that
origin is the XY centre. A moved or resized stock carries its profile.

Each profile row has **Profile X**, **Profile Y** and **Profile angle
(deg)**. Choose **Place profile** to apply the placement, **Hide profile**
or **Show profile** to change visibility, or **Delete profile** to remove
it. For example, X 10 mm, Y 5 mm and angle 90 place the drawing 10 mm
across and 5 mm along the stock face, turned a quarter turn.
The automation equivalent is `move_dxf_profile`. The profile stays on
that face; it has no independent Z move. Import, placement and deletion
are undoable; hiding is view state.

A drawing without units waits at **DXF units**, showing its width and
height under both readings. Choose **Millimeters** or **Inches** from
the drawing's intended units. **Cancel** places nothing; CamCraft never
guesses the units. Automation refuses the import until units are stated.
Read the import summary for skipped DXF items.

Two drawing faults no longer cost the whole outline. A repeated polyline
vertex (a zero-length segment) is skipped and counted in the import summary
as "zero-length polyline segment", where it used to refuse the drawing. A
line or arc whose ends lie within the join tolerance is refused by name on
its own, and its neighbours join only where their own ends lie within the
tolerance, so the rest of a closed outline keeps its loop and a wider gap
stays open.

**Edit the chains of a profile.** Each DXF or SVG profile row on the Stock
page has two actions, the same undoable commands as the MCP tools. Tick
chains, type a target layer and choose **Move chains to layer**: a new
layer name makes the layer. **Split into parts** turns the profile into one
profile for each part. A refusal ("DXF profile chains not moved: ..." or
"DXF profile not split: ...") shows on the page and changes nothing: for
example a blank layer name, no ticked chain, or a profile of one part.

DXF import expands blocks. Each INSERT places the lines, arcs, circles,
splines and ellipses of its block. The placement can move, turn, scale and
mirror the block, and can repeat it in rows and columns. Nested blocks
are read to 8 levels. Unequal scales, and splines and ellipses at each
placed size, become tangent arcs within 1 µm. A block that contains
itself, a missing block and too many copies are refused by name. A
damaged file that hides an MPOLYGON or a 3D surface record in a section
without geometry is refused, not read without that record.

**Supported operations:** 2D Contour, 2D Chamfer, Trace and Engrave can
generate from a whole profile or selected chains or layers. Chamfer requires closed
chains. 2D Pocket, 2D Adaptive and 2D Offset require picked closed chains
or layers and refuse a whole profile as their source.
Slot and Trochoidal slot require one picked chain; Wire Contour
requires one picked closed chain. Each kind keeps its own tool, stock and
geometry checks. Other kinds refuse profile generation by name. See
[DXF profiles](@/guide/operations/operations-2d.md#dxf-profiles) for the
remaining milling limits. A 3D operation needs a solid model. Model-top
and model-bottom heights have no value for a profile; use stock or fixed
references.

**Breaking file change:** profiles require project format version 71 or
later. A build that reads only version 70 or earlier refuses a newer file
instead of opening the setup without its profiles. Keep an older copy
when you need to return to an older build.

## Typed text as outline shapes

Outline text makes closed letter shapes in a **TrueType** font. It is
different from the single-line strokes used for engraving text. A letter's
inner loop, such as the hole in O, stays a hole. The shapes are stored in
the project as a profile on the setup's stock top; the font is not needed
to reopen that profile.

There is no desktop outline-font dialog or font picker yet. Create
the stock first, then use an [MCP agent](@/guide/automate/mcp.md) connected
to the app to call `insert_outline_text`. For example, the tool arguments
below place the left end of the baseline 10 mm across and 5 mm along the
stock top from its origin. Replace the font path with a file on the
computer running CamCraft:

```json
{
  "font": "/path/to/font.ttf",
  "text": "PART 01",
  "height": 7,
  "position": [10, 5],
  "angle": 0,
  "letter_spacing": 0,
  "name": "Part label"
}
```

`height` is the font's cap height in mm, from 0.5 to 1000. `angle` turns
the baseline counterclockwise in degrees when seen from above.
`letter_spacing` adds a gap in mm between letters. Use a `.ttf` file or
an `.otf` file with TrueType outlines. CFF outlines, font collections,
missing characters, crossing or touching outlines, and empty text are
refused by name. The setup must have stock.

The result appears with the other **DXF profiles** on the Stock page.
Use **Profile X**, **Profile Y**, **Profile angle (deg)** and
**Place profile** to move it as described above. Insertion is one undo
step. Saving the project keeps the closed shapes. The supported profile
operations and their limits above also apply to outline text, including
the sampled-region overlap rule for 2D Chamfer. For
example, 2D Contour can follow a letter outline, or 2D Chamfer can break
its closed rim; neither operation treats the outline as a solid part or
grants permission to cut a kept part. A 2D Pocket, Adaptive or Offset
clears the picked closed chains of the letters. A letter's inner loop
(for example in "O") is an island only when it is picked too.

## Typed text for engraving

Type the text on the Engrave operation page: see
[Engrave: Typed text](../../operations/operations-2d/#typed-text). On
the **Stock** page, in the profiles group, **Add text…** opens the same
form. **Insert text** makes an undoable profile; choose it as the
**Source** of an Engrave operation. The control is off while the setup
has no stock, and a refused text stays in the form for you to correct.
Opening or starting another project clears the text draft.

## Linked models

A desktop model import from a file records a link to that source file.
When that file changes, CamCraft imports it again through the normal
import command. This keeps the model
identity and makes dependent toolpaths stale. Regenerate and verify the
job after a source change. By default, nothing generates or posts
automatically.
The import is one undo step. Undo keeps the old model until the file
changes again. A missing or unreadable file keeps the model and reports
the problem on the status line.

To make the toolpaths follow without a click, turn on **Regenerate
toolpaths when a linked model changes** on the **Tools and import** page
of **Settings**. It is off by default. When it is on, CamCraft waits until
the file has not changed for about a second, imports it again, and then
regenerates the operations that the change made Stale, as **Regenerate all
stale** does. An operation that was Stale before the change is left for
you. An operation that cannot be regenerated keeps its old toolpath, stays
Stale and is named on the status line. Nothing is posted or saved. The
regeneration is its own undo step after the import. If the file changes
while a regeneration runs, CamCraft lets it finish and then imports the
file and regenerates again.

A model from a SolidCraft `.sc` file keeps its picks across such a
re-import where it can. A face or patch pick follows the face with the
same SolidCraft name, and an edge chain pick follows the chain that runs
between the same named faces on each side. A pick follows only when the
names leave no doubt. A pick that cannot follow stays as it was, the
re-import report names it (an edge as, for example, `edge 'F2:bottom |
F2:side:a'`), the operation reads as needing review, and generation still
refuses the lost pick by name.

**Save As** into another folder keeps each relative link on the same file.
Before the save, CamCraft writes each relative link again relative to the
new folder (`parts/x.stl` saved from `old/` into `new/` becomes
`../old/parts/x.stl`), as one undo step that enters the history only when
the save succeeds. A failed save puts the links back. Absolute links and a
save into the same folder do not change, and neither does the first save of
a project that was never saved. A link that cannot be written relative (a
file on another drive, or a folder that cannot be read) becomes the
absolute path. The window, the script `cam.save` and the MCP `save_project`
all do this, and the status line says how many links it wrote again.

To stop updates, right-click the model in the browser and choose
**Unlink from** followed by its filename. Undo restores the link. MCP `set_model_link` can
link to another path or clear the link. A moved source file needs a new
link; there is no Link to file control in the window yet. See
[opening a file from the command line](@/guide/automate/cli.md#open-a-file-in-the-window).

## Work offset

Each setup owns one {{ <icon name="tree-wcs" /> }} work coordinate system. G54 to G59 is only the label
the post writes for it. Heights that are measured from the work offset read
the setup's offset.

On the WCS page, **Pick markers in viewport** accepts the box markers,
part corners and round-edge centres. A box marker takes priority when
points overlap. A click on a part corner places the origin there; a round
edge supplies its centre.

On a milling setup, the WCS page disables **Tilt about X (roll)**, **Tilt
about Y (pitch)** and the **Turn X+**, **Turn X-**, **Turn Y+** and **Turn
Y-** buttons, because milling cuts along machine Z and generation refuses a
work offset tilted off Z. A hint points to **Part alignment** on the Setup
page, which turns the part instead. **X origin**, **Y origin**, **Z
origin**, **Turn about Z (yaw)**, **Turn Z+**, **Turn Z-** and **Level** stay
live. **Set origin** in the page footer, beside **Close**, applies the typed
origin. On a lathe the tilt fields and all six turn
buttons stay live. If an existing milling work offset is already tilted,
the page warns that generation will refuse it: click **Level**, then turn
the part with Part alignment.

The setup's alignment controls can align a part from faces, axes, three
points or a cylinder wall. For a cylinder, choose **Pick wall**, select
its curved wall, choose the target axis and optional angle or flip, then
choose **Apply cylinder**. **Place origin** can use a stock box, model box
or picked vertex while retaining the WCS rotation. These changes are
undoable. MCP exposes the same cylinder and origin commands.

When an axis of the work offset is flipped, the WCS page shows the post
refusal for that flip if the post refuses it. The page says that the
program is mirrored only when the post permits the flip. With no flipped
axis, the page shows no flip note.

Face, Contour, Pocket and 2D Adaptive can generate picked features in an
aligned milling setup. **3D Pocket**, **3D Adaptive** and **3D Finish**
also work there, including area controls and picked boundaries in the
setup frame. Extra area controls on the 2D kinds, tilt combined with
picks and unverified operation kinds still receive named refusals. Keep
each pick with its intended setup; changing the alignment makes affected
paths stale.

## Carrying stock to the next setup

**New setup** with **Carry stock and WCS over** ticked starts the new
setup from a copy of the active setup's stock and work-offset placement;
re-place the copy to describe how the part is re-clamped.

The copy is made one time. If the first setup's stock is made larger later
and the new setup still uses its own, unedited copy, the post is held: the
message names both setups and how far the larger stock stands past the copy.
Set the stock of the new setup again, or let it take what the setup before
it leaves behind. A copy of a copy is compared with the first stock it came
from. A stock that you set yourself is not compared.

On the Settings page of any setup after the first, the stock source can
instead be what the setup before it leaves behind. Verification, rest
machining and the fixture checks of that setup then see the material the
earlier setup left, not the raw stock. CamCraft refuses that choice by
name when it cannot verify the carry, for example between setups on
different machines.

A side-on setup can carry the earlier stock through any turn about X, Y or Z,
not only a quarter turn (90 degrees): a 30 degree trunnion tilt and a skew
turn carry as well. What stays refused, by name, is a carry between setups
on different machines, a turn that mirrors the part, a carry on a machine
that is not a mill, and a tilted turn on stock that the field engine holds.
For a side-on carry the column simulation keeps a conservative hull: it can
retain extra material, but never removes material merely because the setup
turned. Read the carry note in the verification report.

When the cut history is too large to read exactly (the columns times the
cuts pass ten million), as after a whole-model rough, a side-on setup is
carried as the column hull and not refused. The hull is never smaller than
the body and at most one cell larger on a turned face, and the cuts after
the turn go into the columns. The next setup is no longer judged against
the raw block, so its holder and shank checks do not flag uncut stock as
the part. Any other refusal of the exact read, such as non-finite
geometry, still refuses by name.

A box stock that keeps its cut history also keeps the machined walls and
cavities through a side-on turn, quarter turn or not, not only the column
heights. The carry keeps the swept-tool geometry and reads separate material intervals
along the new columns, and later cuts, stock clips and further turns keep
them. Fixture checks use those intervals, so a fixture can touch a finished
wall or sit in a cavity without a false collision. A later cut through the
part is still caught.

The verdict retains a gouge cut before the turn, even if that hull hides
it in the new view. It credits the departing setup's declared chamfers,
deburrs and marks before retaining gouges, including when the next setup
starts from a new block. A cut deeper than the declared finish remains
a gouge; a later setup cannot erase it.

## Raw stock only

A stock made from a model can be a casting or a blank that already stands
below the part where it comes in. Tick **The source model is raw stock only
(not judged as the part)** on the Stock page when the source model is that
blank and the finished part is its own model. The post's gouge check then
does not judge the source model as the part. An operation that machines the
source model judges it again. CamCraft says by name when a mark no longer
matches its model.

With the mark on, a stock that is already below the part at its incoming
heights still holds the post, as a gouge. To accept that stock for the
session, acknowledge the inherited deficits: the post then compares the
stock it receives with the stock the program leaves, on the same simulation
grid, and reports the count of the cells that stay at their incoming
heights, the worst depth and its location as a note. A new or deeper
deficit still holds the post. The acknowledgment is available through MCP:
`set_raw_stock_only` with `report_inherited_deficits`. It lasts for the
session only; opening the project clears it and keeps the mark.

The acknowledgment has a narrow scope. It reports the unchanged deficits
only for one upright setup on the column stock engine. It does not clear
them in these cases:

- the stock walk spans more than one setup;
- a planned operation uses an undercut cutter;
- the program has a torch: the torch removes material that the column
  stock never sees;
- a touch probe runs in another setup.

A wire program never reads the note. The stock simulation refuses a wire
cut in every case and names the wire laws, because the wire laws verify it.

A program of touch probes or torches alone cuts nothing, so its operations
judge no stock. The stock walk judges that program, and the post refuses it
by name when the walk cannot carry its stock across setups.

Outside that scope the full gouge check stays in force.

## Guided setup: New setup

On the **Setups** page (**Setup > Setups**), click **Guided setup…** to open
the **Guided setup: New setup** window. It walks through four steps (or two
when **Set stock and WCS now** is off) and creates and activates the new
setup in one undo step:

1. **Machine**: choose the **Machine** and **Post processor** for this setup
   without changing the document's machine or any other setup. The **Post
   processor** list holds the posts that serve the chosen machine and starts
   with the machine file's own post (when that is a built-in post that serves
   the machine and differs from the document's post). Clear **Set stock and
   WCS now** (on by default) to skip the Stock and Work origin pages: the setup
   then uses the defaults, and a block or origin typed earlier is not applied.
2. **Stock**: tick **Replace stock with a block** (first setup) or **Define a
   block** (later setup) to place an axis-aligned block by **X size**, **Y
   size**, **Z size**, **Centre X**, **Centre Y** and **Bottom Z**.
3. **Work origin**: tick **Place the origin at XYZ** to set **Origin X**,
   **Origin Y** and **Origin Z** while keeping the existing orientation (use
   the regular editor for viewport picks or orientation changes).
4. **Review**: checks the setup summary before **Finish**. When creating the
   first setup with unassigned operations present, tick **I understand these
   changes affect unassigned operations** to continue.

The guide window keeps a fixed body height and status area so **Back**,
**Next**, **Finish** and **Cancel** stay in one row. Any reason you cannot
continue appears as a plain hint, not as an error, and **Next** and **Finish**
are the primary buttons. The guide of the MCP tool leaves the post unset.

## Machines

The workspace button on the Setup group mounts a built-in machine for
Milling, Turning, Mill-turning, Plasma cutting, Wire EDM, Sinker EDM or
Laser cutting, and the ribbon shows only the operations that machine can
run. Mill-turning is a lathe with live tooling, not
turning on a mill: see [Mill-turn](@/guide/check-and-post/machines.md#mill-turn). CamCraft also ships machine files for several
Tormach mills. The **Machines** window, which opens from the Machine node of a setup in the Browser, picks and edits the machine. Its **Library** page browses, validates and edits `.mch` machine files. See [Machine types](@/guide/check-and-post/machines.md) for what each kind allows.

The **Machines** window has two pages: **This setup** and **Library**. It opens on **This setup**. The Library page has a search box and the source buttons **All**, **Shipped**, **My machines**, **In project** and **Favourites**. The table below them has one group for each machine kind: Mill, Lathe, Mill-turn, Plasma, Waterjet, Laser, Wire EDM and Sinker EDM. **My machines** lists the machine files that you added. A machine file that you add (new, copy, import) gets a star, and you can take it off. **Favourites** lists the starred machines; the page opens on it when a machine has a star, else on **All**. The machine that the setup uses stays in the list under each button. A search or a source button opens each group that has a hit. The detail card shows the properties of the selected machine. **New...** in the footer lists the kinds and starts a new machine file of that kind. The footer stays visible while you scroll the table or the card.

Single-click selects a machine to inspect, and does not change the setup. The **Use for** list at the top of the page names the active setup, and the button in the footer reads **Use for <setup>** with that name. Click the button, or double-click a valid, unmounted row in the table, to assign the selected machine to the active setup in one undo step (Ctrl+Z or Cmd+Z restores the previous machine). The window can show a setup that is not the active one. Then the Library page says `<setup> is not the active setup`, and the button and the double click still write the active setup's machine. If the selected machine is already mounted, the button is off and `Cannot assign:` says so. A machine that fails validation shows `Cannot assign - fails validation`; its refusals are Issues rows.

The machine list, the holder list of the tool library window, the material
lists of the cutting rows and the source tool and holder lists of the tool
guide have a text field at the top of the open list. Typing filters the
entries (case-insensitive, any part of the name); the arrow keys move,
Enter picks and Escape closes the list and keeps the old value.

A machine file states facts such as axis travel, spindle speed range and
rigid-tapping support. CamCraft checks a program against the facts the
mounted machine states before it posts. A machine file is not a guarantee
that a real machine is safe to run: check its numbers against your
machine's manual.

## Setups on different machines

Setups can sit on different machines or posts. Each such group generates on
its own machine, and Post writes one NC file per machine and post, each
checked against its own machine.

## Setup sheets

The Setups page lists each setup's tools in change order, with cut and
rapid lengths and the estimated time. **Export setup sheets…** writes one
text page per setup. Posting does not write them.

Each generated operation also shows its own estimated time: on its
Browser row ("est 2:06"), on the status band of its Properties page, and
on its line under its tool in the Tool list, with the cut and rapid time
apart (cut time includes the dwells of cycles). A stale, failed, blocked
or never-generated operation shows no time ("stale" or "-"), never 0.
Each tool row of the Tool list is the sum of its operations plus 20 s for
each load of the tool, shown as its own "tool change" line. While an
operation is stale its old path still counts in the tool row, so the
operation lines do not add up to the row until you generate it again.
Over MCP, `get_job` gives each current operation `est_s`, `est_cut_s` and
`est_rapid_s` in seconds.

Under the row of an operation with **Entry positions (pre-drilled)** on,
the sheet tells the operator to drill the entry holes first. With a
current toolpath that goes down drilled holes, it lists each entry: its
position, the lowest Z of the plunge there, the drill's diameter and the
name and tool of the Drill operation. If the path goes down no drilled hole
(for example the drill is too narrow), the sheet says so and that the
entry of the operation stands. If the toolpath is not current, the sheet
says the entry positions are not known: generate the operation. The
positions are the places where a straight feed descent of the operation
meets one of an earlier Drill operation in the same setup, within 0.001 mm.
An operation without the switch prints nothing.

For which unit and zero every number uses, see
[Units and coordinates](@/guide/reference/units-and-coordinates.md).
