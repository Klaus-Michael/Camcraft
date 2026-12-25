## #6762 part 1b - Rotary Flow: the tangential lead reaches the user

Part 1a (#6770) put the shared lead in the motion kernel and wired Rotary
Flow's kernel to it, but the operation passed `RotaryLead::None`. Part 2
(#7506) wired Rotary Guided and added the plumbing: the `pass_lead`
param, the file key, the doors, MCP and the Lead in / Lead out tab. This
part gives Rotary Flow the same plumbing. Its leads read the whole tool
through #8018's shared reader (ported 2026-12-22, below).

**What was decided**

1. **The same field, key and tab as Rotary Guided.**
   `OpParams::RotaryFlow::pass_lead` takes `RotaryLead { None, Tangential
   { radius } }`, `None` by default, and the operation hands it to the
   kernel (`RotaryFlowParams::pass_lead`). The project file reuses
   #7506's `RotaryLeadDto`: the key `pass_lead`, `{"tangential":
   {"radius": r}}`, written only when a lead is on (absent = off, no
   version step), so every older project loads and resaves byte for byte.
   The edit stamp adds bytes (`rotary-flow-tangential-lead`, the radius)
   only when a lead is on. The doors are Guided's: `RotaryLead::validate`
   at the kernel, in the sane door and in `stored_refusal` (finite and
   above 0, refused by name: "Rotary Flow: the tangential lead radius
   ..."). MCP `add_operation` / `edit_operation` take the key through the
   generic params patch; `null` turns the lead off. The page reuses
   Guided's `pass_lead_editor` on the Lead in / Lead out tab (armed by its
   checkbox, 2 mm seed).
2. **Rotary Flow reads the real tool's column, through #8018's reader.**
   Before this part, `prove_path` and the lead's own proof read only the
   swept ball, so a face over a lead (a flange, a lug, a plate beyond the
   band's end) could reach the flute, shank or holder unread. The first
   heads of this PR added their own column (`rotary_lead::column` with a
   leaned reach, `to_hop`, and a second `with_column(Body::of(p.tool))`
   in `rotary_flow`). That column read the tool at chord ends only and
   read a wide shank or holder short on a leaned pose (#7985). It was
   replaced by #8018's shared reader (`rotary_lead_column`): see "Port
   onto #8018's reader" below. A refused lead keeps today's plunge or
   lift with a note naming the pass and the part of the tool ("Rotary
   Flow: pass 1 of band 1 keeps its plunge - the tangential lead-in is
   not written: the shank above it comes ... - a face overhangs the
   lead").
3. **Where Flow takes a lead** is unchanged from #6770. A lead is
   written wherever a Lift hop joins a pass: the opening, each Lift link
   in a band, the clearance hop between bands, a Spiral or Spiral-lap
   seam that falls back to the hop, and the exit. A spiral that stays in
   the cut (the full-band spiral, a seam ramp) never calls the driver.
   A full spiral band therefore takes one lead-in and one lead-out.
4. **The rules that came after #6770 hold.** The lead holds the pose the
   emitter states at the join (`cut_pose`): the lead/lag XOR lateral
   shift rule of #7362 decides that pose before the lead sees it, so a
   leaned or shifted pass gets a lead that keeps its lean or shift.
   #7385 (the leaned pose in the air) changes where the emitter aims the
   plunge and the retract's top pose. The driver calls the emitter's own
   `open` / `link` / `retract` / `exit` when a lead is refused, so the
   fallback is whatever those calls write on that branch. The
   closing-edge chains (#7381 / #7397) change the passes, not the joins.
   The lead reads the pass it is given.
5. **Joins with open PRs, for whichever merges second.**
   - #7385 (the leaned pose in the air): #7385 turns the tool to the
     leaned pose by a rapid on the cylinder before the plunge. With a
     lead written, `Leads::link` / `open` call `index` / `open_above`,
     then `emit.lead`. The turn from the air pose to the lead's pose then
     happens inside the lead's plunge, from the cylinder to the top of
     the lead circle. That move is 2 x radius off the skin and is proved
     by `prove` (with its axis drift), so it is safe, but it is not #7385's
     rule. Resolution for the second to merge: post #7385's in-air rapid
     turn to the lead's pose before the lead's plunge, and pin it.
     #7385's unused `aim.first` is harmless (the next open or link
     overwrites it).
   - #7477 / #7510 (stock to leave, the stepdown ladder): the levels plan
     with `grown(p.tool, s)`, which grows the diameter only, so
     `Body::of(grown)` reads the shank and the holder against the bare
     model, not the model plus the stock to leave `s`. Resolution for the
     second to merge: build the column from the real tool and add `s` to
     each band. Each level's leads read the model, not the level floor:
     where a join climbs at an angle beta, a lead dips up to
     `radius x (1 - cos beta)` below the join radius. In a roughing level
     that is a feed move into stock under the floor, not a gouge. Say so
     in #7510's decision file.
     (Superseded: both are on main, and the combination is refused in the
     operation; #8018 grows the column. See the refusal section below.)
6. **Off is bit for bit.** Lead off reaches the kernel as
   `RotaryLead::None`. The driver then makes the same emitter call, with
   no note and no stamp or file bytes. The Rotary Flow goldens, the
   motion `seams` Lift digest and the example catalog do not change.

**Why**

The user asked for the lead to be reachable on Rotary Flow (#6762). The
kernel has carried the lead since #6770. Guided's plumbing is the shape
reviewers have already read, so Flow takes it unchanged. The column
read was proposed for this part in #7506.

**Dropped**

- A Flow-only lead hint text. The editor and its hint are Guided's. The
  hint says "each pass a lift joins", which is true on Flow too.
- A lead on a spiral that stays in the cut. It never lifts, so there is
  no plunge to replace.
- Refusing the program when a lead fails. The issue asks for the
  fallback with a note.

**With a stepdown (#7470) or a stock to leave (#7409): refused by name**

Before the refusal, the merged tree wrote a lead on every stepdown level
and under a stock to leave. On a level, nothing reads a lead against the
stock: the top of the lead circle (2 x radius off the join) can stand
inside the level's own uncut layer, and an arc where the join climbs at
angle b dips up to radius x (1 - cos b) under the level's floor. With a
stock to leave, #8018 now reads the grown tool's whole column (each flat
foot lowered by the leave), but #8018 notes one limit: on a lead move
whose pose turns, the posted tool can stand up to `s (1 - cos(theta/2))`
nearer than the column's model. Neither combination is proved end to end
through the operation, so the Rotary Flow operation refuses a lead with
either, by name ("the tangential lead is not proved on a stepdown level"
/ "... with a stock to leave"); with the lead off both generate as on
main. #7839 proves both and lifts the refusal.

**Where the refusal stands (changed in the port).** Up to head
`6cd65c7103` it stood in the kernel (`rotary_flow_levels_by` and
`rotary_flow_leave`). #8018 then pinned the kernel with a lead, a stock
to leave and a stepdown together
(`rotary_guided::lead_column::a_lead_with_stock_to_leave_reads_the_shank_s_foot_lowered_by_it`
drives `rotary_flow_leave` and `rotary_flow_ladder` with a lead), so a
kernel refusal would break main's pin. The refusal now stands in the
operation, before either kernel is called
(`crates/app/src/operation/generate/flow_lead.rs`), and both kernel
files are main's again. Every user path (the Rotary Flow operation,
whatever its stock read or prior cuts) still meets it; only a direct
kernel caller, which only tests are, does not. The leave refusal's old
reason ("the shank and holder are read against the bare part") is false
since #8018, so its words now name what is still unproved.

**Port onto #8018's reader (2026-12-22).** The PR was held as a draft
from 2026-12-21 (hold comment on the PR): two pins of #8018, the
middle of a chord and a 32 mm holder on a 60 degree lean, were red on
this PR's own column, and this PR would have opened that lead to the
user. #8018 merged on main; main `088270fc13` was merged once, and the
port:

- drops `rotary_lead::column` (in the merge, with the conflict hunk) and
  `to_hop`;
- drops this PR's second `ld.with_column(Body::of(p.tool))` in
  `flow_core`. It ran after main's
  `with_column(Body::of(p.tool).leaving(leave))` and would have replaced
  the leave-aware body with one whose flat feet are not lowered by the
  stock to leave (#8018's M7);
- ports `rotary_lead::tests::the_column_on_a_leaned_pose_reaches_the_hop_cylinder`
  to `Body::read`;
- moves the two refusals to the operation (above).

Before / after for the user: before, a lead on the operation was read
by this PR's column at chord ends, with a reach a wide band could
outrun on a lean; after, it is read by #8018's whole-tool reader along
the plunge, the arc and the air turn. What a user can combine is
unchanged: a lead alone generates, a lead with a stepdown or a stock to
leave is refused by name.

**File version.** The key takes no version step. Main's newest step,
v104 (#7882), is for a 2D Contour's stated tab positions only: a file with
a Rotary Flow lead keeps the version it had.

**Cost of a change later**

Another lead kind is one `RotaryLead` arm and one `RotaryLeadDto` tag,
shared by both kinds. Lifting the stepdown / leave refusal (#7839) is
one call in `generate.rs` and its module.

**Pins**

- `camcraft-motion` `rotary_flow::lead`: a plate over the lead that
  only the tool's column meets (the column refuses, the ball read
  passes, the plunge stays), and a 6 mm shank over the 2 mm ball under
  a plate that the plain ball's lead clears (the shank is refused by
  name). The full
  spiral band takes one lead-in and one lead-out. #6770's five are kept:
  tangency and held pose, the hop fit, the ball gouge, the door, and off
  having no note.
- `rotary_flow::lead_pose` and `operations::rotary_flow_lead::a_leaned_or_shifted_pass_takes_leads_that_keep_the_join_pose`:
  under a 15 degree lean and under a 1 mm shift, every lead is written,
  and each lead-in's chords keep the join's tool axis (the tool turns at
  the join no more than the part turns to the next station).
- `rotary_lead::tests::the_column_on_a_leaned_pose_reaches_the_hop_cylinder`
  (ported onto `Body::read`): a face 5.3 mm up a 60 degree lean, past
  the old radial run but under the hop, is refused; the same face 3 mm
  to the side is clear.
- `operations::rotary_flow_lead::the_lead_never_brings_the_tool_into_the_part_or_a_rapid_into_the_stock`
  (new in the port): radial, leaned 15 degrees and shifted 1 mm, no
  move the lead adds - every move of the lead-on program that the
  lead-off program does not have: plunges, arc chords, lifts, links,
  retracts, air turns and rapids - brings the real BN-0600 (ball,
  flute, shank, holder) into the exact bar (an independent checker on
  the solid of revolution), and no rapid enters the bar stock. The
  passes themselves are main's and are not judged: the checker holds
  each move's end pose, which is exact for a lead chord (one pose) but
  not for a pass move whose pose turns. On the 15 degree lean it reads
  a lead-off pass move 0.065 mm inside the bar; under the post's real
  4-axis motion (A and XYZ linear over each block) the whole program's
  worst clearance is +0.0052 mm, so that reading is the checker's, not
  a gouge.
- `rotary_flow::lead::a_face_over_the_lead_out_that_only_the_tool_column_meets_keeps_the_lift_and_names_the_pass`:
  the lead-out's own column read (a plate past pass 1's end that only
  the tool above the lead-out meets); the lead-in pins above do not
  hold it.
- #8018's pins on main run the Flow kernel this operation calls: the
  middle of a chord (`a_flow_lead_reads_the_tool_column_over_the_middle_of_a_chord`),
  the leave-lowered feet (`..._s_foot_lowered_by_it`, Flow part), the
  necked tool and the stub in a wide holder.
- `operations::rotary_flow_lead`: on the laid bar's neck band, no plunge
  lands on the finished neck and no move leaves it along the radial.
  Every lead is written, verify holds nothing, and the stamp changes
  with the lead and with the radius. The lead-off stamp equals main's,
  as a literal.
- `operations::rotary_flow_lead::the_lead_with_a_stepdown_or_a_stock_to_leave_is_refused_by_name`:
  stepdown alone, stepdown with a stock to leave, and a stock to leave
  alone, each refused by name with the lead on; each generates with the
  lead off.
- `project_roundtrip::rotary_flow_lead`: off writes no key and resaves
  byte for byte. The lead round-trips in Guided's key shape. A 0 radius
  is refused at the loader by name.
- `mcp::rotary_flow_lead`: add with the key, the key survives a later
  edit, a radius of 0 or below is refused by name, and `null` clears it.
- `rotary_flow_lead_page` (ui): the tab shows, the group arms with a 2 mm
  seed, Apply commits one undoable command, and undo turns it off.

Provenance: our own design on the #6770 lead law and the #7506 plumbing;
no vendor material consulted. Clean-Room Protocol.
