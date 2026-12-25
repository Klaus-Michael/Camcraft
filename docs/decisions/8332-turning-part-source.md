## #8332 - A new turning operation takes the one part as its source

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn it.

**What was decided.** When the creator of a new operation names no source
(the ribbon's quick-add, MCP `add_operation` without `source`), the source
comes from one door, `operation::seed_source` (`operation/seed_source.rs`):

1. A kind of the Turning section (Facing, Profile Rough and Finish, Groove
   Rough and Finish, Parting, Threading, Chamfering, Taper Turning,
   Multi-Pass Turning, Form Turning, Boring) takes the one part of the
   document: the one model that is not workholding, not the raw-stock-only
   source of the stock (`stock_source::judged`, decision 1094) and has a
   body.
2. With no such part, or with two or more, the source stays the stock. No
   rule guesses which of several parts is meant.
3. Every other kind keeps the stock, also on a lathe: the lathe Drill and
   the Probe are not in the Turning section.
4. A source the creator names (MCP `source`, the operation page) is kept.

**Why.** A lathe operation on the stock is judged against the raw bar. The
last pass of a seeded Facing stands on the part's face, and the finish
envelope law read it as a gouge of one nose radius (0.8 mm with
`TN-1600-0R8`), so the post was held although the path was right. Profile
Rough and Finish on the stock ride along the raw bar and do not cut the
shoulders of the part. The catalog's turning examples all name the part as
the source. #6882 asks the ribbon and MCP to give the same operation for the
same request, so both doors read the same rule.

**Dropped.** Taking the part for every kind on a lathe: a lathe Drill and a
Probe are judged differently, and the issue names only turning operations.
Taking the first of several parts: the pick would be a guess (decision 1094).

**Not changed.** Operations that already exist and project files keep their
source. Stock-sourced turning operations still generate and are judged as
before.

**Out of scope: applying a cut recipe.** MCP `apply_cut_recipe` without
`source` and the Apply Cut Recipe window's "Apply to Stock" still give the
stock, also for a turning recipe in a one-part lathe document. Both doors
agree with each other (#6882), and both state the stock to the user: the
button is labelled "Apply to Stock" and the MCP schema says `"stock"
(default)`. Routing them through `seed_source` would change what an
explicitly labelled choice does, so it needs its own decision (relabel the
button, or add an "Apply to Part" choice) and is left to a follow-up issue.
"Apply to Current Pick" already applies a recipe to the part.

**Cost to change later.** Small: one function decides, and its tests are
`turning_new_op_source` (`crates/app/tests/turning/new_op_source.rs`) and
`a_ribbon_facing_on_a_lathe_takes_the_one_part_and_generates_clean`
(`crates/ui/src/egui_app/tests/operation_seed_parity.rs`).
