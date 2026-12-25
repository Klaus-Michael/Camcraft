## #1973 - Workholding and index-swing checks on an AC table-table trunnion

**What was decided.**

- `verify::Workholding` keeps its one-rotary `axis` and gains `chain:
  Option<&TurningChain>`: the rotaries that turn the work, parent first,
  each as its line in the path frame with every joint at zero, plus a
  track (per path move, the solved stretches: tip and tool axis in the
  path frame, joint angles at each end, joints linear between them). A
  chain of one link and no track reads exactly as `axis`
  (`Workholding::rotary`, pinned by an equality test). Every existing
  caller states `chain: None` and keeps its result.
- Under a stacked chain the fixed boxes are judged in the machine frame
  of the track (`verify::chain_steel`). A table-table machine never
  tilts its spindle, so each stretch is the upright move the machine
  runs (tip placed through the chain at both ends) and is judged by the
  prismatic laws themselves. A stretch whose joints do not stand its
  pose upright, or a move the track does not cover, keeps the path-frame
  verdict. The mesh refinement never acquits fixed steel under a chain.
- `verify::chain_work_hits` poses the turning boxes along the track
  against the fixed boxes (oriented-box separating axes, each stretch
  walked in steps whose growth encloses the swept volume; a stretch that
  cannot be read fails closed).
- The chain comes from the machine file (`camcraft_post::kinematics::
  chain`, re-exported as `app::fixture_chain`): two work-turning rotaries
  where the second states the first as `parent`.
  The lines are placed by the 3+2 post's setup law: the WCS origin on the
  C line at the platter centre with every joint at zero, the A line at
  the WCS origin less C's stated `offset`. The A `pivot` is a
  machine-frame position this frame does not need. The track is the
  post's own solver (#1965), configured from the file's directions,
  travel, zero offsets, rollover and sign convention; an agreement test
  checks the chain against `forward_machine` for both conventions and
  stated zero offsets.
- The track follows how the post runs the section (`Posting`). A
  simultaneous section on a machine whose control states `rtcp: false`,
  posted by a script that declares the pass, is posted by the non-RTCP
  AC trunnion pass (`post::trunnion_ik`; any other script: see Limits): the
  track is built from the pass's moves (one straight move from the pose
  held, a move to the pose held dropped, no safe retract, a move that
  states no tool axis upright), solved with the pass's options
  (`pass_options`: rapids subdivided) from the pass's entry, and keeps C
  as the pass solves it where the pose is on the C line: the pass holds
  C there, or turns it before A tilts. The entry (`chain::Entry`,
  `fixture::chain_posting`) is carried through the program in order as
  the pass carries it: the pose a simultaneous section ended at (the
  solver's seed), or the last tip of a section the pass left alone with
  the tool upright, in world coordinates as the stream states it (no
  seed; the first move runs from that tip). After a section that ends
  tilted the pass refuses the next one. The op's place in program order
  is read by its entity (`fixture::turning_chain_of`,
  `fixture_struck::op_hits_at`); a caller with no entity finds it by
  value and is refused when equal ops make it unknown. Any other section
  (a 3+2 index) is solved fresh, and a pose on the C line reads at C's
  kinematic zero, where the 3+2 post (`mach4.cps`) stands an upright
  section.
- A simultaneous section whose work offset is not at the world origin is
  not judged on the track, by name (`fixture::off_origin`; its fixed
  steel is an unjudged gate problem, never clear). The pass solves the
  record's world X, Y and Z with the part origin at the C centre (plus
  `TrunnionWcsOffset`, which the app writes as zero); the track solves
  the program's. The two agree only at the world origin, and the pass
  itself now refuses such a section by name (#5223).
- A setup's trunnion mount (#5007, `setup_trunnion::effective`) is read
  as the post reads it. Its pivot and work datum move the whole trunnion
  and the posted X, Y and Z, never the work against the A and C lines:
  the solver picks its branch by the angles alone, so the track and the
  lines are unchanged (pinned with a pivot moved in X, Y and Z and the
  datum on the A pivot). The index swing's tool at the safe Z is the
  one reading that moves: the file's `nose_to_axis` is the nose's height
  over the A line at the file's own `A.pivot`, so a setup pivot higher
  by `dz` takes `dz` off it. A lower one never loosens the file's figure
  (#821's rule for a stated figure). Named not judged, never clear: a
  mount that does not resolve (the track and the swing), a setup pivot
  on a file that states no `A.pivot` (the swing: the figure's line is
  unknown), and a part offset from the C centre (the track does not read
  it; the app states it zero until #1970).
- A simultaneous section posted as pattern copies, or one whose entry is
  carried from such a section, is not judged on the track, by name
  (`fixture_turning::chain_posting`). Each copy starts where the copy
  before it left the machine, and the section after the folder where the
  last copy did; the track follows one section from its own entry. The
  pattern clause cannot shift a leaning path at all (`copies` refuses a
  tilted move), so a 5-axis member in a folder is refused by name either
  way. Judging the posted, joined copies on the track is a follow-up.
- Every stretch whose joints move the work off its home at either end is
  judged in the machine frame, an inverted (-Z) tool axis among them. A
  stretch with every joint at home at both ends is left to the
  path-frame laws: there the frames are one.
- The chain code works on machine values only, so it lives in
  `camcraft-post` (the machine file and the solver) and `camcraft-sim`
  (the judgment, `verify::TurningChain` as data). `app` maps the post's
  track into the sim's chain where it reads the document (`fixture_turning.rs`),
  with no new crate edge.
- The index-swing clauses read a chain about the real A line: the work's
  farthest reach through every C turn (exact for square A and C lines:
  `sqrt(|P(c-a)|^2 + 2 rho |P(c-a).e| + rho^2)`; with the lines meeting
  this is the old sphere), its span along the A line, the tip at the
  safe Z by A's `nose_to_axis`, the face by A's `axis_to_table` (judged,
  no longer named not judged), fixed fixtures by their distance from the
  A line. Steel across the A line that a radius cannot read is judged
  along the op's own track: a strike refuses by name, else it stays
  named not judged.
- Unstated numbers are named, never read as zero: no child `offset`, a
  chain of three or more, links with different sign conventions, or a
  root that is not level refuse the index swing by name.
- The first-traverse law (#3084, #3127) reads nested rotaries whose
  child states an `offset` about the point where their real lines meet,
  instead of refusing it; lines that miss each other are refused by name.
  With no offset stated it keeps its own law (#3084's sphere about the
  WCS origin, #3127's refusal of a stated pivot) word for word: that law
  is not this issue's to change.
- `fixture::turning_chain_of` gives the chain for every operation that
  turns the work (`first_traverse_posed`'s list: the multi-axis and
  rotary kinds, a 3+2 `Tilt`, a cross drill) on nested rotaries; the post
  gate's per-op law (`fixture_struck::op_hits`) rides it.

**Why.** The single line could not state where an A cradle puts a C
platter, and the stacked law assumed every line through the WCS origin.
Taking the post's solver for the track and its setup law for the lines
keeps the checker and the post on the same machine positions. The
prismatic laws already judge an upright tool exactly; reusing them in the
machine frame adds no second collision law.

**Considered and dropped.**

- Reading the `.mch` `pivot` as a world position: the world frame has no
  machine datum, and the post uses the pivot (the file's or the
  setup's, #5007) only for the machine X, Y and Z, never for
  part-relative motion.
- Replacing `axis` by the chain everywhere: about forty callers and every
  one-rotary law would change shape for no new reading.
- A sim-side inverse kinematics: a second solver could disagree with the
  post's branch and winding choice; `camcraft-sim` takes the track as
  data instead (no new crate edge).
- One reading for every section. The 3+2 post returns an upright
  section to C's kinematic zero, while the non-RTCP simultaneous pass
  keeps the C it holds; one reading is wrong for one of them.
- Leaving out every move upright at both ends: a pose on the C line at a
  C other than zero, and an inverted pose, are not in the path frame.
- Judging the work's sweep per pose in the posting gate instead of the
  cylinder: a turn between ops at the safe Z is on no op's track, so the
  per-pose reading only adds certain strikes for steel the cylinder
  cannot read.

**Limits and follow-ups.** Generation-time warnings
(`operation/generate.rs`) still use the one-line frame; the post gate
and the struck-fixture view use the chain. Plumbing the chain into the
generator job touches `generate.rs`, which several open PRs edit. A
part offset from the C centre, once a setup can state it (#1970),
moves the lines through `ChainMachine::lines` and the solver's
`wcs_offset`; until then the track refuses one by name. A
simultaneous section on a control with `rtcp: false` is read as the
pass posts it only when the setup's post runs the pass: the post's own
test (`dialect::runs_trunnion_pass`, the `trunnionInverseKinematics`
declaration that `trunnion_ik::apply` reads). With any other script the
section is named not judged, by name, never read as the pass's motion
(review of #5219): such a script writes the section's rotary words
itself. The Haas post declares the pass (`assets/posts/haas.cps`:
`trunnionInverseKinematics` and `trunnionIndexAtSectionStart`); no
other shipped post declares it, and such a script keeps writing the
section's rotary words itself.

**Scope cut recorded after the #7971 audit.** The chain clauses read
the bodies in the setup's frame but the lines of the unturned part
(`ChainMachine::lines`), so a turned setup, or a setup whose stated
zero is not known to be the platter centre, was judged about lines the
work never stands on, and the program posted (audit of head
`4234a614a`, uma-mk). Until the chain can read lines and bodies in one
frame, with the part turn and the stated zero of the setup, each of
those setups is refused by name (not judged) at every reading the
chain clauses make: the index swing clause, the standing-steel clause,
the tool change clause, the first traverse and the track
(`fixture_turning::chain_refusal`, called from `posting_index_swing.rs`,
`posting_swing_standing.rs`, `first_traverse_posed.rs` and
`turning_chain_at`). A stated `wcs_from_pivot` figure is known to be
the platter centre only when it is the opposite of the machine's
nested-rotaries meeting point (`kinematics::turning_chain::meeting_point`).
One pin holds it in two setups, as the audit asked: one block, three
setups - the plain setup sweeps the same pinned number, the turned
setup and the contradicted-zero setup are refused by name
(`the_turned_setup_is_refused_by_name_and_the_known_zero_sweeps_the_same_number`,
`crates/app/tests/machine/ac_trunnion_swing.rs`).

**Cost to change later.** Low: the chain is built in one place
(`camcraft_post::kinematics::turning_chain`), the sim law takes it as data, and
the one-line path is untouched.
