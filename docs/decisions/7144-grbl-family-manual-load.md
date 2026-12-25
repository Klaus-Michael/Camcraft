## #7144 - grblHAL and FluidNC: stops for a hand-loaded tool

**What was decided.**

- `assets/posts/grblhal.cps` and `assets/posts/fluidnc.cps` declare
  `manualLoadTools = true` and write the stops of `linuxcnc.cps`: Z up,
  `M5`, a line for a control that will not jog (below),
  `(MSG, LOAD T<n> BY HAND - SET Z ZERO - <name>)`, `M0`, Z up again;
  and after the tool's last operation Z up,
  `(MSG, REMOVE T<n> BY HAND - <name>)`, `M0`. No `T<n> M6`. The program's
  first tool gets its load stop too.
- The message asks for the Z zero, because these two posts write no length
  offset (`G43` / `G43.1`). The name goes last: the FluidNC post cuts a
  comment at 79 characters, and the cut must not take the request.
- **One difference from the other posts.** On a machine that states no
  `safe_retract`, the lift is a `G0 Z` in the work offset. It is left out
  before the stop of the program's first tool, because that tool's Z zero is
  not set yet, and the move could go down. The lift after the stop stays.

**For the maintainers to confirm** (the conservative side is in the code):

1. *Grbl 1.1 (`grbl.cps`).* It also refuses a marked tool. The issue lists
   the posts that write `M6`, and it writes none, so it is left out. If it
   is included, it posts the same text as FluidNC in its M0 mode.
2. *FluidNC with "Tool change" on "T M6".* A hand-loaded tool is refused by
   name. The other option is the `LOAD` stop with `M0` between the `T<n> M6`
   tools; then the control still names the last M6 tool, and point 3 applies.
3. *grblHAL programs with hand-loaded and `M6` tools.* Refused by name, in
   both orders. The post never touches the length offset, so the offset of
   the last M6 tool stays active. A Z zero set by hand under it is right for
   that tool and wrong for the next M6 tool. Other options: write `G49`
   after the load stop (this breaks the rule of this post that it never
   removes an offset, and the zero still moves for a later M6 tool), or post
   the stops and rely on the operator.
4. *A program stop between two operations of one hand-loaded tool.* No
   second `LOAD` stop (#7127, point 5). For an unmarked tool these posts do
   ask again after a stop (#3445). The other option repeats the `LOAD`
   message and `M0`.
5. *The other posts of the issue's list* (haas, fanuc, doosan-dnm, mazak,
   sinumerik, sinumerik-810m, tinyg, carvera, heidenhain) keep the refusal
   of the engine. #7144 stays open for them.

**Why.** The refusal stopped any program with a marked tool, also on FluidNC
in its M0 mode, which never calls a changer.

**The Z zero at the load stop (review of #8074).** The stop asks for a Z
zero, but `M0` is a hold and the control may refuse a jog in it.

- *Documented.* FluidNC wiki, "Supported G-Codes": `M0` puts the machine in
  hold mode until a cycle start. FluidNC wiki, "Commands and Settings": many
  commands cannot be used in states other than idle or alarm (it does not
  name `$J`); a reset in hold clears the motion buffer and keeps the
  position. Grbl 1.1 wiki, "Jogging": a jog is accepted only in the Idle and
  Jog states. grblHAL wiki, "Additional or extended settings": `$341=0` is a
  manual tool change with touch off by jogging, at an `M6`. We found no
  grblHAL page that says what is allowed at `M0`, and no page of either
  control on a probe move or `G10 L20` in hold.
- *Reported by the reviewer from the controllers' source, which we did not
  read.* Both controls refuse `$J=` in the hold of an `M0`; grblHAL accepts
  it in its own tool-change state.
- *Run by nobody on a machine.* All of it, and also whether a probe move or
  `G10 L20` is accepted at the stop.

*The risk that stays.* An operator who resumes without a new zero cuts with
the previous tool's Z zero: a longer tool cuts deeper than planned. The
program cannot detect this.

*What the posts write now.* The stop is the same. One more line stands
before the `LOAD` message:

- program's first tool:
  `(MSG, IF IT WILL NOT JOG - RESET, SET Z ZERO, START AT THE TOP)`.
  Nothing is cut yet, so the top is safe. The program stops at the load stop
  again; the zero is set now, so the operator resumes.
- a later tool:
  `(MSG, IF IT WILL NOT JOG - RESET, POST T<n> AS ITS OWN PROGRAM)`,
  for example with Output on "One file per operation". That
  program begins with its own load stop, and the zero is set before the
  start; at that stop the operator resumes.

*Why not "restart at the tool's first line".* A reset puts the control back
to its default modes. The unit (`G20` / `G21`) stands only at the top of the
program, so an inch program restarted in the middle can run in mm. The work
offset stands before the tool's comment, so a restart there can run in `G54`.

6. *For the maintainers: grblHAL's own manual change.* Not implemented. The
   post could write `T<n> M6` for a hand-loaded tool, so that the control
   waits in its tool-change state, where the wiki's `$341=0` allows a jog.
   It depends on a setting that the post cannot see (`$341=4` ignores `M6`:
   no stop at all), and on a machine with a changer the `M6` goes to the
   changer, which the manual load mark must prevent.

**Cost to change later.** Each point is one condition in one script. No file
format or stream change.
