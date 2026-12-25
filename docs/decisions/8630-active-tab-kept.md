# 8630 - the active document keeps its tab when the strip overflows

## #8630 - Document tabs: at a narrow window the active document's tab is not drawn

**What was decided.** `tab_plan` (in `crates/ui/src/egui_app/panes/app_bar_doc.rs`)
plans the active document's tab first and never drops it: neighbours fill only the
room left around it. When even the active tab's own box does not fit the room, the
strip draws that one tab, shortened to the room it has (the existing single-tab
squeeze path), and every other document moves to the "More open documents"
overflow menu.

**Why.** Issue #8630: at window widths of 720-760 px the active document with the
long name `a-long-project-name-for-the-fixture-plate.camproj` was not drawn in the
strip; a neighbour with a shorter name was drawn instead. Its box, clamped to
`bar.width() - PLUS_WIDTH`, can never fit the room `bar.width() - PLUS_WIDTH -
overflow_width`, so the fit loop skipped it with no special case for the active
tab. The issue's expected behaviour is "the active document always has its tab,
with a shortened name when there is no room". The structural pin
`the_narrow_tab_strip_keeps_the_active_documents_tab` records the red run at
720/740/760 px on main `5fd6d1d1a4` and the green run after the fix.

**What was considered and dropped.**
- Squeezing the active tab to a small floor while keeping some neighbours visible:
  dropped - it invents a width policy the issue does not ask for, and the
  single-tab squeeze is the established pattern in the same function's draw path.
- Ellipsising the name inside the tab: dropped - the tab already clips its galley
  to the box (`with_clip_rect`), so a shorter box is the shortening mechanism.

**What it would cost to change later.** One function and its tests: a different
overflow policy (for example neighbours squeezed before the active tab) changes
`tab_plan` and `the_narrow_tab_strip_keeps_the_active_documents_tab` only.