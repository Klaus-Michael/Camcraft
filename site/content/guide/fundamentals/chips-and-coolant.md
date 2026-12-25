+++
title = "Chip evacuation and coolant"
description = "Getting chips out of deep cuts, and the coolant settings CamCraft writes."
weight = 5
+++

## The principles

**Chips must leave the cut.** A chip that stays in a deep pocket or slot gets
cut again. That heats the edge, scars the surface and can jam the tool. The
risk grows with depth, with narrow slots (where chips have nowhere to go) and
with sticky materials.

**Deep pockets and slots.** Cut in steps of limited depth rather than the
full flute length. A slot gives chips only the flute channel to escape, so use a
lighter cut, a lower stepdown or a tool with fewer flutes.

**Peck drilling.** In a deep hole, the drill retracts part way, or fully, between
pecks so chips are cleared and coolant can reach the tip. A hole deeper than
a few diameters usually needs it.

**Air, mist or flood.** Flood coolant cools and flushes chips, and suits steel
and deep cuts. Mist is lighter. A blast of air clears chips and avoids the
thermal shock of intermittent coolant on carbide, a common choice for
aluminium and plastics. Through-tool coolant delivers fluid at the tip
of a deep hole.

## What CamCraft does

- **Peck drilling.** The drill operation's **Cycle** offers **Peck** for
  chip breaking and **Deep peck (full retract)** for full withdrawal between
  pecks, alongside drilling, tapping and boring cycles. **Peck depth** sets
  the increment. **Dwell at bottom** applies to cycles that support it.
- **Stepdown** limits depth per level in pockets and slots.
- **Coolant** is a per-operation choice: **Off**, **Flood**, **Mist**,
  **Air** or **Through tool**. The post switches the machine's own
  code on for the operation. **Air** is an air blast that clears chips
  without a fluid. A choice the machine states no code for, such as air on a
  machine with no air entry, or through-tool coolant on a machine without
  it, blocks the post by name, rather than being written as a guess. Coolant
  modes are declared by the machine file; see
  [Machine types](@/guide/check-and-post/machines.md). A machine whose
  only coolant is air starts new operations on **Air**.
- **The default comes from the machine.** A new operation starts on the
  coolant that its machine file states as its default. The Grbl, grblHAL,
  TinyG and Sienci AltMill routers start new operations on **Off**: most
  hobby routers have no flood coolant, and their M8 pin is often unwired or
  drives something else. Flood and Mist stay on offer for a router that has
  them. A machine file that states no default starts new operations on
  **Flood**, or on its first coolant when it states no flood. An operation
  keeps the coolant that it stores, so an existing document posts as
  before.
- **A document keeps its own copy of the machine.** A document saved
  before this default existed still starts new operations on **Flood**.
  Choose the machine again in the machine picker to get its default.

CamCraft does not model chips, so it cannot tell you that a slot will pack. Read the
first cut.
