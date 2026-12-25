+++
title = "First run"
description = "The window, the ribbon, and a first toolpath."
weight = 2
aliases = ["guide/first-run/"]
+++

## Trying it in the browser first

When this site's release has a browser version,
[CamCraft in the browser](@/app.md) opens it with nothing to install (it
needs a browser with WebGL2: a current Chrome, Firefox, Edge or Safari), so
you can look around the window described below; if it does not, that page
says so, and the front page says which it is. The browser version opens a
model or a project with the browser's file picker. Save and Save As download
the project. Post downloads the program when Output is set to one combined
program; one file for each operation is refused. The setup sheet, the tool
list, the machined stock STL and the tool library export download as files
too. File commands that need a folder or a picker the browser does not
have yet (recent files, theme files, fixture files and the fixture
library, and a few exports such as the Agie inspection file, profile DXF
and holder files) are greyed, or refused with the reason on the status
line. For real work, install a
[desktop build](@/guide/getting-started/install.md).

## The window

Shortcuts on this page are written with Ctrl. On macOS, press Cmd in their place
(Cmd+N, Cmd+O and so on): CamCraft binds them to the command key there.

- **The application bar** is the dark strip at the very top. At its left it
  has the CamCraft name and the menus **File**, **Edit**, **View**,
  **Operations**, **Window** and **Help**; then the quick actions **Save**,
  **Undo** and **Redo**, the **Home** button (the start page, below) and a tab
  for the open document with a close button. At its right are **Donate**,
  **Feedback**, **Help** and **Settings**. Each menu is built from the same
  command table as the ribbon, so a command is on one menu only, and a row that
  opens a dialog ends with "…". **File** also lists the recent projects (**Open
  recent**) and models (**Import recent**). **Operations** lists Setup, Stock and Origin,
  one submenu for each operation section, Generate, and Simulate, Paths and
  Deviate. **View** has the **Panels** submenu (show or hide the browser,
  properties and AI Chat panes, fold the ribbon, panel setups, reset layout) and the
  **Theme** submenu (the themes, **Browse…** and the colour-vision modes).
  When the window is too narrow, the menus that do not fit move behind a
  **More** menu.
- **The ribbon** is a card under the application bar: one row of buttons with
  their names. It has no tabs. The machine of the active setup decides what is
  in it, so it stays the same while you select operations.
  - **Setup** has {{ <icon name="tree-setup" /> }} **Setup** (the page of the
    active setup) and {{ <icon name="tools" /> }} **Tools** (the Tool library).
  - **The operation groups** come next. A mill has 2D, Drill, 3D and Probe, and
    also Multi-axis when the machine file has a rotary axis. A lathe has
    Turning and Drill. A wire EDM machine has Wire EDM. One click on a button
    makes the operation. A document without a machine shows the groups of a
    3-axis mill.
  - The kinds that you use most stand first. A wide window shows more of them.
    The others are under **More** of their own group. A greyed operation says
    why in its tooltip. Right-click an operation to pin it: it then stands
    first in its group (up to four pins).
  - **Run** is always at the right: {{ <icon name="act-generate" /> }} **Generate**
    (Ctrl+G), {{ <icon name="act-simulate" /> }} **Simulate** (Ctrl+M) and
    {{ <icon name="act-post" /> }} **Post** (Ctrl+P). The lower half of
    **Generate** opens a menu with **Regenerate stale** and **Regenerate all**.
  - Click the name of a group to open a menu of all its commands. Setup then
    also has **Stock** and **Origin** (the work offset), and Run has
    **Deviate**.
  - A document with more than one setup shows the active setup and its machine
    type as the name of the Setup group, for example "Setup2 · Wire EDM". The
    menu of that group makes another setup active.
  - In a narrow window the last groups move into the **»** menu at the end of
    the row; no command is dropped.
  - **View > Panels > Ribbon** folds the ribbon to the names of its groups, so
    that the view gains the room. Each name still opens its menu. **Open
    ribbon** brings the buttons back. CamCraft keeps the choice for the next
    start.
  - **Show machine type on the ribbon** (Settings > Appearance) adds a button
    at the left of the row. It names the machine type of the active setup, and
    its list changes that setup's machine.
- **Search commands** is the field at the right of the application bar. Press
  **S** (when no text field has the keyboard) or click it, type a part of a
  name, a group or a menu path, and press Enter or click a row to run the
  command. A command that cannot run now is listed greyed.
- **The browser** lists the document: {{ <icon name="tree-part" /> }} models, {{ <icon name="tree-setup" /> }} setups with their {{ <icon name="tree-stock" /> }} stock,
  {{ <icon name="tree-machine" /> }} machine, {{ <icon name="act-post" /> }} post, {{ <icon name="tree-fixture" /> }} fixtures and {{ <icon name="tools" /> }} tools, and the {{ <icon name="tree-op-group" /> }} operations.
  - Each operation row has a state word: **current**, **never** (not
    generated yet), **stale**, **review**, **refused** (the post refuses
    it) or **blocked**. A quiet or warned row shows its word at the end of
    the row; a stale or review row, or one with warnings, also wears a
    warning mark. A refused or blocked row, or one whose generation
    failed, wears an error mark and a "Show ... in Issues" button (with the
    operation's name) in place of the word. The button opens the Issues
    card at its row, where the reason is told. The hover text starts with
    the state word and the kind of the operation, and holds the row's
    warnings.
  - Rows fold with their arrows, and the eye on a row hides or shows it.
    The radio on a setup row makes it the active setup. Drag an operation
    to change the program order: a drop on the top 30 percent of a row
    puts it before that row, and a drop on the rest puts it after.
  - The keyboard works in the tree: the arrow keys walk the rows, Left and
    Right fold and unfold, Enter opens a row as a click does, and F2
    renames a model group.
  - The document's tools are the **Tool library** window's - the ribbon's
    Tools cell, or this Browser's View menu: it lists every tool and opens,
    edits and deletes one. Under a setup, **Tools in this setup** lists the
    tools that the setup's operations use, with their tool numbers.
  - The Machine row reads **not set** with a warning mark when the setup has
    no machine; a click opens the machine page.
  - While the program has no operation, a hint at the foot of the browser
    reads "Setup first: machine, stock and work zero, then the operations in
    program order."
  - The same state, warning count and post-refusal count show in the
    Properties band, the pills, the browser row and the status line. An
    operation that the post refuses never reads "OK" or "up to date".
- **The properties pane** shows the page of whatever you selected. For a
  tool, it shows that tool's settings; browsing the tool library happens in
  the separate **Tool library** window (see [Tools](@/guide/set-up/tools.md)).
- **The viewport** shows the model, stock, toolpaths and simulation. It is
  the room that the browser and properties cards leave free, and it is drawn
  under them. It has no tab bar.
- **Messages** show as small notices at the bottom right of the viewport.
  An ordinary message goes after a few seconds; a refusal or a warning
  stays until you close it. A refused post and a failed import also stay in
  the **Issues** card.
- **The status strip** at the bottom shows three chips at the right: the **units**, the **work offset** that the
  setup's post uses (for example G54, or `preset 1` on a Heidenhain post) and
  the **post**. Hover a chip to read what it is. The strip does not show an
  operation count. **Regenerate all stale** runs in the background with a
  progress card and **Cancel**, and the window stays usable.

### Cards, folds and pills

The browser, the properties pane and the other panes are cards with rounded
corners, a small gap between them and a soft shadow. The workspace runs on
SolidCraft's panel host: you can open, close, fold, resize, stack and float
a card, and save the layout as a panel setup (**View > Panels**). Panel setups
saved by an older build are converted when they load. A setup that cannot be
converted is refused by name and the default layout stays; loading never
rewrites the saved file, so an older build can still read it.

Fold a side card and it stays at its place as its header strip: the grip,
the title with its state as text, and an expand arrow, at the top of its
column and at the width of the open card. The rest of the column goes to
the view. One click on the arrow opens the card again at the same place and
size. A click or a drag on a folded strip does not pick or orbit in the
view. A fold is a view state: it is not a command and adds nothing to Undo.

### In the viewport

- **The Display pill** at the bottom centre is the viewport toolbar. It
  holds **Display** and, by default, the view controls: the front, top,
  right and isometric views, orbit, pan, zoom and fit all. Toolpaths and
  the wireframe switch are not on the default bar. Show the toolpaths with
  **Operations > Paths**, and pick the wireframe look
  in the Display menu, under **Display mode**. You can put both buttons
  back on the bar. Right-click the toolbar, or open
  **Settings > Viewport toolbar**, to add a button (other views,
  projection, toolpaths, wireframe, Generate, Simulate, Post), remove one,
  move one left or right, or restore the default buttons. The bar holds up
  to 12 buttons. The choice is kept for you, not in the project. The other
  tools (Move, Rotate, pick through, Orbit, Pan, Zoom, world axes,
  projection) are in the Display menu, in the group **Tools** at its top.
  In a narrow view the pill shrinks to the Display button alone, and its
  menu lists the toolbar buttons as rows. It stays visible down to a view
  128 points wide and 260 points high; below that the view shows no pill
  and no view compass.
- **Measure features** (a row of the group **Look at** in the Display
  menu, the key **I**, or **Measure** in Search commands) opens the
  **Measure** panel. The row is checked while the tool is on; pick it or
  press **I** again to close the tool. Click a face, an edge or a point of a
  part, a fixture or the stock: one pick reads its feature (a face's height,
  area and normal, a hole's diameter and depth, an edge's length, a point's
  X Y Z), and a second pick adds dX, dY, dZ, the straight distance and, for
  two parallel flat faces, the gap between them. Readings are in the active
  setup's WCS (the default) or in World, and say how exact the model's mesh
  is. Measuring changes nothing and adds no undo step. Over MCP, `measure`
  gives the same readings.
- **The hint line** under the pill names the active input. At rest it lists
  the mouse actions. A touchscreen gesture shows tap, one-finger orbit,
  two-finger pan and pinch zoom. A precision-trackpad gesture shows pan and
  pinch zoom. The line also names the camera mode while a drag runs.
- **The heights key** at the top left lists the heights of the open
  operation, each with its colour and value. A Z height shows in the view as
  a flat plane. On a rotary operation, a height that is a radius shows as a
  see-through cylinder about the rotation axis, and its value starts with
  "R".
- **The Move types key** at the top left lists the kinds of move of the
  toolpaths that the view shows (Feed, Plunge, Rapid), each with its path
  colour. It shows when paths show, and while a simulation runs. It gives way to
  the heights key while the Heights group of an operation is open, so the two
  cards never stand together.
- **Direction arrows** on a path are small filled arrows in a second colour
  (teal on the dark viewport). Their size stays about the same at every zoom
  level, and a long path has one arrow for a long run of feed.
- **The view compass** at the top right of the view has six axis tips.
  Click a tip to look along that axis; click it again to look from the
  opposite side. **Home** frames the whole scene, and a drag on the compass
  orbits the view. The isometric view is the **Iso** button of the toolbar.
  A caption under the compass names the active work offset and the view.
- **The default view** looks from the operator side, from the front and
  above (+X, -Y, +Z).
- The **WCS page** states, in the hover text of a greyed quarter-turn
  button, why it is greyed. The Flip X, Flip Y and Flip Z rows look like
  buttons.

### Look and contrast

The interface uses SolidCraft's palette, the IBM Plex faces and its contrast
rule: body text reads at least 4.5:1 and secondary labels at least 3:1 on the
built-in themes. The open operation tab and the enabled primary
buttons use a darker accent fill so that their labels meet that rule. The
**Donate** pill is a plain application bar control, in the bar's own shade,
so that **Generate** stays the one primary action. Warnings, errors and success keep their own colours. Windows, dialogs
and menus have a hairline border, rounder corners and a shadow, and the
form controls (check boxes, buttons, drop-downs, number fields) are the kit's;
a number field that you leave without typing keeps its exact value.

Hover any ribbon button to read what it does. An operation that has no tool yet
is not grey: its tooltip says what it needs, for example "Chamfer needs a chamfer
mill or spot drill; add one in Tools", and a click opens the tool library.
A greyed-out operation says why, for example "No stock yet - set up stock first
(Setup > Stock)".

Every keyboard shortcut and mouse gesture, for Windows, Linux and macOS, is
on the [Keyboard and mouse](@/guide/getting-started/keyboard-and-mouse.md) page.

### The start page

When you start CamCraft with no file named, it reopens the project that was
open at the last clean quit when **Reopen the last project at start** is on
(Settings > Appearance). Otherwise it shows the start page in place of the
panes. The page lists your recent projects, newest first.
Click a project to open it. A project file that is no longer there is
greyed and marked **(missing)**; hover it to see where it was. The page
also has **Open project…**, **New project** and **Back to the project**.

The **Home** button on the application bar shows the page again at any time. Press it again, or choose **Back to the project**, to
return to your document. The page closes by itself when the document
changes, for example when a project opens. Opening a project from the
page asks first if you have unsaved changes, as any project open does.
**Help > About CamCraft** shows the version number.

### Open an example project

A release package ships example projects in an `examples` folder beside
the program. Choose **File > Open example** and pick a project. The list shows the
project files (`.cc` and `.camproj`) in that folder in name order. If the folder holds none,
the entry reads **No example projects**. The entry is absent when the
folder is missing and in the browser build. Opening an example asks first
if you have unsaved changes, as any project open does.

### Open a file from the command line

The desktop executable accepts one file on the command line:

```sh
camcraft-ui part.step
camcraft-ui job.cc
```

A model file is imported; a project file is opened. Options can accompany
the path. An unreadable file, an unknown extension or multiple file paths
produce an `open refused` status message and leave an empty project.
See [Command line](@/guide/automate/cli.md#open-a-file-in-the-window)
for supported extensions and the distinction from the headless tool.
A headless open of a project whose linked model file changed since the
last save still opens the project: the changed file is imported again, and
the open does not count as failed.

### What you see after opening a document

Opening a document frames the camera on the opened part and stock, so
orbiting turns about the part and not about the old view's target. Press F
to frame again at any time. On a lathe, the viewport lays the spindle axis
from left to right with the cross-slide up (a mill-turn, which is a lathe with live tooling, keeps
the milling view). This changes only the view,
not the work offset or the posted program.

### Update notices

The desktop app checks GitHub Releases at startup, at most once in
24 hours. When it finds a newer version, **Update available: vX.Y.Z**
appears over the view. Select it to open the release notes in your
browser. To turn off startup checks, clear **Check for updates** in
**Settings**.

### About

**Settings** has an **About** section: what CamCraft is, the maintainer
and repository links, the **Version**, **Build time** and **Source commit**
of the build, links to the third-party notices and the CamCraft licence,
and a **Contributors** list of public GitHub logins. The list is stored in
the build and shows offline; a build without it says so. Bots, the maintainer and
logins on the opt-out list are not listed. CamCraft is independent of
Autodesk, which owns the HSMWorks trademark.

### Themes and screen readers

The ribbon, its group captions and the browser tree
take their sizes and colours from the theme, so text and glyphs read
clearly in both Horizon Day and Teal Night. Browser rows, their eye
toggles and context-menu rows carry accessibility labels, so a screen
reader or an automated test can name them.

The theme list on the **Appearance** page of **Settings** has **Dark** and
**Light** first, then the built-in themes of SolidCraft's look, such as
Nord, Gruvbox, Tokyo Night and SolidCraft 95. The short theme list
(**View > Theme**) ends in **More themes…**,
which opens that page. A theme changes the windows, menus and panels; the
3D view keeps the ground of Dark or Light, so toolpaths, moves and
warnings read the same in every theme. **Browse…** loads a theme file in
CamCraft's own format or in SolidCraft's theme format. A theme that the
active colour-vision mode cannot read is refused by name at the pick
("theme not selected: ..."), and nothing changes.

### Line width and anti-aliasing

Open **Settings** on the application bar, then select **Graphics** to set
how the viewport draws:

- **Line width** (1, 1.5, 2 or 3 pt; 1.5 is the default) sets the width of
  toolpaths, height planes, outlines and axes. These lines always have
  smooth edges.
- **Anti-aliasing** (Off, 2x or 4x; 4x is the default) smooths the edges
  of models and stock. 4x uses the most graphics memory; turn it down on
  a slow integrated graphics chip. A count that the graphics device does
  not offer is shown, but cannot be chosen.

Both choices are kept for the next start.

The **Settings** window has a page list at the left and a search field
that finds a setting on every page. A choice shows at once, but it is
written only when you click **Apply** or **OK**. **Cancel**, or Esc, puts
every change back. **Restore page defaults** sets the open page back to
its defaults. Settings are not on the undo history.

## The Issues card

The **Issues card** is the info and error window under the view. It is a card
of the panel host like the others, so you can dock, fold and float it. A new
layout starts with it closed, and a closed card shows as a pill. Its tab
row has three tabs: **Issues**, with the number of open issues; **Jobs**,
with the number of running and waiting generations; and **Checks**. The
card opens on Issues.

### Issues

The Issues tab has one row for each open issue. Each row is a report card:
its title is the cause in one sentence, its subtitle the word for its level
(failed, stale, review or note), and it has one fix button. Unfold a row for
its details; **Copy details** copies the whole cause, and the cause is also
in the row's hover text. The card's **Report** button opens the window to
report a problem. Its **Delete** button deletes nothing: an issue goes when
its cause is fixed, and the status line says so. Failed rows come first,
and the number on the tab counts all rows.

| The cause | The button | What it does |
|---|---|---|
| The tool does not suit the operation | **Choose tool** | Opens the operation page at its Tool row |
| The post refuses the operation | **Show warnings** | Opens the operation page |
| The last generation of the operation failed (a stored Failed state, see [Reading a refusal](@/guide/reference/refusals.md)) | **Regenerate** | Generates the operation again, as its Generate button does |
| A **Post refused** window stands | **Show refusal** | Brings that window to the front |
| The toolpath is stale | **Regenerate** | Generates the operation again, as its Generate button does |
| The operation has warnings to read | **Show warnings** | Opens the operation page |
| The operation has entry notes only | **Show warnings** | Opens the operation page |
| A setup has no machine | **Choose machine** | Opens that setup's Machine page |

An operation that was never generated has no row; the browser shows it as
**never**. The rows read the same operation state as the browser, the
Properties band and the status line, so the four never disagree. The card
is the one place that tells the reason of a failure: a failed generation
opens the card at its row, and the band and the browser row point to it. A refusal
row stays after you edit the document, and it adds "The document has changed
since." The row goes when a post passes, when you close the **Post refused** window, or when you open or start another document.

### Jobs

The Jobs tab has one row for the running generation: the operation, the
time it has run, how far it is (a percent, or a step when the generator
gives no total), a bar and **Cancel**. Each waiting job has a row with
**Cancel** too. A row's Cancel stops that job only, and the queue goes on;
**Cancel generation** in the view overlay still stops the running job and
drops the queue. Under them the tab lists the failed and refused operations
(each says "see Issues"), a failure that no operation state records, with
its whole cause, and the recent generated and cancelled ends. The tab label
counts failed and refused apart, for example "Jobs 0 · 1 failed". A post that runs has the first row.

### Checks

The Checks tab has three rows: **Collision**, **Machine travel** and
**Fixture**. Each reads passed, failed or did not run. A check passes only
when every operation has a current toolpath and nothing was found; else it did
not run, and says how many. With no machine, travel and fixture did not run.
The Fixture row counts its bodies. If it finds no collision and skips a body,
it shows **partly checked** and "Not checked: ghost (no geometry to read)."
A failed check shows in the tab label ("Checks · 1 failed"). The post gate still applies.

### The Issues pill

Fold or close the card and it becomes the **Issues pill** at the lower left
of the view. The pill reads "Issues" and then a glyph and the counts as text, for example "1 failed · 1 note". A standing **Post refused** window counts apart as
"refused", so the "failed" count equals the failed and refused operations
in the browser pill. One click on the pill opens the card again. The
pill's close button does not clear it ("Issues cannot be cleared"): the
issues go when their causes are fixed.

## A first toolpath

1. **Import a model.** Choose **File > Import model…** and pick an STL, OBJ or STEP file. If
   an imported mesh has holes, the model's page has **Repair mesh**, which
   welds vertices and fills holes and reports what it changed.
   Closed STL and OBJ shells with inward winding are turned outward on
   import, so their solid checks use the outside of the part.
   A STEP closed shell that meshes with missing walls can load as
   **Incomplete** for viewing and setup. Its page names the hole; every
   operation on it is refused at the post. Re-export a sound model or
   import an STL; raising the facet budget does not repair missing walls.
2. **Set the stock.** Click {{ <icon name="tree-stock" /> }} **Stock**. The stock is a box, a cylinder, or a
   copy of a model.
3. **Place the work offset.** Click {{ <icon name="tree-wcs" /> }} **Origin** to set the work coordinate
   system (WCS) the program is written in.
4. **Add a tool.** Click {{ <icon name="tools" /> }} **Tools**, then **New tool…**. Fill in the
   cutter's type and size, then choose **Add tool**. See
   [Tools and tool libraries](@/guide/set-up/tools.md) for holders, tool numbers,
   and import and export of `.camtools` libraries.
5. **Add an operation.** Pick one from an operation group, for example
   {{ <icon name="op-face" /> }} **Face** in the 2D group. Its page opens with tabs: Geometry, Heights,
   Passes, Lead in / Lead out, Feeds (and Machine for a few kinds). A kind
   only shows the tabs it has settings for.
6. **Generate.** Click {{ <icon name="act-generate" /> }} **Generate** at the bottom of the page. **Apply**
   commits edited settings without generating; **Clear toolpath** removes
   the path but keeps the operation.
7. **Check it.** Use {{ <icon name="act-simulate" /> }} **Simulate** to play the program against the stock,
   and {{ <icon name="tree-stock" /> }} **Deviate** to compare the machined stock with the model.
8. {{ <icon name="device-floppy" /> }} **Save** the project (`.cc`) and {{ <icon name="act-post" /> }} [post](@/guide/check-and-post/posting.md) it.

More tasks: [Common workflows](@/guide/getting-started/workflows.md).

Complete first parts on one machine each:
[Your first router part](@/guide/getting-started/first-router-part.md) (a
sheet-goods router job) and
[Your first 4-axis part](@/guide/getting-started/first-4axis-part.md)
(indexed 3+1 work on a Tormach 770MX with a microARC 4). On the same
machine,
[Your first continuous 4-axis program](@/guide/getting-started/first-continuous-4axis-part.md)
posts and air-cuts a program that turns A during the feed moves.

## Undo

Every change to the document is a command, so Ctrl+Z and Ctrl+Y (Cmd+Z and Cmd+Y on
macOS) step through imports, stock, tools, operation settings and setups.
Theme changes, moving the view, hovering and the simulation's playback
position are not part of the history.

Before you import a model, read [Units and coordinates](@/guide/reference/units-and-coordinates.md): an
STL or OBJ file has no unit, and a 25.4 times error is easy to miss.
