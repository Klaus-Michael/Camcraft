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
  opens a dialog ends with "…". **Operations** lists Setups, Stock and Origin,
  one submenu for each operation section, Generate, and Simulate, Paths and
  Deviate. **View** has the **Panels** submenu (show or hide the browser,
  properties, machines and AI Chat panes, panel setups, reset layout) and the
  **Theme** submenu (the themes, **Browse…** and the colour-vision modes).
  When the window is too narrow, the menus that do not fit move behind a
  **More** menu.
- **The ribbon** is a card under the application bar. Its tabs follow the
  order of the work: **Setup**, one tab for each operation section that the
  machine can run, **Simulate** and **Post**. A milling machine has Setup, 2D,
  3D, Drill, Multi-axis, Simulate and Post; a lathe has Setup, Drill, Turn,
  Simulate and Post. Opening an operation selects the tab of its section.
  Each group has its name under its buttons (on the Setup tab File, Setup,
  Edit and View; on a section tab Create, Toolpath, Inspect and Output; on
  Simulate Playback, Stock and View; on Post Output and File). Click a
  group's name to open a menu of all the group's commands. In a window at
  least 800 points high the buttons carry labels; in a lower window the row
  shows icons only, and each button's tip gives its command. In a narrow
  window the buttons get narrower, then a group folds into one button, and
  then into the **»** menu at the end of the row; no command is dropped. The
  Left and Right keys move between the tabs.
  - **Setup:** the File group has {{ <icon name="file-plus" /> }} **New** (Ctrl+N),
    {{ <icon name="folder-open" /> }} **Model** (import a model, Ctrl+I),
    {{ <icon name="file-import" /> }} **Open** (a project, Ctrl+O),
    {{ <icon name="device-floppy" /> }} **Save** (Ctrl+S) and **Save As** (Ctrl+Shift+S).
    The Setup group has {{ <icon name="tree-setup" /> }} **Setups**,
    {{ <icon name="tree-stock" /> }} **Stock**, {{ <icon name="tree-wcs" /> }} **Origin**
    (the work offset) and {{ <icon name="tools" /> }} **Tools**.
    The Edit group has **Undo** (Ctrl+Z) and **Redo** (Ctrl+Y).
    The View group has **Panels** and **Theme**. **Panels** shows or hides
    Browser, Properties, Machines and AI Chat. **Panel setups...** saves panel
    arrangements; **Reset layout** restores the default layout.
  - **The machine mode** (Milling, Turning, Mill-turning) is one button at
    the left of the tab row. Click it, then a row, to switch the workspace.
  - **Operation tabs** depend on the machine mode. Milling has **2D**, **3D**,
    **Drill** and **Multi-axis**; a lathe has **Turn**. The Create group lists
    the operations. Right-click an operation to pin it (up to four pins).
    The Toolpath group has {{ <icon name="act-generate" /> }} **Generate** (Ctrl+G)
    and **Delete**. Inspect has {{ <icon name="act-show-paths" /> }} **Paths**,
    {{ <icon name="act-simulate" /> }} **Simulate** (Ctrl+M) and
    {{ <icon name="act-frame-all" /> }} **Frame** (F). Output has **Post** (Ctrl+P).
  - A section tab shows its operations in a row. If the tab is too narrow, the
    last ones fold behind a **More** door that lists all of them. A greyed
    operation says why in its tooltip.
  - **Simulate:** play the toolpath with **Simulate**, compare the machined stock
    with **Deviate**, show **Paths**, or **Frame** the scene.
  - **Post:** {{ <icon name="act-post" /> }} **Post** writes the program;
    **Save** and **Save As** save the project.
  - **Search commands** is the field at the right end of the tab row. Press
    **S** (when no text field has the keyboard) or click it, type a part of a
    name, a tab, a group or a menu path, and press Enter or click a row to run
    the command, whichever tab it is on. A command that cannot run now is
    listed greyed.
  - **Fold** folds the ribbon to its tab row so that the view gains the
    command row; **Open** brings it back. CamCraft keeps the choice for the
    next start.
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
  **Paths** in the Inspect group of the ribbon, and pick the wireframe look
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
  colour. It shows when paths show, and on the Simulate tab. It gives way to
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

Hover any ribbon button to read what it does. A greyed-out operation says
why in its tooltip, for example "No tool yet - add one (Setup > Tools)" or
"No stock yet - set up stock first (Setup > Stock)".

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
The ribbon shows the version number when there is room.

### Open an example project

A release package ships example projects in an `examples` folder beside
the program. Choose {{ <icon name="file-import" /> }} **Open** in the File
group on the **Setup** tab, then **Open example**, and pick a project. The list shows the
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
appears in the ribbon. Select it to open the release notes in your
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

The ribbon, its group captions, the operation tabs and the browser tree
take their sizes and colours from the theme, so text and glyphs read
clearly in both Horizon Day and Teal Night. Browser rows, their eye
toggles and context-menu rows carry accessibility labels, so a screen
reader or an automated test can name them.

The theme list on the **Appearance** page of **Settings** has **Dark** and
**Light** first, then the built-in themes of SolidCraft's look, such as
Nord, Gruvbox, Tokyo Night and SolidCraft 95. The short theme lists
(**View > Theme** and the ribbon's theme button) end in **More themes…**,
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

1. **Import a model.** Click {{ <icon name="folder-open" /> }} **Model** and pick an STL, OBJ or STEP file. If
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
   {{ <icon name="op-face" /> }} **Face** on the **2D** tab. Its page opens with tabs: Geometry, Heights,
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
