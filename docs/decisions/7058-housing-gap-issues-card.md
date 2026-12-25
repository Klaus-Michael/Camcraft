## #7058 - the Issues card names the spindle housing that was not checked

**Decided.**
- The Checks tab of the Issues card reads the not-judged housing line of
  the app (`fixture_struck::housing_not_judged`, built from
  `housing_gaps` of #7025). That is the same line that the post gate and
  `verification_report` print. The UI has no copy of the text.
- When the line exists, the Collision row and the Fixture row show it. A
  row that would pass reads "did not run", and the cause starts with the
  line (so a truncated row still shows it). A failed row stays failed and
  a row that did not run keeps its cause; both get the line as a note.
- One wording for every surface. The new module `crates/app/src/housing_gap.rs`
  holds the reason (`reason`: the machine and the size that it leaves out)
  and the line (`line`). `housing_gaps`, the post, verification,
  `get_fixture_findings` and the NC simulation all read it. The NC
  simulation keeps its own workholding list (`opts.fixtures`, else
  `fixture::boxes_for`, which is the same steel as
  `fixture::workholding_for`, the table included) and its own machine
  (`opts.machine`, else the setup's machine). It names a given machine
  without a model as `'(given)'`.
- A spindle body size that is zero, negative or not finite is no size
  (`housing_gap::usable`, read by `fixture_struck::housing_of`). The line
  then says "states no positive spindle body <size>". The machine file
  parser already drops such a size; this also covers a machine that is
  built in code (MCP, tests).
- The branch is stacked on #7034 (Fixes #7025), which adds
  `housing_gaps`. #7034 comes from a fork, so it cannot be the base of
  this PR. Its head `b638068fe` is merged into this branch, and this PR
  merges after #7034.

- With #6372 on main (a Fixture pass that skipped a body reads "partly
  checked"), the #6372 step runs first and the housing step second. A row
  with a skipped body and an unchecked housing stays "partly checked",
  keeps the skipped body as its cause, and gets the housing line as a
  note. Takeover refresh, as the stopped refresh check on #7119
  recommended.

**Why.** The card's own rule is that a check passes only when it judged
every operation. The housing beside the workholding was not judged, so a
passed row hides a collision risk (Prime Directive). The Machine travel
row already reads "did not run" for limits that it could not judge. One
text source keeps the card, the post, MCP and the NC simulation from
saying the same gap in three ways.

**Dropped.**
- Keep the rows "passed" with a note only (the sim note pattern). A
  truncated row would hide the note, and the row would still read as a
  pass. #7025 kept `ok: true` in `get_fixture_findings` to agree with
  `verify`; the card has no `ok` field, and its verdict word is what an
  operator reads.
- A "failed" verdict. The tool, shank and holder were checked, and the
  post is not refused; "failed" would claim a collision that nobody found.
- Change only the Collision row (the issue's wording). The housing is
  judged against the workholding, so the Fixture row hid the same gap.
- Wait for #7034 to merge. Stacking keeps the fix moving; the cost is one
  merge of the #7034 head if it moves.
- The housing step before the #6372 step. The row would read "did not
  run", and its cause would not name the skipped body.

**Cost to change.** Low. The row rule is one function in
`crates/ui/src/egui_app/issues_card/housing_note.rs`; the wording is in
`crates/app/src/housing_gap.rs`.

**Final state (2026-12-23).** What this PR keeps is the short list's one
case: the Checks-tab Collision row names the housing gap that
`housing_gaps` (#7034) reports, in the source's own line. The line is
appended to the row as main's `Note: {line}.` pattern, and the verdict
stays the row's own. The pinned test is
`the_collision_row_names_the_housing_gap_the_source_reports` in
`crates/ui/src/egui_app/tests/issues_card/fixture_cover.rs`; the helper is
`with_housing` in `crates/ui/src/egui_app/issues_card/checks.rs`.

What this PR drops is everything above it, per the maintainer session
decision of 2026-12-23 (10:02Z) and the short list (15:52Z): its own
`crates/app/src/housing_gap.rs` and
`crates/ui/src/egui_app/issues_card/housing_note.rs`, the "did not run"
verdict rule, the Fixture row wording change, and the stack on #7034.
Main's `HousingGap` enum (#7251) stays the one system and main's pinned
wordings stay.
