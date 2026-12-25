+++
title = "Keyboard and mouse"
description = "Every keyboard shortcut and pointer gesture, for Windows, Linux and macOS."
weight = 3
aliases = ["guide/keyboard-and-mouse/"]
+++

This page lists the keys and pointer gestures CamCraft binds today. Each row
was checked against the code. The keys use the platform's command key: Ctrl
on Windows and Linux, Cmd on macOS. Where a row says **Control**, the key is
the physical Control key on every platform, not Cmd. Anything not in a table
is in [Not bound yet](#not-bound-yet).

## File and Edit

| Action | Windows/Linux | macOS |
|---|---|---|
| New document | Ctrl+N | Cmd+N |
| Open a model | Ctrl+I | Cmd+I |
| Open a project | Ctrl+O | Cmd+O |
| Save | Ctrl+S | Cmd+S |
| Save As | Ctrl+Shift+S | Cmd+Shift+S |
| Post the program | Ctrl+P | Cmd+P |
| Quit | Ctrl+Q | Cmd+Q (the app menu's Quit does the same) |
| Undo | Ctrl+Z | Cmd+Z |
| Redo | Ctrl+Y or Ctrl+Shift+Y | Cmd+Y or Cmd+Shift+Y |
| Copy the selected operation | Ctrl+C | Cmd+C |
| Paste the copied operation | Ctrl+V | Cmd+V |
| Delete the selected item | Delete | Fn+Delete (the forward-delete key; not checked on hardware) |
| Commit a typed value (parameter and step-budget fields) | Enter | Enter (Return) |

New, open, save, post, quit, copy, paste and delete do nothing while a text
field has the keyboard, so a typed letter never opens a dialog. Undo and redo
work everywhere.

The keys that change the document behind a window (Delete, Copy, Paste,
Ctrl+G, Ctrl+M, F, P and I) also do nothing while a library, editor,
settings or prompt window is open, such as the Tool library, and the status
line says which window holds the key; the File keys (New, Open, Save, Post,
Quit) still work.

## Windows and prompts

Escape closes the top window of a stack: **Tips**, **Keyboard
shortcuts**, **Panel setups**, the **Set API key** entry and similar
windows. One press closes one window, never the one under it, and Escape
waits while a prompt is open. Closing the **Set API key** entry stores
nothing.

Enter never answers a prompt that asks for a decision. In **Unsaved
changes**, click **Save**, **Don't Save** or **Cancel**; in the overwrite
prompt, click **Save As**, **Overwrite** or **Cancel**. Escape and the
close button are **Cancel**.

## Operations

| Action | Windows/Linux | macOS |
|---|---|---|
| Generate the selected operation | Ctrl+G | Cmd+G |
| Simulate | Ctrl+M | Cmd+M |
| Search commands (outside a text field) | S | S |

## View

| Action | Windows/Linux | macOS |
|---|---|---|
| Frame the whole scene | F | F |
| Switch perspective and orthographic | P | P |
| Turn the view by 15 degrees | Arrow keys: Left, Right, Up or Down | Same |
| Turn the view by 90 degrees | Shift with an arrow key | Same |
| Zoom in or out by a factor of 1.25, about the view centre | PageUp or PageDown | Same |
| Measure features: arm or close (outside a text field) | I | I |
| Increase interface scale | Ctrl+Plus or Ctrl+Equals | Cmd+Plus or Cmd+Equals |
| Decrease interface scale | Ctrl+Minus | Cmd+Minus |
| Reset interface scale | Ctrl+0 | Cmd+0 |

## Viewport mouse

| Action | Windows/Linux | macOS |
|---|---|---|
| Orbit | Drag with the left button (past a 4 px travel), or drag with the middle button | Same. Middle-drag needs a middle button |
| Pan | Drag with the right button | Same |
| Zoom | Line or page mouse wheel, toward the cursor (see the wheel settings below) | Same |
| Pick (select a model, or a face, edge or vertex in those modes) | Left-click without dragging | Left-click without dragging |
| Snap to a standard view from the view compass | Left-click an axis tip (click it again for the opposite side) | Same |
| Frame all from the view compass | Left-click **Home** | Same |
| Orbit from the view compass | Drag on the compass | Same |

The wheel settings are in **Settings > Navigation**, under the mouse mapping:

- **Reverse zoom direction**: off by default. It flips the wheel, pinch and
  drag zoom. **SolidWorks** turns it on when you pick that mapping.
- **Zoom to the cursor**: on by default. Off zooms about the centre of the view.
- **Mouse wheel zoom speed**: 1.00x by default, from 0.25x to 4.00x. It scales
  each wheel notch.
- **Smooth wheel zoom**: on by default. Off applies each notch in one frame.

A 3Dconnexion SpaceMouse (or another multi-axis controller) moves the view
on Windows, in **Settings > Navigation** under **3D mouse navigation**:
tilt and twist to orbit, push sideways and up/down to pan, push in and pull
out to zoom, and roll to spin the view about the line of sight (**3D mouse
roll (Ry)**, on by default). The speed is 1x by default (0.1x to 5x), and
each of the six axes has its own invert switch; X, Y and Z are inverted by
default. The 3D mouse is on by default. It needs no setting in a project:
it is kept per user, like the wheel settings.

The arrow keys and the PageUp and PageDown keys act only when the pointer is
over the view, no field or control has the keyboard focus, and no menu or popup is open.
A playing simulation keeps the arrow keys. An open simulation keeps PageUp and
PageDown.

The Orbit and Pan rows are CamCraft's own mouse mapping, the default. To
change what the middle and right buttons do, open **Settings > Navigation**
and pick a **Mouse mapping**: Fusion, Onshape, SolidWorks, Creo, CATIA, NX,
Inventor, Alias, Maya, Blender, Tinkercad, OpenSCAD, FreeCAD or HFSS. The
list is the same as SolidCraft's, so both programs can use one mapping. The
line under the list tells what the mouse does, and the hint line in the view
follows the mapping. A left drag orbits in each mapping, unless the mapping
gives that drag another action with Shift or Alt held. The choice is kept for
you, not in the project.

The Orbit, Pan and Zoom buttons latch a tool for a **physical mouse**. The
tool owns a mouse drag with any mouse button. Direct touch and precision
trackpad gestures do not use this latched mouse tool.

A plain click on empty space in model mode clears the selection. A
right-click in the viewport does not open a menu; it starts the right drag
of the mouse mapping (a pan by default), so a right-click with no movement
does nothing.

## Touchscreen and touchpad

On a touchscreen, a tap picks and a one-finger drag orbits, as the left
button does. Two fingers pan the view, and a pinch zooms about the centre
of the gesture. A touch gesture keeps the view until the last finger
lifts, so lifting one finger never starts an orbit or a pick by mistake.

On a Windows precision touchpad, a two-finger move pans the view, and a
pinch zooms toward the pointer. A mouse wheel still zooms, as before.

While a gesture is in progress, the hint line in the view shows the touch
or touchpad controls in place of the mouse ones ("Touch: tap pick · 1
finger orbit · 2 fingers pan · pinch zoom"). These moves change only the
view: they are not undo steps.

A latched mouse tool does not change these touch and touchpad actions. A
mouse wheel that arrives as line or page scroll
keeps the mouse Zoom action. Direct touch owns the input while fingers are
on the screen, so a synthesized scroll cannot add a second pan or zoom.

## Move and rotate in the viewport bar

With Move or Rotate handles active, hold **Shift** while dragging a
handle to snap to the bar's **Snap** step. The initial move step is
1 mm; the initial rotation step is 90 degrees. Change Snap to suit the
job. Move distances follow the document's displayed units; angles use
degrees.

For a typed value, choose X, Y or Z in the viewport bar, enter a signed
distance or angle, then press **Enter** or choose **Set**. With both
handle sets visible, choose **Move value** or **Rotate value** first.
The value is a relative move or turn, not an absolute coordinate. A valid
entry uses the same undoable command as a handle drag. Invalid or
non-finite input is refused without moving the part.

## Picking modifiers

Picks in the viewport add to the open operation's geometry in Face, Edge and
Vertex modes. A plain click replaces the picks.

| Action | Windows/Linux | macOS |
|---|---|---|
| Replace the picks with this one | Click | Click |
| Add a face, vertex or edge to the picks | Ctrl+click or Shift+click | Cmd+click or Shift+click |
| Add one edge, or remove it if it is already picked (Edge mode) | Ctrl+click or Shift+click | Cmd+click or Shift+click |
| Pick the whole face loop the edge lies on (Edge mode) | Double-click the edge | Double-click the edge |
| Pick one mesh segment instead of the whole chain (Edge mode, boundaries) | Alt+click | Option+click |
| Remove an edge from the picks | Ctrl+click or Shift+click on the picked edge | Cmd+click or Shift+click on the picked edge |

These are the selection gestures of SolidCraft.

In a boundary, Ctrl or Shift (Cmd or Shift on macOS) toggles a pick, a double-click
on an edge closes the picks around their face loop, and Alt takes one segment, the
same keys as above. A double-click on a face takes the tangent faces. Ctrl-, Cmd- or
Shift-clicking a face or vertex that is already picked takes it back out, as for an
edge.

On macOS the picking modifier is Cmd (the platform command key), so Control
stays free for its secondary-click meaning.

## Select faces or edges with a box

Open an operation and choose Face or Edge selection mode. Hold Ctrl or Shift
(Cmd or Shift on macOS) and drag with the left button to add features to its
geometry. In a mouse mapping shared with SolidCraft (each one but CamCraft's own
and OpenSCAD), a plain left drag on empty space draws the box too, and the left
button moves no camera, as in SolidCraft. In CamCraft's own mapping a plain left
drag orbits. This gesture is unavailable while another geometry picker is
active: while a Start/Exit point pick or any other picker is collecting, a
drag does not draw a box and never replaces the operation's
machining geometry.

Drag to the right to select features wholly inside the box. Drag to the left
to select features inside or touching it. Hidden features are excluded unless
**Pick through** is on. The selection adds one undo step.

## Right-click menus

| Action | Windows/Linux | macOS |
|---|---|---|
| Operation in the browser: its menu (verbs and the retype list) | Right-click the row | Control-click or two-finger click |
| Model in the browser: use or stop using as a fixture | Right-click the row | Same |
| A setup's Operations row: Paste | Right-click the row | Same |
| A ribbon operation button: pin or unpin it | Right-click the button | Same |
| An error message line in a page or dialog: Copy message | Right-click the line | Same |

## Screen readers and field order

Each input on the operation pages has an accessible name for screen
readers: the label of its row. The fields of an operation page follow the
Tab and Enter field order. This includes the wire tab count and taper
angle, the sinker orbit vectors and turns, the EDM condition, the deburr
number of passes and the optimal load.

In a narrow Properties pane, for example at 1280 x 720, the **Set**
button of the STEP facet budget and the **Edit** button of the setup tool
list stay in reach.

## Not bound yet

These have no keyboard or mouse binding in the app today:

- Ctrl with the arrow keys to pan.
- A shortcut for Paths and Deviate, or for the commands of the Setup
  group (Setup, Stock, Origin, Tools).
- Select all (Cmd+A or Ctrl+A) outside a text field.
- In the default mouse mapping: pan with Ctrl, Shift or Alt drag, or with
  the middle button alone. Other mappings have these.
- Escape or Enter in the machine editor and the tool shape editor. Both
  hold a draft that you type, so no key applies it or drops it: use
  **Apply**, **Revert to mounted** or the close button.
- A middle-click without a drag (it does nothing).
