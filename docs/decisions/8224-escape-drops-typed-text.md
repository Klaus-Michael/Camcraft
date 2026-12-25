## #8224 - Escape drops the typed text in the fields that commit when left

**Decided.** egui takes the focus away from a text field on Escape, so a
field that commits on focus loss also committed on Escape. Three such
fields now check for Escape in the frame where they lose the focus, and
then drop the typed text and keep the value as it was:

- the Post page's Program number and Program comment (`program_info.rs`);
- the text options of a post script on the Post page, one line and many
  lines (`post_script_options.rs`, the draft path; `commit_text_on_change`
  false);
- the cadmpeg program path in Settings > Tools and import
  (`settings_cadmpeg.rs`): Escape clears the window's draft
  (`PrefsHold::cadmpeg_draft`), so the field shows the kept path again.
  The field holds the keys while it has the focus, so this Escape is not
  the window's Cancel; the window stays open (pinned).

Enter, Tab and a click elsewhere still commit. Pinned: Enter and Tab for
the program fields, Tab and a click elsewhere for the post script text
options, Enter for the cadmpeg path (the tests that were there).
The check is the one #8216 uses for its field: `lost_focus()` and
`key_pressed(Escape)` in the same frame.

**Why.** The issue's expected result: Escape cancels, as in the shared
number field (`fields_numeric.rs`) and the spindle speed row.

**Considered and dropped.**

- One shared helper for the check. Each field holds its draft in a
  different place (egui memory, the property grid's draft map, the
  Settings window's `PrefsHold`), so only the one-line test would be
  shared. Three call sites of the same one line read more plainly.
- The text options in the floating Post dialog (`commit_text_on_change`
  true). They write into the dialog's own draft at each key, and Escape
  closes that dialog without a command (`post_dialog_keys_tests.rs`,
  `escape_closes_the_dialog_without_a_command`). No change there.

**Cost to change later.** Small: the check is one line in each field.
