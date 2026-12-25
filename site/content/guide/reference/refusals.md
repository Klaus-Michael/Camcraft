+++
title = "Reading a refusal"
description = "Why CamCraft refused, and how to fix it."
weight = 3
aliases = ["guide/refusals/"]
+++

CamCraft refuses rather than guess. A refusal is not a crash: the document
is unchanged and nothing unsafe was written. Every refusal names what is
wrong, and usually what to do about it.

## Where refusals appear

- **A refused post** opens the **Post refused** window with the reason. It
  says that nothing was written to the file, and that a program already
  there is unchanged. The status line says it too ("nothing was written"),
  and so do the MCP `post` error and a script's post error, which name the
  target: "nothing was written; a file already at ... is unchanged", or, for
  a folder of programs, "nothing was written to ...". The window opens over the centre of the visible 3D
  view. Equivalent findings for the same operation share one row with
  their move ranges and counts, and a supported cause (for example a flute
  shorter than the cut) and one fix show above the findings. **Details**
  keeps the whole gate diagnostic available to copy. The window stays until you close it, post
  successfully, or open another document. If you edit the document while
  it is open, it tells you the document has changed since, so post again
  to check it.
- **A refused change** (an edit, a new setup, a stock change) shows its
  reason on the page you edited or on the status line, and the change is
  not made.
- **A refused generation** shows its reason on the operation's page. When
  the reason names a place on the part, it is underlined: click it to
  frame that spot in the viewport.
- **A greyed-out button** says in its tooltip why it is unavailable.

## Common post refusals

| The message says | What it means | What to do |
|---|---|---|
| `<operation>: no toolpath yet - generate it first` | The operation was never generated. | Select it and click **Generate**. |
| `<operation>: inputs moved since generation - regenerate before posting` | The model, stock, tool, work offset or the operation's settings changed after it was generated. | Generate it again. |
| `post blocked - <operation>: <n> warning(s): ...` | The operation's own checks found something unsafe. | Read the warnings. The flagged moves are marked in the viewport; fix the setting or geometry they name. |
| `gouge: program cuts below the model ...` | Simulating the whole program found material removed from the part. | Use **Simulate** and **Deviate** to find where, then fix the operation that cuts there. |
| `... - fix the tool before posting` | An operation's tool is missing or cannot cut that kind of operation. | Pick a suitable tool on the operation's Geometry tab. |
| `... violates 'Do not touch' ...` | A generated or modified toolpath brings the flutes, shank or holder closer than the stated clearance to a protected face or edge. | Increase clearance room, retract height or machining boundaries and regenerate; the post blocks NC output until clear. |
| `<operation>: its last generation failed (...) - fix the cause and generate it again` | The last generation of the operation was refused, and the operation stores that failure. The old toolpath is kept for reference only. | Fix the cause that the reason names and generate it again. |

A machine-limit refusal names the axis or setting and the limit the
mounted machine states. Either the program really is outside the machine's
range (move the work offset or the part, or choose another machine), or
the machine file's number is wrong (check it against the machine's
manual).

For a message that is not in this table, look it up by what you see on the
[Troubleshooting](@/guide/reference/troubleshooting.md) page.

## A failed operation

When a generation is refused, CamCraft stores the failure on the operation:
the reason, the spot on the part when the reason names one, and the inputs
that it read. The operation then reads **Failed** on every place that
shows an operation's state: the properties band and pill, the browser row
and pill ("1 failed"), and the Issues card. The reason is told once, in a
failed row on the Issues card with a **Regenerate** button; a failed
generation opens the card at that row. The properties band says "See
Issues" with a link to the row, and the red "failed" word on the browser row
opens the card too. The status bar does not repeat the reason. The failure is saved with the project
and an undo or a redo of the refused generation brings it back or removes it
as one step.

- **The old toolpath stays for reference.** The band reads "N moves from an
  earlier run, not current". It is never posted. The post refuses a failed
  operation by its reason.
- **An edit of the inputs ends the failure.** The operation then reads stale
  or never. Undo of that edit brings the failure back.
- **A successful generation removes the failure.** Its undo puts it back.
- **A refusal about the program ahead** (the previous-operations rest mode)
  ends when the operation ahead is repaired.
- **No record without inputs.** If the stock or the source is gone, nothing
  is stored. The refusal shows, the toolpath reads stale and the post
  refuses it.
- **Older programs.** A file with a failure still opens in an older version,
  which reads the toolpath as stale and refuses to post it.

Scripts and MCP report `"status": "failed"` and a `failure` field with the
message and the spot for a failed operation.

## Geometry and generation

The table quotes the identifying part of each message. The full message
also gives the operation, dimensions or picked geometry.

An operation that is refused for a bad number names the field and its
rule, for example "stepdown must be greater than 0 (got -3)". Correct the
named field.

| The message says | What it means | What to do |
|---|---|---|
| `the open area is too narrow for the ... tool and ... stock to leave at every level` | 3D Pocket has no cutter-centre space after tool clearance and allowance. | Use a smaller tool, review the allowance, or pick a larger machinable area. |
| `rest Adaptive cannot hold the optimal load at (X, Y), Z...: the lightest step still loads the tool to ...% of its diameter against ...%` | A rest Adaptive pass meets a corner too sharp or a gap too narrow for this tool: even its lightest step loads the tool past the optimal load. | Use a larger corner radius on the part, or choose **Waterline** or **Offset rings** for the rest pass. A smaller tool is not offered as the fix, because it does not always get through. |
| `the stock band around the part ... is narrower than the tool (<d> diameter, <leave> stock to leave per wall): no cutter position fits.` | A stock-source 2D Pocket, 2D Adaptive or 2D Offset around kept part material has no room where the cutter fits. On a rectangular stock-and-part band, the message also names `minimum side width`; curved, concave or multi-island bands omit that width. All lengths use the document units. | Use a smaller tool, a wider stock margin, or cut the outside with a **2D Contour**. When another pocket in the same operation can still be cut, generation succeeds and lists each unreached band in the notes instead. |
| `the tool '<tool>' is <d> wide and the slot is <w> wide[ with <leave> left on each wall]: choose a tool of <room> or less` (or `no tool fits - make the stock to leave smaller`) | A Slot edit or tool change leaves the tool wider than `width - 2 * stock_to_leave`. | Pick a tool at or below the stated width, widen the slot, or reduce **Stock to leave**. |
| `stock-source chamfer breaks into a part; chamfer with the part as source` | The chamfer cut on stock crosses the kept part. | Set the part as the chamfer source and generate again. |
| `the entry ramp angle must be 0 (one chord) or between 0 and 90 degrees` | The entry angle is outside its allowed range. | Use a finite entry angle below 90 degrees. Zero requests one chord. |
| `the ramp angle must be between 0 and 90 degrees` | A link ramp needs a positive angle strictly below 90 degrees. | Correct the link angle. The entry and link settings are separate. |
| Boundary chains touch or cross | The selected edges do not define an unambiguous area between them. | Select two separate boundaries that do not touch or cross. |
| An open Contour has no clear air side | The part does not establish which side of the open run is outside material. | Correct the picked edge or source. Do not assume that reversing the run makes it safe. |
| A stock-edge Contour cannot determine its side | Inside/Outside needs stock beside the run; Auto needs a part on one consistent side at every cut level. | Check the source and Side. A stock run is offset by tool radius plus allowance, not cut on its centreline. |
| A 3D Pocket names a shank or holder at Bottom Z | A wider tool band reaches material at the requested depth; contact is also refused. | Raise **Bottom of Part Z** or use a longer-reaching tool. This conservative check does not credit lateral room or previous cuts. |
| Bore needs more than 4,096 rings | The hole/tool combination exceeds the bounded ring plan. | Check the hole dimensions and use a suitable larger cutter. |
| `the ... mm hole at (...) is too wide for one helix with a ... mm cutter` | A Helical Bore hole is wider than one helix clears to the centre: twice the tool diameter for a flat end mill. A core would stay at the floor, or come loose in a through hole. | Use the Rings strategy or a larger tool. |
| `the helix in the ... mm hole at (...) descends at ... deg, steeper than 15 deg` | A Helical Bore hole is only a little wider than the tool, so one turn of the helix is short and the helix descends almost as a plunge. | Set the stepdown (the helix pitch) to the value that the message gives, or use the Rings strategy. |
| `Side Auto cannot tell which side of the picked ring holds the material at Z ...` | Auto read the part at the ring's own level and the two levels disagree, or material is on both sides. | Set **Side** to Inside or Outside yourself. |
| `the picked ring at (x, y) meets its wall at no level below the part top Z ...` | The chosen side of a picked Contour ring stands in the part at every level, so the cutter would cut only air at the top. | If the ring bounds a hole, set Side to Inside; otherwise check the tool containment. |
| `bore (G86) requires a spindle stop before rapid retract - expanded boring is not supported by this post` | A Drill with the **Bore** cycle on Heidenhain, Grbl, TinyG or Carvera, which cannot stop the spindle before the retract. | Use another post or another cycle. Ordinary drilling still posts. |
| `operation <operation>: is a left-hand tap, but this post script does not declare leftHandTapping ...` | The selected post writes no left-hand tapping cycle. Only the Haas post writes one (G74 under M04). | Use the Haas post, or use a right-hand tap. |
| `operation <operation>: is a chip-break tap (a rigid tap with a peck), but this post script does not declare tapChipBreak ...` | The selected post writes no tapping cycle that backs the tap out between pecks. Only the Fanuc post writes one (`Q` on `G84` after `M29 S`). | Use the Fanuc post with its **Rigid tap M29 before G84** option on, or set **Cycle** to Tap (rigid). |
| `canned cycle G84 (tap) with a chip-break peck ... - refused: Q on G84 is a peck only in rigid mode ...` | The Fanuc post has its **Rigid tap M29 before G84** option off, so the program does not state rigid mode. | Turn the option on, or set **Cycle** to Tap (rigid). |
| `chip-break tap at (x, y): state the peck depth ...` | A Drill with the **Tap (rigid, chip break)** cycle has **Peck depth** on Auto. A tap has no Auto peck. | Enter the peck depth. |
| `C rotary ... not along Z` | A machine file's C axis is tilted off Z, or its axis is not a finite vector. | Correct the machine file. A -Z axis is allowed. |
| A STEP curve subdivision is refused | An edge or swept generator is discontinuous, non-finite or exceeds the evaluation budget. | Repair or re-export the STEP geometry. The refusal names the edge or face; do not increase tolerances to hide a discontinuity. |
| `model '...' was imported incomplete` | A STEP closed shell meshes open, so its missing walls prevent a trusted gouge check. Every operation on it is refused at the post. | Re-export a sound model or import an STL. A larger facet budget is not a repair for missing walls. |
| `mesh may have nested or overlapping shells` | An inward mesh shell can describe a cavity, so automatic orientation is ambiguous. | Re-export separate non-overlapping solids. Isolated closed inward STL and OBJ solids are corrected at import, with a note. |
| `'Do not touch' item ... is also in the operation's machining selection` | The same face, patch or edge chain was placed in both the cutting selection and **Do not touch**. | Remove the conflicting item from one list. |
| `the opening traverse from the tool-change position runs at Z ... over an unknown X/Y and can pass within ... mm of 'Do not touch' ... (top Z ...): raise the clearance height to at least Z ...` | The first move of a program comes from the tool-change position, whose X and Y are not known, at the operation's start height. The top of a protected item plus its clearance stands above that height, so the traverse could pass it too close. The post refuses; the toolpath and the G-code are never moved. On a tilted or posed setup the message says how far under the item the traverse runs. | Raise the operation's clearance height to the Z (or by the amount) that the message names. |
| `cannot cut clear of protected 'Do not touch' ...: no safe cutting room remains` | Subtracting full-tool keep-out volumes around protected faces or edges leaves no room to machine. | Reduce **Clearance**, pick a smaller tool/holder, or shrink the protected area. |
| `cannot face down to Cut Z <z> clear of protected 'Do not touch' <items>: <n> lower facing level(s) have no safe room, so the face would stop at Z <reached> ...` | A protected item leaves no safe facing room on one or more lower levels, so Face cannot reach **Cut Z**. | Set **Cut Z** to the reported depth, reduce **Clearance**, or remove the protected item. |
| `control or wear compensation does not ride a Ramp or Helix entry or level transition - its descent runs on the lead-in and the ring before G41/G42 engages ...` | Under **In control (G41/G42)** or **Wear (G41/G42)** compensation, a Ramp or Helix descends before G41/G42 engages, so the cutter-radius or wear register does not apply and could cut the wall. | Pick a **Plunge** or **Arc** entry and level transition, or switch to **In computer** compensation. |
| `... - the 'Do not touch' keep-out of ... takes part of the region` | On 2D Adaptive, the area left clear of the protected items is too narrow for the method (for Trochoidal: no single channel for the lanes). | Use **Method = Spiral**, reduce **Clearance**, or shrink the protected area. |
| `Rotary Guided: every pass comes within the ... mm clearance of 'Do not touch' ... - nothing is left to cut` (also Rotary Parallel) | Every pass of the rotary finish comes nearer than the clearance to a protected item, so nothing is left to cut. | Reduce **Clearance**, or remove the protected item, or use a smaller tool. |
| `Rotary Guided: a link between passes comes within the ... mm clearance of 'Do not touch' ... - raise the retract (and clearance) radius` (also Rotary Parallel) | A pass stopped short of a protected item, but the link that carries the tool over it (the Lift, or the radial relink) runs too near the item. | Raise the **Retract** (and **Clearance**) radius so the links pass over the item, or reduce the "Do not touch" **Clearance**. |
| `the bore '<port>' of the sleeve '<sleeve>' does not run along the sleeve's axis` | A turning tool assembly starts at a VDI sleeve whose bore frame is not along the sleeve's own +Z (it is across the sleeve, or it points back). The lathe station of the boring bar is then not known. | Correct the bore frame of the sleeve so that it runs along the sleeve's axis. Other lathe stations are not available yet. |
| `'<component>' has no lathe body, but another component of the stack has one` | In a turning tool assembly, one component has a lathe body and another component (not the insert) has none. The clearance is read on all bodies together, so a component without a body would not be checked. | Give the named component a lathe body, or remove the lathe bodies of all components of the stack. |
| `'<bar>' in the bore '<port>' of '<holder>' has no seat: ...` | In a turning tool assembly, a bar (or an adapter) in a round or Weldon bore has no known position in the bore. The bore can be in a VDI sleeve, in an adapter in the sleeve, or in a round-shank adapter. The component with the bore states no bore stop and the bar states no overhang, or the bar sits so deep that the cutting point is inside a bore. Without a seat the bar would be modelled fully out of the bore and the sleeve or adapter too far from the tip. | State the bore stop of the named bore (the depth where the bar sits) or the bar's overhang, or correct the depth. |
| `the overhang <n> mm of '<bar>' in the bore '<port>' of '<holder>' is refused: ...` | In a turning tool assembly, a bar (or an adapter) in a round or Weldon bore states its overhang: the distance from the nose face of the bore to the cutting point. The overhang is 0 mm or less, it is so long that no part of the shank stays in the bore, or it is so short that the shank would go past the bore stop. | Correct the overhang: more than 0 mm, shorter than the distance from the bar's shank end to its cutting point, and not shorter than the bar on the bore stop. |
| `'<bar>' does not run along the axis of '<root>'` | In a turning tool assembly, the bar is not along the axis of the root (a VDI sleeve, or a root with a round or Weldon shank, such as a round-shank adapter that holds the bar in its bore or on a face coupling). For example, an adapter between them, or a face coupling across the root, turns the bar across the axis. The lathe station of the bar is then not known. | Correct the bore frame of the adapter so that the bar runs along the root's axis. |
| `the cutting point of the insert '<insert>' stands <n> mm from the axis of '<bar>' in X, on the side that orientation <q> does not cut toward` | In a turning tool assembly, a bar along the spindle has its cutting point on the side of its axis that is opposite to the side that the orientation states. The axis is the axis of the bore that the bar is in, and the axis of the root (a head or a port off the bar's axis does not change it). Usually the bar is turned half a turn in its bore. The nose centre would be calculated on the wrong side of the cutting point, and nose radius compensation would use the wrong side. This check does not need a lathe body. | Set the turn of the bar in its bore so that the insert points to the side of the orientation, or state the orientation of the side where the insert is. |
| `the cutting point of the insert '<insert>' stands <n> mm off centre height` | In a turning tool assembly, the insert's cutting point is more than 0.01 mm off the turning plane, for example because the bar is turned in its bore. The part would be turned to a wrong diameter, and a face to the centre would leave a pip. | Set the turn of the bar in its bore so that the insert is on centre height, or correct the seat frame. |

For a reduced-fidelity model, Cross Drill checks include the model's
excess in entry, reach, holder and part clearances. A refusal means those
checks cannot establish clearance with that uncertainty. Use a more
accurate model or change the setup; do not reduce the safety clearance to
hide the finding.

## EDM and controller data

| The message says | What it means | What to do |
|---|---|---|
| `... has <n> closed rings (<m> openings) - a profile is one ring ...` | A wire profile selection holds more than one ring. | Pick the edge chains of the one ring to cut, or the die face with its one opening. |
| A 4-axis wire cut asks for tabs or no-core burnout | Those features are supported on one-profile cuts only. | Remove them or use a one-profile contour. |
| A taper machine does not state its angle or corner rule | The control's lean cannot be determined safely. | Complete the machine's `edm.taper_angle` data from its control documentation. |
| Sodick refuses taper or 4-axis work | The shipped Sodick post supports 2-axis contours only. | Use a supported vertical contour or a post verified for your control and cut type. |
| A wire taper edit names missing limits or guides | The machine lacks `edm.max_taper_deg`, the angle exceeds it, or a U/V machine lacks guide planes. Apply refuses the edit. | Use zero taper or supply verified machine data and an angle within its limit. The ALC400G taper figure alone is insufficient. |
| Sodick names unsupported control-side compensation | A G41/G42 H offset would change a wire-centre path outside CamCraft's verification. The affected section's cutting blocks are suppressed. | Use the verified generated centre path; do not add unverified control-side offsets. |
| Heidenhain cannot make a setup-change retract | The section has no safe work clearance above stock. | Correct its heights and regenerate. A setup-change stop must first clear the work. |
| Sinker overburn or an incomplete orbit vector | Gap and orbit radius cannot produce the requested size, or the machine lacks the needed orbit data. | Review the electrode size, condition, orbit and machine data. See [Wire and sinker EDM](@/guide/operations/operations-edm.md). |
| `first X/Y traverse with no clearance height stated` | grblHAL, Carvera, TinyG, Tormach or Mazak cannot position safely without a clearance or retract plane. | Set the operation heights and generate again. For a standalone CL stream, supply the plane. |
| Tormach lathe has no stock or clearance plane | The post cannot establish the safe one-axis approach to or departure from G30. | Supply the stock and required heights. Check the stored G30 position at the control. |

Tool import, numbering and body placement refusals are explained in
[Tools and tool libraries](@/guide/set-up/tools.md).

## When you think a refusal is wrong

Report it on the
[issue tracker](https://github.com/NeoTech/Camcraft/issues) with the
message and, if you can, the project file. A refusal that blocks a safe
program is a bug. A program that would gouge or collide and was **not**
refused is a worse one: please report those first.
