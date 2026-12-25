+++
title = "5-axis simultaneous"
description = "Swarf, flow, contour and roughing with the tool axis moving: lead, side tilt and the tilt limit."
weight = 4
+++

In simultaneous 5-axis work the **tool axis moves relative to the part**
while the linear axes follow. The machine can turn the head, the work, or both.
CamCraft has eight operations for it: 5-Axis Contour, 5-Axis Parallel,
5-Axis Flow, Swarf, Advanced Swarf, Multi-Axis Rough, Multi-Axis Contour
and Multi-Axis Deburr, all in the **Multi-axis** group.
Each operation's settings, defaults, lead, side tilt, max tilt, shank avoidance
and refusals are in the
[Multi-axis operations](@/guide/multi-axis/operations-multiaxis.md) reference. This page
covers what that reference leaves out: what the machine and post must offer,
the checks, and a recipe.

## What it needs

- A machine that tilts in two directions: `tilthead.mch` is the only shipped
  file with two tilting rotaries. The example trunnion `ac-trunnion-mach4.mch`
  tilts with A and turns the part with C, but its post `mach4.cps` refuses a
  simultaneous move. The Doosan and microARC 4 files have a
  single A table, which can reach a pose only in the plane across A; the
  machine check refuses a pose it cannot reach.
- A post that writes TCP: `fanuc.cps` or `doosan-dnm.cps`. Every other
  shipped post lacks this simultaneous 5-axis mode. The Tormach and Haas
  posts support continuous A-about-X work, which is a different mode.
  The Mach4 post supports indexed AC work only. The Haas post also writes a
  simultaneous section on an A B trunnion without TCP: it solves the joint
  positions itself and writes them in G93 inverse time (see
  [Posting](@/guide/check-and-post/posting.md)).

## Checks

See [Checks](@/guide/multi-axis/checks.md). In short: the machine check judges
the posed moves against rotary travel, the leaning-tool reach laws judge the
shank and holder against the part and fixtures, and the stock simulation
does not judge posed programs.

## Recipe: finishing a ruled wall with Swarf

1. Mount `tilthead.mch` with `fanuc.cps` or `doosan-dnm.cps`.
2. Import a part with a ruled wall (a bladed or tapered side wall).
3. Add **Swarf** with a ball-nose tool. Leave lead and side tilt at
   zero, set Max tilt to 90, and leave **Stepover** empty so Cusp height
   sets it.
4. Run it. If the model is doubly curved, the refusal names it; use
   **5-Axis Parallel** instead.
5. Post, then read the machine check and any warnings before cutting.

## Not implemented

- General singularity avoidance for arbitrary machine configurations.
  The supported A/B joint solver keeps its previous state and refuses
  cutting branch flips, but does not model every control's rotary dynamics.
- A complete machine-body collision simulation. A stated spindle body
  participates in fixture checks; that does not prove clearance for every
  machine head, table, cable or other component.
- Judging a posed program in the stock simulation.
