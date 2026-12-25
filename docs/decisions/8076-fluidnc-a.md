## #8076 - FluidNC post: the indexed and the turning A (slice 4)

**What was decided.** On the machine model "FluidNC 4-axis", `fluidnc.cps`
writes what `grbl.cps` writes on "Grbl 4-axis": an A index for a tilted
operation, A between the cuts at the safe height, and A in a cut in `G93`, with
the same refusals by name. The laws are in `8076-grbl-indexed-a.md` and
`8076-grbl-a-turning.md`. Turned setups (slice 3) stay refused. Every other
machine file keeps its output and its refusals.

- *One law, two posts.* The A logic moved out of `grbl.cps` into a prelude
  helper, `crates/post/src/post/rotary_a.rs`, as `wire_offset.rs` and
  `cut_resume.rs` are shared. Each post keeps its model name, its header notes
  and its 3-axis moves. `grbl.cps` posts the same bytes as before. A test posts
  each stream through both and compares every block and every refusal.
- *The declaration holds for one machine.* The engine names an operation that
  opens upright after a tilted one, unless the script declares
  `uprightReturn = true`. The new `uprightReturnModel` limits that declaration to
  one machine model, so FluidNC on each other machine keeps that refusal also.
  A script that does not state it is read as before.
- *The travel check assumes an A work offset of 0.* The post compares the
  programmed A with the A travel of the machine file. `G0 A180` with an A offset
  of 90 goes to machine A270, and the post cannot see that. The header, the
  template and the guide say so, and say to turn on the soft limits of A when an
  offset is used. Dropped: an allowed offset range in the machine file. It is a
  new key that states what the operator will set later, and nothing checks it.
  `grbl.cps` has the same limit and does not say it yet (#8076).
- *The template* states `safe_retract` -1, not 0: the FluidNC wiki uses `Z-1`
  for the top of Z in its own examples.

**Where each dialect choice comes from.** The public FluidNC wiki only
(http://wiki.fluidnc.com/en/), read 2026-12-22. No firmware source was read.

| Choice | Page |
|---|---|
| A is a rotary axis; its unit is what `steps_per_mm` says, so the template asks for steps per degree | `config/axes`: "ABC are considered rotary axes"; `steps_per_mm` "is really 'steps_per_gcode_unit'" |
| A is not scaled by `G20` / `G21` | `features/supported_gcodes`: "ABC are rotational and not affected by G20/21" |
| `G93` with an F on every `G1`; a rapid needs none | The same page: "an F word must appear on every line which has a G1, G2, or G3 motion"; `G93` "does not affect G0" |
| F = 1 / minutes | The same page: "the move should be completed in one divided by the F number minutes" |
| `G53 G0 Z` alone, then `G0 A` in the work offset | The same page: `G53` "is only active for the line it is on" |
| `M0` waits for the operator | The same page: "This will put the machine into hold mode", until cycle start |
| `T M6` (the option of #6663) before the lift and the index | `features/atc_manual`: retract before `M6`. The change can move the machine, so the section lifts and states its A after it |
| Lines of 79 characters at most | `support/alarm_and_error_codes`: "11: Line too long". No page states the length, so Grbl 1.1's bound stays |
| `max_normal_speed` = `max_rate_mm_per_min` | `config/axes`: rapids and feed moves "are capped here" for each axis. A lower cap on the control makes a `G93` move slower than its F |
| The control does not check the travel by default | `config/axes`: `soft_limits`, "Default: false". The post checks A against the machine file |
| The table holds its angle at a stop | `config/axes`: `idle_ms` 255 "will keep the motors enabled at all times"; any other value disables them after the last step; `idle_disable: false` keeps one axis on |

**Open: the maintainers decide.** Decisions 1 to 3 of the issue, and "refuse or
slow down at an axis limit" of slice 2, are read here as on Grbl 1.1. One answer
changes both posts.

**Considered and dropped.**

- A copy of the A logic in `fluidnc.cps`, as #3192 copied the 3-axis post. Two
  copies of a law that times a cut can part.
- `G94` for a turning cut. The wiki says that F is mm or degrees per minute
  "depending upon ... which axis or axes are moving". It does not say how a move
  that mixes them is read.
- `uprightReturn = true` for every machine. A tilt is refused there in any case,
  but the second refusal would be lost.

**Not verified: only a bench test can settle it.** Nothing here ran on a
control.

- `G0 A90` turns the table by 90 degrees, and brings the -Y face up.
- A `G93` line with X Y Z and A takes 1/F minutes, and all axes start and stop
  together. The same for a line that turns A alone.
- What the control does when the `max_rate` of A is lower than the machine file's.
- How far the planner rounds the corner between `G0 A` and the next `G0 X Y`.
  The wiki says that it combines motion commands and slows down in a corner
  only as much as `junction_deviation_mm` needs. Z is at the safe height there.
- What an `m6_macro` leaves of the modal state (`G90`, `G94`, `G21`). The post
  states them before `M6`, not after it, as on a 3-axis machine.
- With `T M6`, A stands at the angle of the last operation while the machine goes
  to the change position and to the tool setter.
- The longest line that the control and the sender take, and if they keep up
  with short `G93` lines.
- Where A0 is after homing, for an axis with no switch (`cycle: -1` sets
  `mpos_mm` and moves nothing), and if `max_travel_mm` covers a cut past 180.
- If the part and the fixture clear a long turn at the safe Z. A does not roll
  over and its word is absolute, so an index across the +/-180 seam turns the
  long way, close to a full turn (the golden `between.nc` steps from `A180` to
  `A-175`: 355 degrees for a step of 5). Their whole swing must clear at that
  height. The post does not check it. It is as on "Grbl 4-axis".

**Cost to change later.** One helper, two scripts and their tests, one template.
