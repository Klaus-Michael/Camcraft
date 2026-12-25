+++
title = "Continuous 4-axis: rotary operations"
description = "Rotary Contour, Rotary Parallel, Rotary Offset, Rotary Flow and Rotary Guided: finishing and roughing work on a rotary."
weight = 3
+++

In continuous 4-axis work the rotary turns while the tool cuts. In CamCraft
this includes five **Rotary** operations: Rotary Contour, Rotary Parallel,
Rotary Offset, Rotary Flow and Rotary Guided. The first three machine a shape
of revolution, such as a shaft or cam blank. Rotary Flow machines the band
between picked guide chains; Rotary Guided runs passes the length of the part,
steered by picked guide chains.
Their settings, defaults and refusals are in the
[Multi-axis operations](@/guide/multi-axis/operations-multiaxis.md) reference; this page
covers what the reference does not: how the axis meets the machine, feed, posts
and a worked recipe.

## How the axis is found

On the Passes tab, **Rotation axis** states the operation's axis direction.
Without an operation axis, CamCraft uses the mounted machine's rotary line
through the work offset. With neither stated, it fits the axis from the mesh.
The model must agree with the resolved axis. A mismatch is refused by name.

Place the work offset on the rotary centreline. On an A table about X,
the axis runs along X. The posted letter comes from the mounted machine:
A on the Doosan DNM, microARC 4 or HRT210, and C on `millturn.mch`.
The machine check at post still judges reach and travel.

## Feed on a rotary move

`tormach.cps` uses inverse-time feed (`G93`) for simultaneous A-about-X
moves. Its time is the longer of two: the time for the tool to go
along the posted trajectory at the operation's feed, and the time for A to
turn at the rate that the machine file states. A move that turns A only
stays in `G94` with F in degrees per minute. `G94` comes back before each
move that is not a `G93` feed and at the section end. The machine file must
state the A rate (`max_normal_speed`), or the post refuses.
[Your first continuous 4-axis program](@/guide/getting-started/first-continuous-4axis-part.md)
reads such a program line by line.

`haas.cps` uses the same time law for an A about X, with
three differences that come from Haas's manuals. A move that turns A only
is a `G93` move too: in `G94` the control turns F into an A rate through
Setting 34 (the part diameter), which the post cannot see. A rapid that turns A is a `G93 G1` at the machine's
fastest stated linear feed, not a `G0`: in rapid, the Haas axes arrive at
different times. The F word is at most 45000, the largest `G93` F that the
Haas NGC manual allows. With the **Use rotary brake codes** option, M11
comes before the first `G93` move and M10 after the `G94`.

The other shipped posts write a plain F word without inverse-time or
degrees-per-minute conversion for a turning move. Where the machine file states a rotary's rate, the machine
check judges the move against it, and `fanuc-lathe.cps` refuses a C-axis
rapid when the machine states no C rate. For those posts, a control that requires inverse-time feed for simultaneous
moves cannot use the posted program as it stands.

## Posts for continuous rotary moves

Posts with TCP output write a rotary that changes while cutting:
`fanuc.cps` and `doosan-dnm.cps`. `tormach.cps` writes an A about X that
changes inside an operation without TCP: it turns each point into the
table's frame itself, keeps A counting past 360 (PathPilot does not roll A
over), and writes the moves that turn A in inverse time (`G93`), held to
the feed and to the machine's stated A rate. `haas.cps` also posts
continuous A-about-X moves without TCP, with the feed rules above. Posts
that do not support that mode refuse it. See
[Machines, kinematics and TCP](@/guide/multi-axis/machines-and-tcp.md).

## Checks

The rotary operations run a radial field check: the cutter's band against
the fitted skin, the stock and the part, for gouges. A mesh imported coarser
than promised gives its excess back from the allowance, and past that the
operation is refused. The stock is the setup's stock solid.

## End faces and the chuck

Rotary Parallel finishes the whole model, and that includes its two end
faces, down to the axis. A bar on a rotary is held at one end. If the
model ends where the bar goes on into the chuck, a pass on that end face
is a cut through the bar. Rotary Parallel thus reads the stock. Where the stock
goes on past an end of the model by more than one tool diameter, the
centre of the ball does not go past that end: the end face is left, and a
note on the operation names the end. Where the stock ends with the model,
or goes on by one tool diameter or less, the end face is cut to the axis.
Make the stock as long as the real bar, so that CamCraft sees the material
that is there, and prove a program with an air cut. No setting changes
this rule.

Rotary Offset takes two turns of the rotary for each level that cuts. The
shipped microARC 4 file states no A travel limit and permits continuous A
counts. The former -360..360 travel refusal no longer applies. A custom machine
file can state A travel; the post refuses a count past that limit. This
does not verify the control settings, cables or fixtures of a real machine.

## A rotary on the right side of the table

The walkthroughs ([indexed](@/guide/getting-started/first-4axis-part.md) and
[continuous](@/guide/getting-started/first-continuous-4axis-part.md)) put the
chuck at the -X end: X0 is at the free end face of the bar and the bar runs
to -X. A microARC 4 can also sit on the right side of the table. Then the chuck
is at the +X end and the bar runs to +X from X0. What changes:

1. **Machine file.** The sign of the rotary `axis` vector is the direction
   sense of A (`assets/machines/AGENTS.md`). On the right side the unit is
   turned end for end, so a positive A turns the part the other way about
   machine +X. Mount **Tormach 770MX + microARC 4 (right side)**
   (`tormach-770mx-microarc4-right.mch`). It is the left-side file
   `tormach-770mx-microarc4.mch` with `"axis": [-1.0, 0.0, 0.0]` on the
   `arc4` part. The Tormach post negates its A words for this file: a
   90 degree tilt posts as `G0 A-90` (pinned by
   `a_reversed_a_vector_posts_the_angle_negated` in
   `crates/app/tests/tormach_fourth_axis.rs`). Do not decide by the side of
   the table alone: decide by the MDI check below.
2. **Part orientation.** Put the free end face of the bar at G54 X0 and the
   chuck-side end at +X. Y0 and Z0 stay on the A centreline as before. Place
   the model and the stock so that the bar runs to +X from X0, as it sits on
   the machine. Rotary
   Parallel leaves the chuck-side end face of the model, now the +X end,
   when the stock goes on past it by more than one tool diameter; the note
   on the operation names the end. Make the stock as long as the real bar.
3. **Check the A sense on the machine.** In MDI, with the tool well clear,
   run `G0 A90` from A0. If the side that faces the front of the machine
   (-Y) comes to the top, use `tormach-770mx-microarc4.mch`. If the back
   (+Y) comes up, use the right-side file. Post again after a change. Do not
   run the program before this check passes.

**What the post gives.** The [indexed walkthrough](@/guide/getting-started/first-4axis-part.md)
part, turned end for end onto the right side with the right-side file, posts
the left-side program with the sign of each X, Y, I and J word changed. The Z
words do not change. The left-side A words are `G0 A-90`, `G0 A0`, `G0 A90`,
`G0 A180`, `G0 A0`. On the right side they are the same, but the face under
the bar posts `G0 A-180`. That is the same position as A180, but from A90 the
rotary turns 270 degrees the other way, not 90 degrees. Z is at `G53 G0 Z0`
before each index. The test `the_first_4axis_part_on_the_right_side_posts_the_turned_program`
(`crates/app/tests/first_4axis_part_right_side.rs`) pins this.

This page has no simulator reading for a right-side program yet, and none for a
PathPilot setting that also reverses A. If you set such a setting on the
control, A is reversed two times (once in the post, once in the control), so
use one of the two only, and prove it with the MDI check above and an air cut.

## Recipe: finishing a shaft on an A table

1. Mount the Doosan DNM or microARC 4 machine, and its post.
2. Import the shaft with its axis along X, and place the work offset on
   the rotary's centreline.
3. Add **Rotary Offset** to rough: set the radial **Stepdown** and the
   top and bottom stations.
4. Add **Rotary Parallel** with the ball tool, Cusp height 0.05, lead and
   side tilt at zero.
5. Run both and read the refusals, if any. Post with the Doosan post.

To rough with the same passes that finish the part, set a
**Stepdown (radial)** on the Passes tab of a Rotary Parallel in place of
Rotary Offset, with a **Stock to leave** for the finish. It then cuts its passes in levels,
from the outer radius of the stock down to the stock to leave, and skips
the moves that would cut only air. Finish with a second Rotary Parallel
without a stepdown. See
[Stepdown on Rotary Parallel](@/guide/multi-axis/operations-multiaxis.md#stepdown-on-rotary-parallel).

## Rotary Flow

Choose **Rotary Flow** in the desktop's **Multi-axis** group, or create a
`rotary_flow` operation through MCP. Use a ball-nose tool and pick guide
chains on the model. Two chains bound one band; three or more machine
successive bands. One helical chain can define a full revolution.
The operation checks the swept ball against the part. Its axis controls,
settings and refusals are in the
[Rotary Flow reference](@/guide/multi-axis/operations-multiaxis.md#rotary-flow).

To rough a part that is not round (an oval, a lobed part, a blade) from
bar stock, set a **Stepdown (radial)** on the Passes tab. The operation
then cuts the same pattern in levels, each held one stepdown inside the
level above, from the outer radius of the stock down to the stock to
leave, and skips the moves that would cut only air. A band that does not
cover the whole stock leaves a wall beside it, which a deep level's shank
can strike: verify then blocks the post.
Then finish with a second Rotary Flow without a stepdown. See
[Stepdown on Rotary Flow](@/guide/multi-axis/operations-multiaxis.md#stepdown-on-rotary-flow).

## Rotary Guided

Choose **Rotary Guided** in the desktop's **Multi-axis** group, next to
Rotary Flow, or create a `rotary_guided` operation through MCP. Use a
ball-nose tool and pick one or more guide chains on the model, such as a
flute edge of a twisted bar. Each pass runs the length of the part one way,
bent like the guides: the guides steer the passes and do not bound the
area. The passes cover the part all the way round; an **Axial window** on
the Passes tab limits them along the axis.

A worked recipe for a bar whose twist changes hand:

1. Mount the bar on the A axis as for Rotary Parallel, with a round stock
   over it.
2. Add **Rotary Guided** with a ball tool (for example a 6 mm ball).
3. On the Geometry tab, pick the edge chains of one flute: edges that run
   along the bar in the direction of the passes, not the end loops
   (Rotary Flow takes those). Ctrl+click adds each piece of the flute
   edge, and the chips read **Guide 1**. Pick a second chain for
   **Guide 2** where the first does not reach along the axis; guides
   that overlap along the axis must twist alike, or the operation
   refuses them by name.
4. Set **Cusp height** (or a stated **Stepover**) and, to machine part of
   the length, the **Axial window**.
5. Generate. The notes say where the twist changes hand; the A axis
   reverses there. Post with the Tormach PathPilot post: it is the post
   this kind's golden program and the catalog case pin.

To rough the bar with the same passes before the finish, set a
**Stepdown (radial)** on the Passes tab of a first Rotary Guided, with a
**Stock to leave** for the finish. It cuts the passes in levels, each held
one stepdown inside the level above, from the stock's outer radius down,
and skips the air. It needs the setup's stock and a centre-cutting ball.
Then finish with a second Rotary Guided without a stepdown. See
[Stepdown on Rotary Guided](@/guide/multi-axis/operations-multiaxis.md#stepdown-on-rotary-guided).

An end loop or another guide that turns back along the axis, two guides
that disagree at one station, a flat tool and a stated lead or side tilt are
refused by name. The settings and the full list are in the
[Rotary Guided reference](@/guide/multi-axis/operations-multiaxis.md#rotary-guided).

## Not implemented

- Wrapping a 2D drawing (engraving text or a pattern) around a cylinder.
  Engrave and Trace cut flat planes; no operation unrolls a drawing onto a
  rotary.
- Inverse-time feed for arbitrary rotary configurations. The Tormach and
  Haas continuous modes cover an A table about X.
- A setting for an axial limit of Rotary Parallel. The stock alone decides
  which end face is left.
