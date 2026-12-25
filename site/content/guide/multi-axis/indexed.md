+++
title = "Indexed work: 3+1 and 3+2"
description = "Turn the rotary to a fixed angle, then cut with ordinary 3-axis operations."
weight = 2
+++

Indexed work keeps the rotary axes still while the tool cuts. The tool or
the part is held at one orientation for the whole operation, so the cut
itself is ordinary 3-axis work. Use it for several faces of one part in one
setup, for reaching an angled face, and for shorter tools on deep features.

CamCraft has one control for both kinds: the **Tilted plane (3+2)** group on
a planar operation. It is not a separate machine mode.

## Setting it up

1. Mount a machine file with the rotary you need (see the
   [shipped list](@/guide/multi-axis/_index.md)).
2. Add a planar operation. These accept the tilt: Face, 2D Contour,
   2D Pocket, Slot, Trace, 2D Adaptive, Offset 2D, Engrave, 2D Chamfer
   and Circular. Drilling, the 3D and multi-axis operations, turning,
   Trochoidal Slot, Probe and Plasma do not carry one.
3. In its properties tick **Tilted plane (3+2)**. Set **Tool axis A** and
   **Tool axis B** (degrees) and the **Plane origin** X, Y and Z (the point
   the cut plane is anchored at, in world mm). A is limited to -90..90 and B
   to -180..180 at command creation; anything else is refused. C is left to
   the machine.
4. Every move of the operation holds that one pose. The operation's picks,
   offsets and boundaries are read in the tilted plane, with the plane's own X
   and Y.

Each operation carries its own tilt, so one setup can hold several indexes:
set a different tilt on each operation. Changing the tilt is an ordinary
undoable parameter edit.

**3+1** is a tilt with A set and B at zero on a machine with one A table
(`doosan-dnm.mch`, `haas-vf2-hrt210.mch`, `tormach-770mx-microarc4.mch`). **3+2** sets both A and B
on a machine with two rotaries (`tilthead.mch`).

## The work offset at each index

On a machine with a table rotary, the work offset is placed in the
setup frame, and the indexed post turns the table about the rotary's
centreline. `tormach.cps` and `haas.cps` write their tilted path in the
indexed frame, so the work offset's Y0 and Z0 must lie on the A centreline;
each says so in a note at the first index. The index swing check makes the same assumption: the
WCS origin sits on the rotary's line. A setup whose WCS origin is somewhere
else (a first side with its work zero on the stock top) states how far the
origin is from the pivot, and the check measures from there
([Index swing](@/guide/multi-axis/checks.md#index-swing)).

How an index posts depends on the post:

- `tormach.cps` writes A alone, as `G0 A..` after a retract to the machine's
  safe Z, at the start of a section. On an indexed face it writes no A word
  on a cutting move. It refuses a B or C tilt, an A past the stated travel,
  an arc under a tilt (a tilted path is chords), a move other than a
  straight `G0` / `G1` that turns A, and a tilt on a machine with no A about
  X. An A that turns inside an operation is written in `G93` (see
  [Continuous 4-axis](@/guide/multi-axis/continuous-4-axis.md)).
- `haas.cps` writes A the same way, as `G53 G0 Z` to the machine's safe Z
  and then `G0 A..` alone, at the start of a section, with `M11` before it
  and `M10` after it when the **Use rotary brake codes** option is on. It
  turns A back to 0 at the end of the program. It refuses a B or C tilt, an
  A past the stated travel, an arc, a canned cycle or a probe move on an
  indexed A or one that turns A, an A that turns inside an operation on a
  machine that states no A rate, and a tilt on a machine with no A about X.
  An A that turns inside an operation is written in `G93` (see
  [Continuous 4-axis](@/guide/multi-axis/continuous-4-axis.md)).
- `fanuc.cps` and `doosan-dnm.cps` with `machine.rtcp` true arm `G43.4` and
  write the angles (see [Machines, kinematics and TCP](@/guide/multi-axis/machines-and-tcp.md)).
- `mach4.cps` supports indexed AC table-table work with measured pivot
  data. It refuses simultaneous rotary motion. Use the example trunnion
  only after replacing its invented dimensions with measured values.
- Other posts refuse the tilt.

## A DXF in a 3+2 setup

When a second setup carries the stock from the model and turns it with a
part alignment (for example A -90), the old top face of the stock stands on
its side. `import_dxf` into that setup lies the profile on the setup's own
top plane: the height is the highest Z of the turned stock in the setup
frame, which is the stock top that `get_job` shows. The plane must be flat
in the setup frame, so the turn is about Z only. The XY origin and the turn
about Z are those of the stock before the alignment, so the alignment does
not move the profile. A model stock that is tilted without an alignment that
explains the tilt, and a stock with no finite top, are refused by name.
`import_svg`, `insert_text` and `insert_outline_text` name the same reason
when the stock has no flat top. An upright stock and each plain 3-axis
setup keep their placement.

## What is checked

- The machine check at post: a tilt on a machine that states no tilting
  rotary, an angle outside a rotary's travel, and a pose the machine's only
  rotary cannot reach are each named and block the post.
- Control-side cutter compensation does not ride a tilted 2D Contour: choose
  **In computer**.
- Tool shank and holder against the part and fixtures along tilted moves.
- The index swing: see [Checks](@/guide/multi-axis/checks.md).

![Unsafe CamCraft indexed facing example with gouge warnings over a rectangular workpiece](../../../images/guide/op-indexed-3plus2.png)

**Unsafe example. Do not post or machine.** The screenshot shows an earlier
path for `Indexed Face1` in `examples/guide-multiaxis.camproj`. It shows
**30 gouge warnings** where the cutter intrudes into the protected finish
surface and **1 first-traverse-low warning**. After a tool change, the first
traverse can cross any part of the stock. In the screenshot, the highest
corner is 11.114 mm along the tilted tool axis from the plane origin and the
clearance height is only 10 mm along that axis.

The saved operation now sets the clearance height to 34 mm and Top Z to
30 mm, with a 1.5 mm stepdown. In the operation's height reference, the
highest corner of the stock is at 31.114 mm. The first cut removes at most
1.114 mm of stock, and the clearance height is above that corner. The
regenerated path still has **51 gouge warnings** where it crosses the
protected finish surface. Post refuses the project while these warnings stay.

For a machining setup, set the clearance height above the stock and all
fixtures. Align the tilted plane and its origin with the intended face,
then correct the cut depth and cutting boundary so the cutter clears the
protected finished model. Regenerate the toolpath and verify there are no
gouge or collision warnings before posting or machining. A posed program
that stock simulation reports as "not judged" has not passed a safety
check. See [Checks](@/guide/multi-axis/checks.md).

## Recipe: a three-sided block, 3+1

On a machine with an A table (for example the Tormach microARC 4 file).

1. Clamp the block on the rotary and place the work offset on its
   centreline.
2. Op 1: 2D Pocket or Face on the top, no tilt (A0).
3. Op 2: copy it, tick **Tilted plane (3+2)**, A = 90, B = 0, and set the
   Plane origin to the point on that face.
4. Op 3: the same with A = -90.
5. Run each operation, then Post.

On a one-A-axis table, this tilted-plane control reaches A angles from
-90 to 90 degrees. To reach the opposite face, use a second setup with
**Flip over X** part alignment. Use planar operations without a tilted plane
in that aligned setup; combining setup alignment with a tilted plane is refused.

## Recipe: an angled hole, 3+2

CamCraft's Drill operation carries no tilt, so a hole off the vertical is
cut as a circle: on a machine with a tilt-head, add a **Circular** operation
(a circular pocket about a stated centre and radius), tick **Tilted plane
(3+2)**, set A and B so the tool axis runs along the hole, set the Plane
origin on the hole's entry point, and set the depth. A drilling cycle at an
angle is not implemented.

## Not implemented

- Tilted drilling cycles.
- Judging a tilted program in the stock simulation: a posed program is
  reported "not judged" by name rather than judged as if the tool stood
  vertical. The reach and shank checks above still run.
