## #6888 - The Auto seed is one app law, and it moves no seed

**Decided.** Every "Auto" row's seed now comes from
`operation::auto_seed(kind, field, inputs)` (`crates/app/src/operation/auto_seed.rs`),
which answers an opaque `Seed`: a number, or a typed `AutoSeedError` that
names why the field has none. `layout::auto_opt` takes that `Seed` and draws
the toggle; on a refusal a row on Auto keeps its toggle disabled and says
why, so a page can no longer pass a number of its own. A refusal stops only
the step from Auto to a stated value: a stated row can always go back to
Auto, because writing `None` needs no seed. `list_operation_types`
publishes the same figure in an `"auto"` key on each off-till-stated field
of a kind, and a null `"auto"` with `"auto_note"` where the seed needs a
datum the operation does not state.

- The law is per field and per kind: a field a kind does not carry answers
  `NotAField`, and a law whose input the operation does not state answers
  `NoInput`; a value that cannot author a seed (zero, negative, not finite)
  answers `Unusable`. No field falls back to a stand-in number. A lead
  length is the one input where 0 is legal (`nneg` on the three sheet
  kinds, an override length of zero or more in `sheet/lead_plan.rs`), so
  the lead override seeds 0 from an operation lead of 0.
- The scallop families keep today's figure: the reference R3 ball, through
  the motion crate's own `scallop_stepover` / `scallop_stepdown`, and a
  chord fit at a quarter of the cusp height.
- **The three kerf seeds keep main's numbers**: 1.5 mm (plasma), 0.2 mm
  (laser), 0.8 mm (waterjet), as named app constants. #6888 moves seeds and
  asks for no change, and a changed kerf seed changes a part dimension. No
  tool input reaches the kerf law, so a missing or wrong head cannot refuse
  the toggle. The Auto (`None`) kerf still resolves to the head's diameter
  in `plasma_op`, `laser_op` and `waterjet_op`, untouched.
- The remaining families keep their numbers exactly, now as named app
  constants: the plasma table's 2500 mm/min, 3.8 mm pierce, 1.5 mm cut,
  0.5 s delay; the 2540 mm/min lift feed; the sinker's 1.0 mm layer, 0.05 mm
  wear lost over 5 mm; the 2.0 mm loop band; the 0.5 mm stated stepdown;
  the 24 mm Pencil reference ball; the 5 mm opening fill;
  `drilling::THROUGH_CLEAR`; and the derived laws (return feed = the cutting
  feed, slot loop width = half the slot; lead lengths = the operation's own).

**Why.** The field a seed lands in is a cut. Two homes for one figure let
the page and the app disagree. One typed law means the page cannot invent a number, an agent
reading `list_operation_types` sees the figure the GUI would state, and a
family with no law is refused visibly instead of seeded.

**Dropped.**
- The kerf seed as the mounted head's diameter (the first head of this PR).
  Auto cuts with that diameter, so a seed of the same figure is arguable,
  but it changes the number a user starts from and disables the toggle with
  no tool; a reviewer asked for a maintainer's word. Kept main's numbers;
  aligning the stated kerf with the head is a follow-up for the maintainer.
- A refusal that also locks a stated row (the first head of this PR). A
  saved project with a stated kerf or lead, or a head dismounted, could not
  go back to Auto. The way back writes `None` and needs no seed.
- Refusing an operation lead of 0 for the lead overrides (the first head of
  this PR, via the same `positive` check as the cusp height). 0 is a legal
  lead, and the override rows went dead on such an operation.
- Reading the op's own ball radius in the stepover seed. It would change
  every 3D and 5-axis spacing figure, and a flat end mill would then have
  no authorable stepover at all (the scallop law needs a ball), which is a
  capability loss. Whether a stated stepover should follow the mounted ball
  is a product decision for the maintainer; this PR keeps the R3 reference.
- The same for the plasma pierce and cut heights and the pierce delay: the
  controller's material table authors Auto's figure, the app computes none,
  so the seed stays a stated constant.
- Publishing the nested seeds in the MCP catalog (`links.approach.retract_feed`
  and `leads.contours[].lead_in`).
  Those rows are not top-level keys of the params object, so the catalog
  does not carry them. Recorded on #6888 as still owing.
- `auto_value`'s literals (the 300 mm/min ramp feed and the 150 mm/min
  plunging entry feed). They are `auto_value`, not `auto_opt`, and the issue
  is scoped to `auto_opt`. Recorded on #6888 as still owing.

**Cost to change later.** Small: one match arm in `auto_seed::law` per
family, and one test beside it. Moving a seed value moves the pinned tests
and the catalog row with it, in one place.

**Review rework (takeover).** `Contour5D` joined the Chord tolerance kinds
and `SeedInputs::of_params`: its page draws the row, and the law had left
it out. A ui walk over every kind and tab (`tests/auto_row_wiring.rs`)
records each Auto row with the kind and field its seed was asked for, and
fails on a locked toggle or a row that asks for another field. The
catalog note says that `auto` holds for the kind's default parameters:
the seeds that derive from `tolerance`, the slot `width` or `lead_in`
follow the operation's own value on the page.

**Semantic conflict with #5591 (this head's own repair).** #5591 added the 3D
Finish boundary pass and drew a "Boundary feed" row with `auto_opt`'s old
shape, passing the operation's feed as a bare `f64`. This PR had already made
`auto_opt` take a `Seed`, so once the two met on current main the ui crate did
not compile: `E0308: expected Seed, found f64` at
`egui_app/finish3d_boundary_row.rs:56`. The reviewer's recommended shape was
the right one, and the code confirms it:

- **`AutoField::BoundaryFeed`**, a new field of the one law, whose kinds are
  `[Finish3D]` and whose `row()` is `boundary_feed`. Its seed is the
  operation's own feed — `positive(field, "cutting feed", inputs.feed)`, the
  same expression `ReturnFeed` uses for the Adaptive2D return feed, because
  it is the same quantity: `finish3d_boundary.rs` already cuts the boundary
  pass at `boundary_feed.unwrap_or(*feed)`. Refused for a missing, zero,
  negative or non-finite feed, and `NotAField` by name for a kind whose page
  draws no such row.
- The page asks the law instead of passing a number: `feeds_tab` now takes
  the `kind` its caller already had (`params.kind()`), so the walk pin can
  check that the row asks for its own kind, and `rows` builds
  `auto_seed(kind, AutoField::BoundaryFeed, SeedInputs::new().feed(feed))`.
- **`SeedInputs::of_params` now states the feed for `Finish3D`.** Without it
  the MCP catalog would publish a null `auto` for `boundary_feed` with the
  note "this operation states none", which is false: the kind states a feed.
  This is the one place the repair reaches past the compile error, and it
  touches only `Finish3D`; the other kinds' `of_params` arms are unchanged.

The `#5591` page test already pinned the user-visible half of this
(`Auto off states the operation's feed`), and it passes unchanged — the row
means what it always meant. The law side is pinned by
`the_boundary_feed_seeds_the_operations_own_feed` (own feed, the input-named
refusal, `NotAField` for `Adaptive2D` with both names in the message) and by
`the_boundary_feed_publishes_the_operations_own_feed` on the catalog view.
`AutoField::BoundaryFeed` also joins the two walk pins: the law's
`every_auto_field_reaches_a_number_on_every_kind_that_draws_it`, and the ui's
`field_of_label` table. Note the ui walk cannot *draw* this row — the kind's
default draft has `boundary_pass: false`, and the row shows only with the
pass on — so the label entry is there to keep a mislabelled row from passing
silently, not to claim coverage.

**Dropped in this repair.** Nothing that was asked for. Considered and not
taken: seeding the boundary feed from a stated constant instead of the
operation's feed (it would disagree with what the generator cuts, which is
the operation's feed), and reusing `AutoField::ReturnFeed` for the boundary
row (wrong `kinds`, wrong `row()`, so the catalog would file the seed under
`return_feed`).

**Semantic conflict with #7470 (found when merging `origin/main` under this
branch).** #7470 added Rotary Flow's radial stepdown row as
`auto_opt(ui, "Stepdown (radial)", "One pass", stepdown, "full depth", 1.0,
...)` in `rotary_page.rs`, written against `auto_opt`'s old `f64` seed
parameter, while this branch had already made that parameter a `Seed`
(#6888's whole point). The two merge cleanly as text and cannot compile
together: the field a page hands the law is no longer a number a page may
hold. Neither side is wrong; the branch's signature met a call site written
after it.

**Decided.** The law gains `AutoField::RotaryRadialStepdown`, seeded from
`ROTARY_RADIAL_STEPDOWN_MM = 1.0` - exactly the number #7470's row drew -
with `kinds()` `[RotaryFlow]` and `row()` `"stepdown"`. `rotary_page::
stepdown_rows` takes the kind and seeds the row through `auto_seed`, so the
row keeps drawing where #7470 put it and the law stays its only source. The
new field's provenance is "main #7470's row value, kept unchanged": it is a
seed to *preserve*, not a figure re-derived from a ball or a tolerance.

**Why.** Two reasons, and the second is the one that decides it. First, this
PR's rule is that no page holds a number of its own; leaving #7470's `1.0` in
the page would keep exactly the defect #6888 exists to remove, on a row added
days before. Second, a seed is a cut: #6888's contract is that it moves the
seed's house and changes no seed's value, so the binding constraint is
1.0 mm in, 1.0 mm out. A shared `AutoField::Stepdown` would have quietly
written 0.5 mm into Rotary Flow's radial stepdown inside a refactor - the one
outcome this PR must never produce.

**Dropped.** Changing the row's seed to 0.5 by reusing `AutoField::Stepdown`
(that arm is the 3D Finish *waterline* drop, a different level drop on a
different kind, and it would have moved a production number); and leaving the
row outside the law (the branch would not compile, and the row would stay a
literal in a page). Also dropped: guessing a derivation for 1.0 from the
mounted ball or the tolerance. #7470 chose the number for its own reasons and
this PR has no standing to re-derive it.

**Proof the number did not move.** `the_rotary_radial_stepdown_keeps_the_row_value_main_held`
pins `auto_seed(RotaryFlow, RotaryRadialStepdown, ..)` to `Some(1.0)` and pins
that the same field refuses `Finish3D` by name (so the two stepdowns stay
apart); `every_auto_field_reaches_a_number_on_every_kind_that_draws_it` covers
the new field's completeness, and the ui walk's `field_of_label` table maps
"Stepdown (radial)" to the new field, so the row cannot silently ask the law
for the wrong one.

**Cost to change later.** Small, but it is a cutting decision, not a
refactor: one arm in `auto_seed::law` plus that pin. If the maintainer wants
the radial stepdown to follow a law of its own (a share of the ball, a share
of the stock), that is the place to say so - and the pin makes the change
visible in the diff.

**Semantic conflicts of the merge of 2026-12-24.** `main` gained two rows
with a bare number for `auto_opt`. Each number moves onto the law unchanged,
as #7470's did:

- #4095's "Pre-positioning feed" (Drill, the deep-hole group) becomes
  `AutoField::PrepositionFeed`, 200 mm/min. The catalog does not carry it
  because it is a nested field.
- #7472's radial stepdown on Rotary Parallel uses the shared
  `stepdown_rows`, so `RotaryParallel` joins the kinds of
  `AutoField::RotaryRadialStepdown`, 1.0 mm.

`rotary_flow_lean.rs` stays deleted: #8249 replaced its rows with one choice
(`off_tip`), and the branch changed only a comment in it. Dropped: leaving
the two numbers in the pages (the crate does not compile, and a page would
hold a seed of its own again).
