## #7695 - Choice buttons: the chosen one draws in the Parameters-window blue

**What was decided.** The shared choice control (`kit_segments`,
`crates/ui/src/egui_app/layout/segments.rs`) sets the kit's `primary` flag
on its `Segments` config, so every choice row draws its chosen option in
`form_primary` - the SolidCraft Parameters-window blue the tester named -
wherever that pair reads at the body tier. The flag is set once in the one
control (`choice_primary()`); no page styles a segment of its own. The
three choice rows that called the kit's `segmented` directly (the own /
follow-the-document choice, the library pages' source filter, the graphics
settings) take the same guarded flag, so one look is on screen (review of
PR #8262, SHOULD-FIX).

**Revision after the review of PR #8262 (BLOCKER 1).** The first head set
the flag unconditionally. The review measured the painted ink and fill of
the chosen option over the kit themes: in `1-bit` and `1-bit-dark` the
label was white on white / black on black (1.00:1), and in `dark` (the
default theme) and `one-dark` it read 3.54:1 - under the app's
`contrast::BODY` floor of 4.5:1. The kit's `segmented` paints the chosen
segment in `on_accent` on `form_primary` when the flag is set, with no
contrast check of its own; the kit's own buttons pick a readable ink
(`actions.rs` at the pinned rev), the flag does not. The flag is now set
only where that pair reads at the floor (`primary_flag()`); the other
themes keep the kit's pale chosen pair (`selected_ink` on `selected_bg`)
until the kit picks a readable ink itself. A test walks every built-in kit
theme and reads the pair the widget would paint for it
(`segments_tests.rs`). The dark-theme highlight the issue asks for stays
open with the kit: it needs the readable ink choice of the kit's buttons
inside `segmented`, and the kit is a pinned upstream rev - a gap on #6159.

**Second revision (delta review of PR #8262).** The kit draws the words of a
disabled segment in `form_dim`. On the blue that pair reads 1.01:1 to
2.51:1. So a chosen option that is not available, or a choice in a disabled
row, keeps the pale pair (`choice_primary(ui, chosen_on)`). The contrast
test also reads the default `dark` and `light` tables, which the list of
kit themes does not hold. In `dark` the chosen button looks as before.

**Why.** The issue's open question asks for a comparison with SolidCraft
first. At the pinned kit rev (feb7a6c): SolidCraft's Parameters window
marks its selection in `form_primary`; SolidCraft's own choice rows (the
Preferences window) draw the same kit `segmented` control CamCraft already
draws, with plain defaults, whose chosen highlight is the theme's faint
`selected_bg` pair. The kit exposes the Parameters-window blue through its
own `primary` flag. Setting it once in the adapter gives the expected
highlight on every page with one shared style. The group box is the kit's
own frame (`control_fill` ground plus the `control_border` stroke), and it
is already drawn under both built-in themes (`borders.bevel` is None
there).

**Considered and dropped.** (a) No change: the light-theme highlight
stays faint and the tester's report stands. (b) `workspace_accent`: that
is the SolidCraft viewport-panel look, not the blue the issue names.
(c) A CamCraft-side theme override of `selected_bg`/`selected_ink`:
built-in tables draw the SolidCraft palette (owner decision of
2026-12-06, #6159: conform to SolidCraft in all cases), and the
theme-file override in `skin.rs` is a different law. (d) The unconditional
flag of the first head: dropped by the review - it painted an unreadable
chosen option in four kit themes (the revision above). (e) A readable-ink
choice inside the kit's `segmented`, the fix that would keep the blue in
`dark` too: it is a change to the pinned upstream rev, so it belongs to
#6159, not to this PR.

**Cost to change later.** One function (`choice_primary`):
returning `true` unconditionally repaints every row in the blue without
the guard; returning `false` returns every row to the default pair at
once. When the kit's `segmented` picks a readable ink (#6159), the guard
can go and the blue reaches every theme.
