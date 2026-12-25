## #7479 (slice A) - Rotary Parallel and Rotary Contour: a tangential lead-in and lead-out

Slice A of #7479 covers Rotary Parallel and Rotary Contour. Slice B, the
Rotary Offset ramp and helix level entry, is a separate writer and a
separate PR.

**What was decided**

- **One option, named like the 2D lead kinds.** Both kinds take
  `pass_lead: RotaryLead`, the enum of the shared lead module
  (`rotary_lead`, #6770): `None` (the default) or `Tangential { radius }`.
  The page shows it on a new **Lead in / Lead out** tab as `Lead in/out`
  = None or Tangential, with a `Lead arc radius` row. These are the 2D
  Contour's own kind name and radius row. The other 2D kinds (Linear,
  Arc, Perpendicular) are not offered. A straight lead on a turned bar
  would leave the arc's plane, and the issue asks for Tangential only.
- **The lead law is #6770's.** It is a half circle of `radius`, tangent
  to the pass at the join, in the plane of the pass tangent and the
  station radial (`rotary_lead::half_circle`). The tool stands
  `2 * radius` off the pass where the lead begins. The lead-out mirrors
  the lead-in at the pass end.
  - The pose is held through the lead: the first cut move's pose on a
    lead-in, the last cut move's pose on a lead-out. So the rotary axis
    does not turn during a lead.
- **Where a lead applies.** A lead-in replaces a radial plunge onto a
  pass start, at the opening and at every index-and-plunge. A lead-out
  goes in front of a radial retract or a radial exit off a pass end. A
  ramped infeed (#15) is not a plunge, so it takes no lead.
  - A plunge or a lift that does not run along the station radial takes
    no lead: the axial links of a standing bar without radial heights.
    The summary note counts what was written.
- **The proof.**
  - Every lead is read by the swept-ball law of `prove_path`
    (`rotary_lead::prove`): the ball radius less the oracle's float
    allowance, plus the drift of the pose between the two ends of each
    chord. The chain it reads is the exact one that is posted: the
    cylinder point the tool came from and the lead, or the lead and the
    retract or exit point it rises to.
  - The pass's own chords are not part of the lead's proof: the ladder
    owns them, within its tolerance. The one lead chord that ends on the
    pass may come as near the part as the pass station itself stands
    (read by the same clearance oracle), and never nearer. Every other
    lead chord keeps the full law.
  - The lead is tangent to the pass's slope at the join, read through
    three stations by chord length (the slope of the quadratic through
    them). On a straight pass that is the chord. On a ring it is the
    circle's tangent. A first try read the pass's first chord in the
    proof and was tangent to the ring's secant, which runs backwards
    inside the ring: every lead-in on a laid bar's rings was refused at
    0.998 mm against a 1 mm ball. With the proof reading the lead only,
    those leads are proven either way; the slope through three stations
    keeps the circle off the ring's inside rather than leaning on the
    join's allowance. A slope more than 45 degrees off the chord does not
    read as the pass's own, and the chord stands in for it. Pinned by
    `the_slope_of_a_ring_is_its_tangent_and_of_a_line_its_chord`.
  - **The tool column, read with the real tool.** At each lead point,
    under the held pose:
    - the ball radius holds from the centre out to the cylinder the tool
      links on;
    - each shank band holds its own radius over its own span above the
      tip, read from the job's own stack-law cutter (`Cutter::shank_bands`:
      the stated shank from `flute_len` up, or a necked tool's drawn
      bands);
    - each holder band holds its own radius (`Cutter::holder_bands`: the
      holder cylinder where it reaches, or a modelled body's bands).

    This is the column law of the Rotary Guided leads (#7506,
    `rotary_lead::column`). The #7506 pre-review found that the column
    read at the ball radius is too small: the catalog's BN-0300 is a
    3 mm ball on a 4 mm shank. So this hook reads the real tool, the same
    cutter that the radial field law (`rotary_into`) judges the final
    path with. A radial plunge rides its own column, which the swept ball
    reads. A lead stands beside it, where a face that overhangs the lead
    meets the shank or the holder, not the ball.
    - Without the column, the pre-review's roof fixture wrote a lead
      that the radial field law later convicted (`ShankHit`, which holds
      the post). The op was clean with plunges and became unpostable
      with leads on.
    - At the join, a face may come as near to the column as it stands
      to the join itself, never nearer. The exception is each face's
      own: on the last lead-in chord and the first lead-out chord, a
      face the join stands clear of is read at the full grown radius,
      so a pass that keeps less than `s` from one shoulder does not let
      the lead eat the stock to leave on another face (pre-review of
      988ec726ea; pinned by
      `the_join_exception_is_each_facets_own_not_the_steps`).
    - The law sits in this hook's own file, because #7506 adds
      `rotary_lead::column` and is not on `main` yet. Its signature takes
      a `Basis` that this hook does not have, so the name is kept
      (`column`, a `Plan` method here) and the signature is not. Once
      both merge, the two can share one function that reads the cutter
      (named follow-up).
    - Pinned by:
      - `a_lead_under_an_overhang_keeps_its_plunge_with_a_note`: the
        roof edge is 1.2 mm off the column, between the 1 mm ball and the
        1.5 mm shank;
      - `the_overhang_is_read_with_the_shank_radius_not_the_ball`: the
        same roof with a ball-wide shank writes the lead;
      - `a_holder_under_an_overhang_keeps_its_plunge_with_a_note`.
  - **The non-centre-cutting tool.** The hook runs after the
    centre-cutting guard (`plunge_solid::guard_posed`), so the guard does
    not read the descending half of the lead-in arc. A lead-in descends
    at most as steeply as the radial plunge it replaces, and over a
    shorter depth, so it asks no more of the tool's centre than the
    plunge did. The rotary twins cut with a ball nose, which cuts at the
    centre.
  - The model is the operation's part.
  - Every lead point must stand at or under the cylinder that the tool
    came from, or rises to (the retract cylinder, or the clearance one at
    the opening and the exit). That keeps the lead inside the clearance
    radius.
- **Not proven, not written.** A lead that is not proven is not written:
  the pass keeps its plunge or its lift, and a note names the kind, the
  pass and the reason, in the form of the Flow driver's notes. One
  summary note gives the radius and the count of lead-ins and lead-outs
  written. With the lead off there are no notes.
- **One hook on the posed world path** (`rotary_lead_posed`). It is
  applied in the rotary twins' arm of `generate.rs`, after the
  centre-cutting guard and before the spindle-C stamp. It reads each
  move's stored pose and recovers the ball centres by the pivot law
  (`centre = tip + r * pose`). It touches no pass planner: `rotary.rs`,
  `rotary_links.rs`, `radial.rs` and `rotary/flat.rs` are unchanged.
  The same hook serves the laid Parallel raster, the laid Contour rings
  and the standing Contour with radial heights.
- **Off is the program bit for bit.** With `RotaryLead::None` the hook
  returns the path it was given, untouched. The project key is written
  only when the lead is set: an absent key is off, and an old file
  resaves byte-identical. There is no version step (the serde-default
  law). The operation stamp adds bytes only when the lead is on, so
  every existing op keeps its hash. The goldens and
  `examples/catalog/multiaxis/wrapped` do not change.
- **One shape with Rotary Flow (#7538).** Rotary Flow's lead (#6762
  part 1b) landed on `main` with the same field name, `pass_lead`, the
  same in-memory `RotaryLead` and the same `RotaryLeadDto` key, also
  without a version step. This PR keeps that one shape for all four
  kinds: `RotaryLeadDto` lives in `project/rotary_lead_dto.rs`, and the
  stamp writes the lead through the same `digest::w_tagged` helper
  (Parallel and Contour keep their own tag). Flow keeps its own
  generator path and its refusals with a stepdown or a stock to leave.
- **The door.** A radius that is not finite or not above 0 is refused by
  name (`RotaryLead::validate`).
- **MCP.** `add_operation` and `edit_operation` read `ParamsDto`, so the
  key `pass_lead` (`{"tangential": {"radius": 2.0}}`) rides both with
  no MCP-specific code. Off has no spelling of its own: it is the absent
  key, and a patch clears it with `null`, the patch door's own way to
  remove a key. A `"none"` value was tried and dropped: the patch door
  refuses a key that does not come back on save, and off is never
  written. `list_operation_types` traces it from
  serde.

**Why**

- A hook on the posed path keeps this diff away from the pass planners.
  #7328 (the `rotary_parallel_wrap` kernel), the Contour non-round work
  stacked on it, and #7477 (stock to leave) all change those planners or
  their call lines. The world path also carries the exact pose of every
  move, so the held pose and the proof read what the post will write.
  Relink-level planning would have to compute the pose in the laid frame
  and carry it through `posed`.
- The posed path's links are radial by construction (M13.8,
  `rotary_links`, `radial_relink_z`). So "a plunge along the station
  radial" and "a feed retract along it, then a rapid" identify the
  link moves without a flag from the planner.

**The lead and the stock to leave (added at the merge of #7477)**

- **A lead keeps the stock to leave.** #7477 gave Rotary Parallel a
  radial stock to leave `s`: the pass is planned and guarded with the
  ball grown to `r + s`, and its note says that the guards prove each
  move against the part grown by `s`. The hook runs after that, so it
  takes `s` and reads the ball of each lead grown the same way: the
  swept-ball proof and the ball's part of the column read `r + s`. The
  rule at the join is unchanged. A lead that would pass inside the
  allowance is not written; the pass keeps its plunge or lift, and the
  note names the allowance. Only a refusal that a grown read made
  names it: a lead that does not fit, or is not radial, is refused as
  at `s = 0`. Without this, a lead of a radius up to `s`
  beside a shoulder was written with its ball up to `s` inside the
  allowance (measured on a stepped shaft: 1.5 mm off the part where
  the pass stands 2 mm off it).
- **The shank and the holder are grown too (changed at the merge of
  main `1a9c3e3697`).** The first merge kept them at their real radii,
  as #7477 does for the pass. Our sibling #7538 found that this lets a
  shank under an overhang enter the layer the allowance leaves, beside a
  lead the pass itself never stands at. So each shank and holder band of
  the lead's column now reads its radius plus `s`, as the "Do not touch"
  keep-out of `rotary_leave` (`grown_keepout`) grows the shank. This can
  only refuse more leads. A refusal of a band read grown names the
  allowance ("the shank read grown by ..."). Dropped: refusing every lead
  when `s > 0` (as #7538 did for Rotary Flow): Flow's levels also leave
  the lead unread against the stock above a level; Rotary Parallel has a
  stepdown too (#7470/#7471), and `rotary_pass_lead::led` refuses the pair
  by name, so that gap does not arise.
- **The moves do not change.** The lead's centres are the real ball's
  (the stream already states the real tip), so `s` changes only which
  leads are written. With `s = 0` the hook reads as before, bit for bit.
- **Rotary Contour has no stock to leave**, so it passes 0.
- Dropped: refusing every lead when `s > 0`. It is simpler, but it takes
  the lead away exactly on semi-finishing passes, where most leads are
  clear of the allowance.

**The lead and "Do not touch" (added at the merge of main `1a9c3e3697`)**

- #7493 lets Rotary Parallel keep clear of "Do not touch" items: the
  kernel trims the passes, and the generation proves the whole program
  against the items with the full-tool swept check (`protect_path`)
  after the hook. On the merged tree before this change, a lead that
  swung into the clearance by a protected shoulder made that final proof
  refuse the WHOLE operation, by the item's name but not the lead's
  (probed: a 2 mm lead by the laid bar's shoulder at 0.5 mm clearance).
  Safe, but the lead was the cause and nothing said so.
- **Each lead is now read against the items in the hook**
  (`rotary_lead_posed_items::clear`), with the same check
  (`AvoidSpec::hits_named`, holder included, at the spec's clearance,
  which already carries the stock to leave), on the lead's own moves,
  the move before it and, on a lead-out, the lift after it. A lead that
  comes within the clearance is not written; its pass keeps its plunge
  or lift, and the note names the item. The final proof still runs on
  the whole program, so nothing is loosened.
- Rotary Contour does not take "Do not touch" (main refuses it by name).

**The lead and a tool that is not centre-cutting**

- The centre-cutting guard (`plunge_solid::guard_posed`) judges the
  kernel path before the hook writes the leads. On the rotary suite's
  bar a non-centre-cutting ball is refused by the guard with the lead on
  exactly as with it off (pinned), so no led path reaches the post
  there. To keep that true where the guard does pass a path, the led
  path is judged again by the guard's own law
  (`first_solid_plunge_as`, the ball's re-entry read); where a lead would
  plunge into what the law reads as solid, the guarded path is kept
  without leads and a note says why (`operation/rotary_pass_lead.rs`).
- Dropped: refusing the lead for every non-centre-cutting tool. It is
  simpler, but a lead-out only climbs, and a lead-in over air is no
  plunge.

**The lead on the wrap passes (added at the merge of main `1a9c3e3697`)**

- #7175/#7328 send Rotary Parallel on a part that is not a shape of
  revolution through the wrap passes, in the same arm, under the same
  `guard_posed`, and then through the same hook. Their links are radial
  ball drops, so the hook reads them as it reads the laid raster's. Each
  lead is proven against the part's own facets (the swept-ball read and
  the tool column), never against a cylinder of revolution, so the proof
  does not assume a round part; `fits` only bounds the circle under the
  link cylinder the tool already travels on.
- Pinned on main's own non-round fixtures
  (`operations/rotary_parallel_non_round_lead.rs`): on the elliptical bar
  and the two-lobe cam a 2 mm lead is written, and every feed and plunge
  ball centre stands at least `R + s` off the part by the independent
  closest point, with `s = 0` and `s = 0.3`; with the end cap protected
  the led program generates and the verify blocks nothing.

**The non-centre-cutting ball, in one line**

- A ball that is not centre-cutting gets no lead that plunges: the guard
  refuses the bare path as before (lead on or off gives the same refusal,
  pinned), and where the guard passes a path, the led path is judged
  again by the same law; a lead that would descend into solid drops every
  lead of the operation and keeps the guarded path, with a note. When no
  lead descends into solid (a lead-out only climbs; a lead-in may run
  over air), the led path is kept whole.

**The lead's tool column, gap-free (counted review of `015c1c653b`)**

- The column read the ball from the centre up to the link cylinder
  (`hop - rho`) and the shank from `flute_len - r`; between the two the
  upper flute was unread. Under a tilted pose the tool axis stays inside
  the link cylinder far past `hop - rho` along the pose, so a feature
  below the cylinder could meet the flute there (the review's probe: a
  60 degree pose, a 15 mm flute, a plate at z 6.8 under a radius-7
  cylinder, a 1 mm flute collision, lead written).
- The column (`rotary_lead_posed_column.rs`) is now a list of spans
  along the pose from the ball centre: the ball to the link cylinder,
  the whole flute (`0 .. flute_len - r`) at the tool's radius, each shank
  and holder band at its own radius, every radius grown by the stock to
  leave. Any stretch from 0 to the top of the highest span that no span
  covers (a band that does not read, or bands that do not meet) is read
  at the wider radius of the spans that meet it. `uncovered` is the gap
  law; a pin sweeps tool radius, flute length, stock to leave and link
  height and asserts it is empty, and two pins carry the review's probe
  (bare, and with the upper flute inside the allowance).
- **Read along each chord, through a pose blend.** Our own pre-review
  of that fix found the spans read only at the lead's points, while the
  tool runs straight chords between them: a chord wider than the tool
  passed a feature on the flute it sweeps. Each step of the lead (with
  the plunge or lift beside it) is now read as the parallelogram each
  span's axis stretch sweeps under the held pose (the exact distance of
  two convex flat pieces, by their edges). Where the two ends of a step
  hold different poses (the rapid above a station, then the lead's held
  pose), the step is cut into pieces under the controller's blend
  (`pose_at`), each read under its start pose and charged how far the
  span moves as the pose blends to the piece's end; the pieces are as
  many as keep that charge within the chord tolerance.
- Dropped: stopping each span at a bound taken from the link height.
  The link height bounds the radial distance of the tool axis, not its
  length along a tilted pose.

**The lead on Rotary Contour's rings (#7508, merged to main beside this PR)**

- On a part that is not a shape of revolution, Rotary Contour now runs
  rings linked by radial ball drops. The lead hook runs after them as
  after the wrap passes and proves each lead against the part itself;
  pinned on the elliptical bar and the two-lobe cam
  (`rotary_contour_non_round::lead::the_ring_leads_keep_the_ball_off_the_part`:
  leads written, no blocking warning, every swept ball centre at least
  the ball radius off the part).

**The lead and a Rotary Parallel stepdown (#7470/#7471, on main)**

- The Rotary Parallel stepdown landed (#7470/#7471) before this PR, so the
  pair exists on this kind. `rotary_pass_lead::led` refuses it by name, as
  Rotary Guided does (#7953): a lead's arc is proven against the part, not
  against the stock the levels above left, so on a lower level a lead could
  swing into uncut stock. The message says to turn the tangential lead off
  or leave the stepdown empty.
- On main `2bf821d091` Rotary Guided has both options (#7953) and its
  kernel refuses the pair by name. Rotary Flow has the stepdown (#7470,
  its air read by station since #7955) and no lead field in the
  operation. Rotary Offset has the stepdown and no pass lead: slice B
  (#7499) gave it a level-end arc under its own key,
  `links.approach.level_exit_arc`, proved by its own ladder and refused
  by name on every other kind. Rotary Parallel has both options and
  refuses the pair in `led`; Rotary Contour has the lead and no stepdown.
  `a_lead_and_a_stepdown_in_the_file_are_never_both_cut` reads both keys
  from the project file on all five kinds: a kind that keeps both must
  refuse, and Rotary Parallel does.

**Considered and dropped**

- **A `RotaryLead` argument through the relinks (`radial_relink`,
  `radial_relink_z`, `flat::plan`) and a held-pose range through
  `posed`.** Dropped: it changes the kernels the three in-flight PRs
  change. `rotary.rs` is already over 400 lines. And the laid Contour
  would need its lay/unlay frame threaded through the pose law.
- **The 2D `Lead` enum and `LeadDto` as the stored type.** Dropped: it
  would accept Linear, Arc and Perpendicular, which the rotary law does
  not plan. A dedicated `RotaryLeadDto` refuses them at parse, by serde's
  "unknown variant" error.
- **A lead on the axial links of a standing bar without radial
  heights.** Dropped: those links are not radial. The issue asks for a
  lead in the plane of the pass tangent and the station radial, joining
  a radial plunge or lift.

**Follow-ups (named)**

- **Rotary Contour on non-round parts (#7175 slice 2).** The same reading
  applies, and it needs the same pin when that work lands.
- **Slice B (Rotary Offset ramp or helix entry).** Separate writer.
- **One column law.** Once #7506 is on `main`, the hook's `Plan::column`
  and `rotary_lead::column` can be one function that reads the real
  cutter's shank and holder bands.

**Cost to change later**

- The hook is one function and one call. Moving the lead into the
  relinks later would replace that call, and keep the file key, the
  stamp, the page and the notes.
