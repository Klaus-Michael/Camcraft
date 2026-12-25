+++
title = "Machine types"
description = "Mill, router, lathe, mill-turn (live tooling), plasma and EDM: what each allows and how it changes setups and posting."
weight = 3
aliases = ["guide/machines/"]
+++

A machine file (`.mch`) declares a **kind**: `mill`, `router`, `lathe`, `mill-turn`,
`plasma`, `wire_edm`, `sinker_edm`, `waterjet` or `laser`. A file that declares
nothing is read from its axes (a mill unless it has a lathe's X/Z pair or
a turning rotary); plasma, EDM, waterjet and laser are never guessed, only
declared. The kind decides
which operations the document accepts, which posts the picker lists and
which limits the program is checked against. See [Setups](@/guide/set-up/setups.md)
for mounting a machine and [Reading a refusal](@/guide/reference/refusals.md) for the
messages below. For how the machine file differs from the post, and where
both sit between CAD and the machine, see
[Model to Machine](@/guide/model-to-machine.md#machine-file-and-post-what-each-one-answers).

| Kind | Operation families allowed | Posts that serve it | Shipped machine files |
|---|---|---|---|
| Mill | Milling 2D, Milling 3D, Drilling, Multi-axis | every milling post | VMC 3-axis, Tilt-head 5-axis, Tormach, Carvera |
| Router | the same operations as Mill, with router options | every milling post | Tormach 24R, xsTECH, Sienci AltMill |
| Lathe | Turning, plus the axial Drill | Fanuc Lathe, Haas Lathe, Tormach PathPilot Lathe, Siemens Sinumerik Lathe (808D and 801T, drafted), Centroid CNC12 Lathe (drafted), Doosan Puma Lathe (drafted) | Turning center 2-axis, Tormach 8L, 15L, 15LX |
| Mill-turn (live tooling) | milling and turning | every milling and lathe post, except Heidenhain Klartext | Multitasking 5-axis |
| Plasma | Plasma Profile only | Tormach PathPilot Plasma | Tormach 1300PL |
| Wire / sinker EDM | Wire Contour (wire EDM); Sinker Burn, Side Burn (sinker EDM) | Generic ISO Wire EDM, Sodick Wire EDM (Mark 21), Sodick Wire EDM (LN2W), Agie Wire EDM (AgieVision), G-EDM Wire EDM, Brother HS Wire EDM; Sinker EDM (ISO) | Sodick ALC400G, Sodick AQ600L (complete their EDM data), AGIECUT Classic 2S (template, for the Agie Wire EDM (AgieVision) post only), G-EDM Wire EDM (template, for the G-EDM Wire EDM post; enter your travels and conditions), Brother HS-70A (enter its travels; replace the example conditions); supply a sinker machine file |

A **waterjet** machine file needs linear X and Y axes; Z is optional. It
is refused by name if it states a spindle, live tooling, a rotary axis or
milling coolant. The matching **Waterjet nozzle** tool kind turns no spindle
(its rpm must be zero), needs a positive kerf, and can hold cut recipes per
material and thickness: cut feed, kerf, pierce time, abrasive delay,
re-pierce time and pierce method. The machine check judges X/Y travel and
feed limits, including arc extremes, and says which Z and spindle checks do
not apply. The [Waterjet Profile](@/guide/operations/operations-waterjet.md)
operation cuts on it. CamCraft does not post it yet: the post gate refuses
a waterjet operation by name, and no built-in post serves a waterjet
machine. The supplied `waterjet-iso.cps` runs only through the standalone
post tool, which runs no checks.

A **laser** machine file has the same rules as a waterjet file: linear X
and Y axes, an optional Z (the focus height), and no spindle, live
tooling, rotary axis or coolant. Its tool is a **Laser head**: no spindle
(rpm zero), a positive kerf, and no cut recipes (the operation states the
power and the feed). The machine check judges the same X/Y travel and
feed limits. The [Laser Profile](@/guide/operations/operations-laser.md)
operation cuts on it, and the built-in **Grbl 1.1 Laser** post
(`grbl-laser.cps`, not verified on a control) posts it. The stock
simulation does not judge laser removal, and the post gate says so.

The picker lists posts for the setup's machine kind. A loaded post also
refuses by name any operation or move that it cannot express.

## Mill

The default. The ribbon shows the milling groups (2D, Drill, 3D, Probe).
Rotary axes in the file add the Multi-axis group with the rotary and multi-axis
operations; an axis that states a leaning direction (a tilting head or
trunnion) tilts the cutter, while a C table only turns the part. A program
that asks for a tilt the machine cannot hold is refused by name.

For setting up 3+2, continuous 4-axis and 5-axis work, which machines and
posts allow it and what is checked, see
[4-axis and 5-axis machining](@/guide/multi-axis/_index.md).

Checked against the machine file at post, when it states them: axis travel
(arc bulges included), feed ceilings, spindle rpm range, spindle power,
tool length and diameter against the tool table, changer capacity, and
rotary letters and angles.

A machine file can also state the length of a slide (`stroke`, in mm, on
an axis). Then the check judges the whole span that a program reaches in one
set-up, not only each position: a move from X-300 to X+300 is refused on a
500 mm slide. Rapids and arc bulges count. A program that fits still gets a
note, because the file does not say where the preset stands on the slide:
check at the control that the preset leaves the whole span on the slide.
A shipped file states a stroke only where a public source gives the length
of the slide. Where two sources give different lengths, the file keeps the
smaller one (the Tormach PCNC 1100 Z is 16.25 in). A lathe or a plasma
table states no stroke, because no span check reads one on its kind. The
machine editor shows the stroke in the list of axes, for example
`stroke 500 mm`. No span is judged on an axis that states no stroke.

The Z slide carries the spindle, so its span is measured at the gauge line:
the tip Z plus the length of the tool. Two tools of different lengths in one
set-up move the Z slide by their difference too, even on a flat program. A
tool that states no length cannot be judged on a Z stroke, and the check
refuses it by name. The span check runs at post, on pattern copies, in the
NC simulation of an external program (with the installed tool length) and
in the simulation viewer.

Posts: Fanuc (the default), Haas, Siemens 840D, Heidenhain, Mazak,
Tormach PathPilot, Doosan DNM, Makera Carvera and Centroid CNC12 Mill (drafted). Machine files:
`3axis-vmc`, `vmc`, `tilthead`, the Carvera pair and the Tormach mills.
To exchange tool tables with Tormach PathPilot (`.csv`) or Hurco WinMax
(`.TCM`), see
[Machine tool tables](@/guide/set-up/tools.md#machine-tool-tables-tormach-pathpilot-and-hurco-winmax).

The library also has the **Makera Z1 Pro** (`makera-z1-pro.mch`), which
posts through the Makera Carvera post. Its file states X and Y ±200 mm and
Z ±100 mm of travel, a 13000 rpm spindle, and 2000 mm/min on each axis for
the cutting feed and the rapid.

The **3040 router (FluidNC)** (`fluidnc-3040.mch`) is a mill file for a
generic 3040 hobby router, and posts through the **FluidNC** post. The post
writes the Grbl 1.1 words, posts drill cycles as plain moves and a tool
change as `M0`, and its header says that the post is not verified on a
machine. If your FluidNC configuration has a manual ATC (`atc_manual:`),
a tool changer, an `m6_macro:` or several spindles, set the post's
**Tool change** option to **T M6**: each tool change is then `T<n> M6`
after a lift, without an additional `M0` stop. A manual ATC still pauses
for you to change the tool. The machine file holds typical values, not
the data sheet of one maker: X ±300 mm, Y ±400 mm and Z ±70 mm of travel, an 800 W spindle from
6000 to 24000 rpm, a manual collet change, no coolant and no safe retract.
X and Y cut at 2000 mm/min with a 2500 mm/min rapid; Z cuts at 800 mm/min
with a 1000 mm/min rapid. Confirm each value for your own machine in the
Machines file editor before you post. **FluidNC 4-axis**
(`fluidnc-4axis.mch`) is an example for a FluidNC mill with an A table about
+X; see "FluidNC A axis" in [Posting](@/guide/check-and-post/posting.md).
**Doosan DNM 5700** is the 3-axis machine; **Doosan DNM 5700 + rotary
table** is the separate rotary configuration. Pick the one that matches
your installed hardware.

The {{ <icon name="tree-machine" /> }} Machine page has a **Library** picker and **Load other**, **Edit** and
**Clear** actions. The overview shows the file's stated limits. A blank
means **not stated**. The editor names invalid inputs and blocks saving
until all refusals are fixed. The editor shows the spindle min/max speed
refusal only under the two speed fields, not under the spindle power field.

The Machines file editor adds, moves and removes the axes of a machine.
It also reverses a linear axis and sets the direction of a rotary axis.

For a trunnion or a tilting head, the **Rotaries and limits** group has the
fields of each rotary: **pivot** and **offset** (three numbers, for example
`0, 0, -80`), **zero offset** in degrees, and **rollover** (true or false).
**Offset** is measured from the rotary that carries it, so only a rotary
that a rotary carries has it. A machine with a rotary also has **Tool-tip
control (RTCP)**: true when the control keeps the tool tip in place as the
rotaries turn. An empty field means not stated.

The post reads these control and tooling settings from the machine file.

- `controller.haas_control` selects `classic` or `ngc` for the Haas post
  when **Control generation** is set to **From machine**. The Haas VF-7
  Classic template selects `classic`. If the field is absent, the post
  uses NGC.
- `controller.work_offset_max` is the last preset row of the control. The
  post refuses a higher work offset and names the setup.
- `general.pallet_changer` is true or false. True means the machine has a
  two-pallet shuttle. The LinuxCNC post then writes M60 between two sections
  that name different pallets, after the retract, and only for those two
  names. A value that is not true or false is refused by name. A program
  that names a third pallet, or that names a pallet on only some sections,
  is refused by name. The post reads the pallet from the program stream.
- `tooling.marking_head` states the marking head of a plasma, waterjet or
  laser machine: `{ "dx": 2.0, "dy": -1.0, "on_code": 110, "off_code": 111 }`.
  `dx` and `dy` are the position of the marking head from the cutting head,
  in the length unit of the file. `on_code` and `off_code` are M code
  numbers from 1 to 999. A code that the control already uses (M0-M9, M30,
  M60, M200-M213) is refused by name, and so are two equal codes, an
  offset of zero, and a marking head on a different machine kind. A Center
  Punch that marks with the marking head needs this block.
- `tooling.max_tool_number` is the highest tool number of the tool table.
  Every post refuses a higher tool number by name, before it writes the
  program: "tool number ... is above the machine tool table maximum ...".
  Renumber the tool, or state the control's real limit in the machine file.
  A machine that states no limit keeps the post's own rule. The shipped
  Tormach PathPilot mills state 1000, and the PathPilot lathes 99.
- `tooling.d_number: "tool-number"` makes the Siemens 840D post write a
  cutting edge D equal to the tool number T.
- `tooling.spindle_mount` states the taper of the spindle. Each taper of
  the holder library is a spindle mount, SK50 included.
- `tooling.tool_change` can state a manual tool change: `manual` or
  `manual-retract-top`. A post that does not write that manual tool change
  refuses such a machine by name.
- `tooling.manual_change_verified` states that a `manual-retract-top`
  machine is checked for that procedure:
  `{ "m92_is_change_position": true, "halts_on_m0": true }`. The first flag
  says that the M92 Z datum is the upper tool change position. The second
  flag says that the control stops the program at M0. Set each flag only
  after you check it at the machine. The two Heidenhain posts refuse a
  `manual-retract-top` machine unless both flags are true, and the message
  names each missing flag. A project saved before this field keeps an older
  copy of the machine without it, and the posts refuse that copy too. Load
  the machine again from the machine library or its `.mch` file, then post.

The **Fehlmann Picomax 55** file states its travel limits, rigid tapping,
5 preset rows, tool numbers up to 254 and the two flags of its manual tool
change. It also states a cutting feed limit for each axis: 11,000 mm/min
for X and Y and 6,000 mm/min for Z. A milling feed above the limit of an
axis is refused at post, and the message names the move and the axis. The
library also has the
**Haas VF-2SS YT** (`haas-vf2ssyt.mch`), with -508 to 508 mm of Y travel.

In the browser's View controls, select **Show work envelope** to draw the
active setup's machine travel as an outline. Mount a machine first. The
outline uses its stated travel and the work origin. A mill's outline
stands on the table plane (Z = 0) and keeps its full Z travel height,
even when the machine's program-space travel reaches below the table. X
and Y keep the setup's work origin as their reference; the tooltip states
these references. Missing travel data
produces a reason instead of a guessed volume. This is a display aid;
posting still checks the path against the machine limits.

Below it, select **Show machine** to draw a generated model of the machine
around the part: a block for the table and for each slide, and a cylinder
for the spindle. The model is made from the travels and the spindle body
size that the machine file states. Its sizes are loose, and its place
against the part is not judged. The table top stands on the floor (the
grid). The spindle nose stands over the setup's work origin, at the top of
the Z travel. During a simulation the nose follows the tool, and each
slide moves by the axis values of the frame. The part stands still in the
viewport, so the machine moves about it. This version draws 3-axis mills
only. A machine with a rotary axis, a lathe, or a machine file with no
part tree or no spindle body size keeps the checkbox disabled, and the
tooltip names the reason. This is a display aid too; it changes no check
and no posted program.

Common refusals: `a <kind> operation cannot run on its setup's milling
machine` (a turning or plasma operation on a mill), `move <i> tilts the
tool; <machine> states no tilting rotary`, and `move <i> commands <axis>
<angle> deg, the travel is <lo>..<hi>`.

## LinuxCNC 3-axis

For a LinuxCNC mill, mount **LinuxCNC 3-axis**
(`linuxcnc-3axis.mch`) and select the **LinuxCNC** post
(`linuxcnc.cps`, program extension `.ngc`). This is a generic example:
check the travel, feeds and spindle limits against the real machine.
It supports three linear axes; rotary work, tilted moves and control
compensation G41/G42 are refused.

The default retract is **G53** to the machine's stated `safe_retract` Z.
The generic file deliberately supplies none: posting refuses until you
state a safe retract or select a suitable alternative. **G28** and **G30**
use the controller's stored Z position only. **None** leaves that move to
the controller or M6 remap. Check those controller settings before use.

The post normally writes G43 H after M6. Turn off **Write G43 H after
M6** only when the remap applies tool length itself. Path control defaults
to G64 P with a 0.025 mm blend tolerance; G61 requests exact path.
Rigid tapping uses G33.1 and requires stated rigid-tapping support and a
spindle encoder. The generic file makes no such claim. Floating-holder
tapping uses G84.

The library also includes **Mikron WF3 DCM (LinuxCNC)**
(`mikron-wf3-dcm-linuxcnc.mch`), a Mikron WF3 DCM retrofitted with
LinuxCNC and EtherCAT servos, on the same **LinuxCNC** post. It states
program-coordinate travel X and Y ±500 mm and Z ±350 mm, X and Z at
3000 mm/min, Y at 2100 mm/min, a 3000 rpm ISO 40 spindle and flood coolant
(M8). The tool change is manual. It states no rigid tapping: tap with a
floating holder (G84) or thread mill, or state rigid tapping after you
connect the spindle index. It states no safe retract, so the retract choice
above applies to it too.

## Router

A router declares `router` in its machine file. It follows the mill's
operation, posting and safety rules, using its stated travel, spindle
range and tool table. The Tormach 24R, xsTECH, Sienci AltMill, Shapeoko, X-Carve and Genmitsu
3030-PROVer Ultra files declare this kind.

The library also has the **Maxicam S0609** (`maxicam-s0609.mch`), a
router with strokes of 600 mm in X, 900 mm in Y and 100 mm in Z from the work
origin, a 6000 mm/min rapid in X and Y, a 1.5 kW spindle, one manual tool
position and no rigid tapping. The file states no Z rapid, spindle speed,
feed, coolant, tool mount or safe retract, so set those on the setup where
the job needs them. Its description records a Weihong NK105 G2 control,
without a software version, and the file names no post: choose the post in
the setup.

Router options stay in the **Milling** workspace; there is no separate
Router tab. On the Setups page, **Sheet job** groups the sheet size, thickness,
Z zero, spoilboard allowance and clamp clearance. The 2D clearing pages
offer **Corner relief** for dogbone and T-bone reliefs. These controls are
also offered when no machine is mounted. A plain mill does not offer a
new router option, but switching machines keeps existing sheet jobs and
relief settings available instead of hiding or discarding them.

For example, mount **Sienci AltMill 4x4**, then use **Sheet job** to state
an 18 mm sheet with Z zero at its top and a 0.3 mm through-cut allowance.
Its deepest cut is then Z -18.3 mm. State the real hold-down clearance
before applying. Mounting a router does not relax the mill's checks:
an out-of-travel move or excessive spindle rpm is refused by name.

The library also supplies **Sienci AltMill 2x4**, **4x4** and **4x8**
machines, paired with the **grblHAL** post. For hobby frames it supplies
**Carbide 3D Shapeoko 5 Pro** (4x4, 4x2 and 2x2), **Inventables X-Carve
2021 1000 mm**, **Inventables X-Carve Pro** (4x4 and 4x2) and **SainSmart
Genmitsu 3030-PROVer Ultra**, paired with the **Grbl 1.1** post. These
files state only the travel and the spindle that the makers publish (the
3030-PROVer Ultra also states its 2,000 mm/min axis rate). They state no
machine-Z retract, so the Z lift stays in the work offset, and each tool
change is an M0 stop. The Shapeoko files state that Carbide Motion runs
the program. Carbide 3D's guide "Supported G-codes" lists M6 as the tool
change of Carbide Motion and M0 as program pause and end, so on a
Shapeoko the post refuses each M0 stop by name: a tool change after the
first tool, and a Program stop after an operation. Post each tool as its
own program.
**grblHAL 3-axis** and
**TinyG 3-axis** are generic controller examples. Check their travel,
spindle and retract settings against your actual machine before use. For a
complete sheet-goods walkthrough on the Sienci AltMill 4x4 (plus shop-router
notes for RichAuto DSP A11), see
[Your first router part](@/guide/getting-started/first-router-part.md).

## Lathe

The work spindle turns the part; X is a diameter. The ribbon shows Turning
and Drill (the axial Drill). Milling operations are refused on a lathe,
and the Drill is admitted only because a hole down the spindle axis is the
turret's simplest hole: a hole off the axis is refused by name.

A lathe setup can state a **workholding rpm limit**, the chuck or collet's
rated maximum. Under constant surface speed (G96) the posted rpm ceiling is
the lowest of the machine's, the tool's and the workholding's. Under
constant rpm (G97) an operation over the limit is refused at the program
gate, never silently capped. Slide strokes are judged on the posted path.

The Tormach 8L, 15L Slant-PRO and 15LX Slant-PRO files state rigid
tapping (from their operator manuals), so the Machines window shows **yes**
for them. In the viewport, a lathe's spindle axis lies from left to right
and its work envelope is a cylinder about that axis.

Posts: Fanuc Lathe (the default for a lathe), Tormach PathPilot Lathe,
and Siemens Sinumerik Lathe (808D and 801T, drafted — a user with the
machine must run an air cut and submit a **Machine support report** before
the row says **supported**).

Common refusals: `a Drill operation would be posted on the work spindle
with a hole off the spindle axis (X.. Y.. from the work offset)`, `turns
the work at <rpm> rpm (G97), over setup '<name>''s workholding maximum of
<limit> rpm`, `move <i> reaches <v> in <axis>, the stroke is <lo>..<hi>`,
and `<post> does not serve <machine>, a turning machine` (a milling post
on a lathe setup).

## Mill-turn

> **Two meanings of "mill-turn".**
>
> - **Mill-turn (live tooling)**: a lathe, or a multitasking turning
>   centre, that also mills with driven tools in its turret, usually with
>   a C axis and sometimes a Y axis. This is the machine kind that
>   CamCraft calls **Mill-turn**: the built-in `millturn.mch`
>   (Multitasking 5-axis) and the **Mill-turning** workspace.
> - **Turning on a mill**: a mill used as a lathe. The part turns in the
>   mill spindle, the lathe tools stand on the table, and each tool has
>   its own work offset. A setup on a mill states this as part-in-spindle
>   mode, over MCP only (`set_part_in_spindle`, `set_table_station`). It
>   admits turning and an axial Drill, needs the collet's maximum rpm, and
>   posts through the Tormach PathPilot milling post. **The collet nose and
>   the neighbouring table tools are not checked for collisions yet**
>   ([issue #3408](https://github.com/NeoTech/Camcraft/issues/3408)): check
>   those clearances yourself before you run the program.
>
> In this guide, "mill-turn" always means the live-tooling kind.

Both families are admitted: turning on the work spindle and milling with
live tooling on the tool spindle (the C axis). Its posts are every milling
and lathe post except Heidenhain Klartext. For a live-tool move the machine's C rate is what is judged,
and the work's chuck rpm limit applies to sections that run on the work
spindle. Each shipped post script declares its dialect in
`capabilities` (1 = milling, 2 = turning).

A machine can state its C rotary axis along -Z in its `.mch` file. CamCraft
then reads positive C as clockwise about +Z. It flips an asymmetric C
travel range for the machine check, and the Fanuc Lathe post writes C
negated. The setup sheet says so under MACHINE AXES: "C rotary turns
clockwise about +Z (-Z axis) - posted C is negated for this machine". A C
axis that is not along Z, or whose axis is not a finite vector, is
refused by name. Curved (arc) moves can now ride a C turn: CamCraft
breaks them into short chords within tolerance.

Common refusals: `<post> is not a turning post - on <machine>, a mill-turning
machine, these sections turn the work` (turning sections through a milling
post), the same off-axis Drill refusal as a lathe, and `turns the work on
the C axis at up to <rpm> rpm ... over setup '<name>''s workholding
maximum`.

## Plasma

A tool-less cut: no spindle, so rpm and spindle power are not judged, and a
plasma machine file that states a spindle or a rotary is refused. Z is the
torch lifter, owned by the control (pierce and cut height), so Z depth and
Z travel are skipped with a named note. XY travel, XY feed and the changer
count are checked. Only the Plasma Profile operation exists, and it is
admitted on a plasma table only (not on a mill-turn machine). A spindle word, a
tilted or a turned move is refused, and the plasma laws (cut order,
crossing, kerf, tip-up) run at the post gate. The 3D stock simulation does
not run for a torch.

Post: Tormach PathPilot Plasma, the default, and the only post that serves
plasma. Machine file: `tormach-1300pl`.

Common refusals: `a <kind> operation is <family> work - a plasma table
cuts only plasma operations`, `tool <n> states <rpm> rpm - a plasma table
has no spindle to turn`, `move <i> tilts or turns the tool - <machine>
states no rotary axis`, and, when the machine file is read, `a plasma
machine has no spindle - a torch states no rpm, power, speed range or
tapping` and `a plasma table cuts flat sheet in X and Y - it states no
rotary axis`.

## Laser

A machine file can declare the `laser` kind, and a tool can be a laser
head. The [Laser Profile](@/guide/operations/operations-laser.md)
operation cuts on it. The **Grbl 1.1 Laser** post, the default for a laser
machine, is the only post that serves it. The 3D stock simulation does not
judge laser removal, and the post gate says so. Machine file:
`grbl-laser.mch`.

## Wire and sinker EDM

The library includes **Sodick ALC400G** (`sodick-alc400g.mch`): X/Y
travel is 400/300 mm and U/V travel is 150/150 mm. The file states X
and Y as the full stroke each way from the work origin, because it
cannot know where the work origin is on the table; U and V are centred
on the vertical wire. Its stated taper maximum is 25 degrees at 130 mm work height.
The file ships an example starter set: the conditions `C110`,
`C120` and `C130`, guide heights 0 and 130 mm, and automatic threading.
These are not Sodick figures. Replace them with the rows of your
control's condition table and your machine's guide heights before you
cut ([Conditions](@/guide/operations/operations-edm.md#wire-edm-the-machine-the-wire-and-the-post)).
The file supplies no wire diameter list and no EDM codes. The Sodick
post writes a vertical 2-axis cut only, so it refuses a taper.
The ALC400G control has not been confirmed to match the Mark 21 post.

The library also includes **Sodick AQ600L** (`sodick-aq600l.mch`) for
the LN2W control. Its default post is **Sodick Wire EDM (LN2W)**. The
file states X/Y travel 600/400 mm and U/V travel 80/80 mm: check these
figures against the specification sheet of your machine. It states a
taper maximum of 15 degrees, the limit of the standard guides in
Sodick's training manual for the LN1W / LN2W control. A steeper taper
needs other guides and flush nozzles: if your machine has them, raise
`edm.max_taper_deg`. The file states no wire diameter list, so enter
the wire sizes of your machine there. The conditions `C001`, `C002` and
`C903` and the guide heights are examples. Replace them before you cut.

The **Sodick Wire EDM (LN2W)** post starts each cut in this order:
`G00 X Y U0. V0.` on one line, `Z0.`, `T91`, `T84`, `T94`, the `C` word,
then the first `G01`. Set Z0 at the control to the height of the upper
head above the part. The post writes no `G20` or `G21`, because the
LN2W control refuses `G21`: it posts millimetre documents only, and the
unit setting of the control must be millimetres. The post writes
a constant taper as a 4-axis program: after the `C` word it
writes `TP` (the cut's bottom above the worktable), `TN` (the cut's
top above the worktable) and `G74`. Each cut is `G01 X Y U V`: X Y on
the cut's bottom, U V the top minus the bottom. `G75` follows the last
cut. CamCraft does not know the fixture height, so you set it in the
post option **Part bottom above the worktable (mm)**. If you do not set
it, the post refuses each taper. The option is the `TP` of the first
tapered cut of the program: the height of that cut's bottom above the
worktable. A later tapered cut with a different bottom height gets a
`TP` that is moved by the difference. Each section note names the work
Z that its `TP` stands for (for example `TP 13. IS WORK Z8. ABOVE THE
WORKTABLE`), so check that plane on the machine. The post refuses a
tapered cut whose bottom is below the worktable by these numbers. The
option holds one height for the
program, so post the tapers of each setup as their own program. The
post refuses a 4-axis cut with two profiles, an arc in a tapered cut,
the angle form (`G51` / `G52` `A`) and a wire offset (G41 / G42) in a
taper. Its output has not been verified on a control.

The LN2W post can also let the control apply the wire offset. Set the
Wire Contour compensation to control (see
[Wire Contour](@/guide/operations/operations-edm.md#wire-contour)). The
post then writes the part contour under G41 / G42 Hnnn before the
lead-in, with one register for each pass from H001, and G40 on each
lead-out. It refuses a lead-in or a lead-out that is shorter than the
offset radius.

The **Sodick Wire EDM (Mark 21)** program header names the Mark 21 /
EX21 control. It warns that LN1W/LN2W is not supported (the `G21` alarm
E00170 and other taper words). It states the threading that the program
does: T91 with AWT.

Wire Contour runs on a machine file that declares `wire_edm`. The
**Generic ISO Wire EDM** post takes its EDM words from the file's
`edm.codes`. A user `.cps` file can also declare `wireEdm` in its manifest.
The **Sodick Wire EDM (Mark 21)** post writes 2-axis contours. It refuses
taper and 4-axis cuts. Its output has not been verified on a Sodick control.
The **G-EDM Wire EDM** post writes one 2-axis contour for a G-EDM
controller (G-RBLv3). It needs no `edm.codes`: you set the spark power at
the controller. Thread the wire at the start point before you start the
program. It refuses taper, 4-axis cuts, skims and wire offset (G41 / G42).
Its output has not been verified on a G-EDM controller.

For an angle-word taper, the machine must state `edm.taper_angle`,
including its side rule and mitre or cone corner rule. The generic wire
post writes that stated angle word. Verification uses the same corner
rule. Do not substitute another control's codes or corner rule.

The sinker EDM kind admits Sinker Burn and Sinker Side Burn on a machine
file that declares `sinker_edm`. **Sinker EDM (ISO)** takes every EDM code
from the file's `edm.codes`. The Machine window's sinker condition table
lets you edit each condition's wear rate and notes. Use measured data for
your electrode and work material.
The operations, their settings and their refusals are in
[Wire and sinker EDM](@/guide/operations/operations-edm.md).

## Changing a setup's machine

Operations are judged against the machine at post, so switching a setup to
another machine does not rewrite its operations; an operation the new kind
does not admit, or a limit the new file states, is refused when you post.
A post that does not serve the machine's kind is filtered out of the
picker and, if mounted anyway, refused by name at post (`<post> does not
serve <machine>, a <kind> machine`).
