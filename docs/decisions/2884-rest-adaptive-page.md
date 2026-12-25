## #2884 - UI: Rest machining group on the 2D Adaptive page

**What was decided.** The 2D Adaptive page gets a "Rest machining" group on
its `Passes` tab, drawn by a new module `crates/ui/src/egui_app/rest_adaptive_page.rs`
from the `Adaptive2D` arm of `mill2d_pocket_page.rs` after the shared pane
call, gated on the `Passes` tab. The group has the on/off switch (the group
header checkbox), one stock-source line and the "Rest allowance" row; no
"Rest stock from" combo and no previous-tool rows. The switch-on seeds
`RestSource::PreviousOperations` and an allowance of 0 (the seed of
`rest_adaptive_op.rs::from_ops`). The refusals of `operation::rest_op`
show in the group as consequence lines and on Apply, through a new public
`adaptive_rest_refusal_fields` in `rest_op.rs`, which the private
`adaptive_rest_refusal` now delegates to (one reading of the law). The
layout table of `every_field_lives_on_exactly_one_section` lists
"Rest machining" under the 2D Adaptive `Passes` row. The before/after
screenshots ride an ignored evidence renderer
(`crates/ui/src/egui_app/tests/rest_adaptive_shots.rs`,
`CAMCRAFT_2884_SHOTS_OUT`, listed in `GPU_TESTS`) and a shots branch; no
PNG joins the PR's file list.

**Why.**

- The issue names `rest_pocket_page.rs` (#1815) as the pattern: same group
  helper, same seed-on-toggle / commit-out shape, same refusal lines.
- `roughing2d_pane` is shared with 2D Offset and already stands past the
  400-line limit; an Adaptive-only group stays out of it. The arm holds
  every field the group reads (`rest`, `method`, `blend_turns`,
  `corner_relief`, `tilt`), so the group draws from the arm like the
  Pocket arm draws its own.
- The 2D Adaptive reads the previous operations only (#1446): the source
  is fixed, so a source combo and the previous-tool rows have nothing to
  switch, and the seed needs no tool diameter.
- The page draws from destructured draft fields; the refusal law needed a
  field-based entry so the group and the generator path stay one reading.
- The "Apply will be refused" hint (`feedback.rs` via `named_refusal`)
  already fires from the draft; the issue's three texts also get the
  in-group consequence line, as the Pocket page shows both.

**Considered and dropped.**

- A `rest` parameter on `roughing2d_pane`: touches the shared twin pane
  and the Offset arm for an Adaptive-only group, and grows a file past
  the 400-line limit.
- Cloning the draft `OpParams` to call `rest_refusal(&OpParams)`: a
  per-frame allocation against the frame-cost rule; the fields are at
  hand in the arm.
- `hint` for the stock-source line: `hint` attaches to the row drawn last
  in the frame as a tooltip; the line must stand visible on its own.
- `consequence_wide`: for a note under a tab bar; the line sits under the
  group header, so `consequence` (the row-indented caption) fits.
- Committing the screenshot PNGs to the repo or the PR: the committed
  `crates/ui/tests/snapshots/` PNGs are release-lane goldens a PR must
  not touch; the evidence renderers write outside the repo, and #2093
  (the PR that closed #1815) carried its images from a branch.

**Open.** The Generate-time refusal of previous-operations rest mode
(`previous_ops_refusal`: an earlier operation with no current toolpath) is
unchanged - it fires at Generate, not at the edit. The group's line states
the precondition ("generate those programs first").

**Cost to change later.** Small: one module and one arm call. Removing the
group reverts the arm to `rest: _` and drops the module, the test files and
the `GPU_TESTS` entry.