<!-- Purpose: which surface of the CamCraft window shows what (#6176); our own design notes and the UI owners' recorded decisions, no vendor material. -->

# The UI structure: which surface shows what

This guide is for agents and contributors who change `crates/ui`. It tells
you where a control or a message goes. It adds no rule. Each rule here is a
decision of the UI owners or of the maintainer, and each one names its
source (links at the end). Where the code on `main` does not yet follow a
decision, the gap is in "Known gaps".

The root `AGENTS.md` and `crates/ui/AGENTS.md` stay the law. If this guide
and those files disagree, those files are correct.

All paths are under `crates/ui/src/egui_app/` unless the path says otherwise.

## 1. The surfaces of the window

The window is a stack of SolidCraft kit cards over the 3D view
(`workspace/`, [#5228]). The default layout is: the app bar and the ribbon at
the top, the Browser at the left, the Properties card at the right, the view
between them, and the Issues card at the bottom (`workspace/places.rs`).
Layout is view state. It is never a command and never goes into the project
file.

| Surface | Code | It is for | It may show | It must not show |
|---|---|---|---|---|
| App bar | `panes/app_bar.rs`, `panes/app_bar_doc.rs` | The CamCraft mark, Home, the File menu, Save, Undo, Redo, the document tabs, the command search, Donate, Feedback, Help, Settings | Fixed buttons and the document name | A message, a state word, a reason |
| Menus | `panes/menu_bar.rs`, `panes/menu_rows.rs`, `panes/table.rs` | File is the only menu (#7030). The other titles of the one command table group the commands for the search | Commands with their shortcuts | A command that is not in the command table |
| Ribbon | `panes/ribbon_strip.rs`, `panes/row_plan.rs`, `panes/ribbon_row.rs`, `panes/ribbon_menus.rs` | One labelled row: Setup, the operation families of the active setup's machine, Run at the right; the machine type button is a preference | Command buttons and the menus of their groups | Status text or a reason |
| Browser | `browser_pane.rs`, `browser_tree.rs`, `tree_state.rs`, `tree_badges.rs` | The tree of setups, models, fixtures, tools and operations | The name, the glyph and the state. On `main`: a status badge (`tree_badges.rs`) and ONE state word in the state column. With [#5995] (open): the kit error mark and a "Show <name> in Issues" action; the state word is the tooltip and the accessible value; `tree_badges.rs` goes away ([5952-kit-browser], deviation 1) | A reason text, also not on hover ([#6006], [#5995]) |
| Properties (operation pages) | `op_page/` (band, header, groups, actions), `pages.rs`, `layout/form.rs`, `layout/status.rs` | The editor of the selected node | Fields; the status band with ONE state word and one line of facts; "See Issues" for Blocked and Post refused | A blocked, failed or refusal reason ([#6006], [#6146]) |
| Setup pages | `setup_pages.rs`, `setup_*_page.rs`, `stock_page.rs`, `wcs_page.rs`, `machine_page.rs`, `fixtures_page.rs` | The controls that act on ONE setup ([#1104]) | That setup's fields | Controls of another setup; the setup list's controls |
| Viewport | `shell.rs` (view body), `view_pass.rs` | The 3D view | The model, the stock, the paths and the pick highlights | Text messages |
| Viewport HUD | `viewport_hud.rs`, `viewport_bar.rs`, `viewport_toolbar.rs`, `viewport_hint.rs`, `compass_caption.rs` | The view compass, the bottom control bar, the toolbar, the one-line mouse hint | View controls; the hint line names controls or the live drag mode | A result, a warning or a reason |
| Playback card | `playback_card.rs` | The Simulate transport at the bottom of the view ([#5506]) | Play, the timeline (its hover names the operation with its time, start and end, #7889), the time, the speed, Stop; a readout line of the program Z at the tip, the work offset, the deepest cut Z of the operation and the one-word Fixture verdict ([#6372]); after the place, "Uncut stock shown (display only)" while a program of several setups is drawn on the raw block ([#8226]) | Any other check result or a reason text (they go to the Checks tab and the Issues card) |
| Issues card | `issues_card.rs`, `issues_card/` (rows, jobs, checks) | The one home of every reason text | Issues tab: one row per open issue (level, cause, one fix button). Jobs tab: the post in work, running and waiting generations with Cancel. Checks tab: each check as passed, failed or did not run (the Fixture row also "partly checked" when it skipped a body) | A softened refusal: a refused post stays "failed" until the gate lifts it |
| Issues pill | `workspace/issues_fold.rs` | The folded Issues card ([#5953]) | The counts ("1 failed · 1 stale · 1 note"); a click unfolds the card; on hover, a tooltip with the same explanation text that the Issues card shows ([#6176 decisions]) | Nothing hides it: the counts never leave the screen |
| Toasts | `view_notices` (arrives with [#6153]) | A short notice over the view ([#5955]) | One sentence that times out | A reason that has no row in the Issues card; a refusal toast that times out |
| Progress | `gen_overlay.rs` today; the kit's `progress_action` with [#6153] | Long work: generation, file import | The job, the place in the batch, the time, a bar, Cancel | Work without Cancel |
| Dialogs and confirms | `kit_prompt.rs`, `unsaved_prompt.rs`, `overwrite_prompt.rs`, `step_units_prompt.rs`, `dxf_units_dialog.rs`, `post_dialog*.rs`, `tool_library_dialog/`, `fixture_*_dialog.rs` | A form the user fills, or a decision only the user can make ([#5958]) | The kit `Window` or `Confirm` frame with CamCraft's body | A notice that needs no answer (use a toast) |
| Settings window | `settings_window.rs`, `settings_*.rs` | The per-user settings (`prefs.json`, `view.json`), outside the project and the undo history | Appearance, Graphics, Graphics device, Tools and import, AI, Viewport toolbar, Navigation, Updates, About | Project data |
| Start page | `home.rs`, `tips.rs` | The recent projects and the start tip ([#5961]) | Recent files; "Missing" on a gone file | — |
| Status line | `panes/status_bar.rs`, `panes/status_chips.rs`, `status_alert.rs` | The chips at the right: units, work offset, post ([#5233]) | The chips. Today also one line of feedback (see gaps) | After [#5955]: no message text; the chips stay |

## 2. Where a message goes

Find the kind of message in the left column. Put it only on the surfaces of
that row.

| Kind of message | Where it goes | Source |
|---|---|---|
| The state of a node (Blocked, Failed, Post refused, Stale, Needs review, "box only" on a fixture) | The state on the Browser row (one word; with [#5995], the kit mark with the word as tooltip and accessible value); ONE state word on the page's status band; the pill counts | [#5502], [#6006], [#6176 decisions] |
| The reason (why it is blocked, why it failed, why the post refused, why it is stale, why a fixture is box only) | ONLY the Issues card, and the Issues pill's hover tooltip. The page band says "See Issues" and opens the card at that operation | [#6006], [#6146], [#6176] |
| A failure of work that the user started (a failed import) | A row in the Issues card, and also the kit's error notice with OK, because the user waits for the result | [#5955] owner feedback |
| A short notice (saved, generated, a file written) | A toast that times out | [#5955] |
| A refused post | A toast with no lifetime (it never times out and never hides) and its row in the Issues card | [#5955] |
| Long work (generation, a long import) | A progress element with Cancel. Cancel changes nothing in the document | [#2257], [#5955] owner feedback |
| A decision that only the user can make (save or lose changes, overwrite a file, a unit) | A kit `Confirm` | [#5958] |
| A check result (collision, travel, fixture) | The Checks tab: passed, failed or did not run. "Did not run" is never "passed"; a Fixture check that skipped a body reads "partly checked" (#6372) | [#5504] |

The owners' words:

- 7 Dec 2026: failure and refusal reason texts appear only in the Issues
  card ([#6006]).
- 8 Dec 2026, UI owner: "the row should just say something is blocked. All
  the actual error messages go into the issues card." ([#6176 owner comment])
- 7 Dec 2026, on a real STEP import: failure texts go to the status/Issues
  card, and a long import shows progress with Cancel ([#5955] comment).

Rules for the Enter key on a decision prompt, as decided:

- A decision prompt has no default answer on Enter. This includes the
  unsaved-changes and overwrite prompts. It replaces the "Enter answers the
  primary" rule of [5958-kit-dialogs] (UI owner, 8 Dec 2026,
  [#6176 decisions]).

- A unit prompt (STEP, DXF) gives Enter no answer. A unit is a safety
  choice: a wrong one scales the part by 25.4 ([5958-kit-dialogs]).
- In the Post dialog, Enter belongs to the fields. It never presses Post or
  Apply ([5958-kit-dialogs-2]).
- Only the topmost prompt takes keys. One Escape closes one prompt.
- Escape and the close button are Cancel.

## 3. SolidCraft UI kit rules (decided)

- **Conform to the kit in all cases.** Owner decision of 6 Dec 2026: "Conform
  to SolidCraft in all cases. A gap in the kit goes to SolidCraft as a
  proposal. No local look-alike copy stays." ([5965-kit-conform]). A gap goes
  on the proposal list [#6159], with its local workaround and a decision file.
- **One kit text catalog.** The kit reads its words by id, and it keeps the
  FIRST catalog that a process installs. CamCraft has one catalog:
  `layout/kit_text.rs`. Each new kit id goes there, in the block of its
  surface ([5953-kit-issues-card], [#6058]).
- **Theme tokens, no colour literals.** Colours, sizes and spacing come from
  the theme tokens (`theme.rs`, re-exported from `crates/ui-kit`). Feature
  code names no colour literal ([#4245] step A; the kit's own rule). The
  built-in themes come from SolidCraft's look ([5964-kit-themes]).
- **Keyboard and AccessKit parity.** Each control that a pointer can use, the
  keyboard can use too, and it has an AccessKit name and role. Behaviour
  tests assert labels, roles and enabled state, not pixels
  (`tests/structural.rs`; `crates/ui/AGENTS.md`, "Tests"). Examples: kit
  table rows take Tab and Enter ([5960-kit-tables-2]); with [#5995] (open)
  the Browser takes the arrows, Left/Right fold, Enter and F2; an Issues row
  has the keyboard route to Copy details ([5953-kit-issues-card]).
- **The Settings window owns its draft state.** The Settings window holds its
  changes while it is open. OK writes and closes, Apply writes and stays, Cancel, Escape and the
  close button put every value back and write nothing. A write that fails
  is named in the Issues card, and the change stays held ([#6058], [#5957]).
  This is decided for the Settings window only, and it arrives with [#6058]
  (gap 9).
- **Compact table row: 28 pt.** The kit's compact row is `control_height`,
  28 pt. A denser row is a kit gap ([5960-kit-tables-3], [#6159] items 1, 2
  and 5).
- **Every UI change is a command.** Layout and hover are view state; a state
  change is an undoable command (`crates/ui/AGENTS.md`).

## 4. Known gaps on `main` (c5aa918fb)

Each gap names its issue or open PR, or says none exists yet. This guide
does not fix code.

1. **Browser row hover names the reason.** `tree_state.rs::row_state` puts
   "kind: blocked - why" on the hover text, and `browser_tree.rs` (#4480
   block) puts "kind: failed - why". Fix in flight: PR [#5995] ([#5952]).
2. **Fixture rows name a reason in the row.** `browser_tree.rs::fixture_row_suffix`
   shows "box only: <reason>" (`crates/app/src/fixture_view.rs`). Decided:
   the row shows only "box only", and the reason goes to the Issues card
   ([#6176 decisions]). Fix in [#6185].
3. **The Stale band names the stale reason.** `op_page/band.rs` writes the
   reason in the sub line. Decided: the band shows only "Stale"; the reason
   goes to the Issues card and to the Issues pill's hover tooltip
   ([#6176 decisions]). Fix in [#6185].
4. **No toasts yet.** The status line still carries the one-line feedback
   and the refusal alert (`panes/status_bar.rs`, `status_alert.rs`). A
   refused post shows in its own window (`post_refusal.rs`). The update
   notice sits in the ribbon (`update_notice.rs`). Fix in flight: PR
   [#6153] ([#5955]).
5. **Import has no progress with Cancel, and an import failure shows only
   on the status line.** Fix in flight: PR [#6153] ([#5955]).
6. **Progress draws with CamCraft's own overlay** (`gen_overlay.rs`), not the
   kit's `progress_action`. Fix in flight: PR [#6153].
7. **Enter on the unsaved and overwrite prompts answers the primary**
   (Save, Save As; `Labels::enter` is true, `kit_prompt.rs`). Decided: a
   decision prompt has no default answer on Enter ([#6176 decisions]). Fix
   in [#5958].
8. **Dialog frames not yet on the kit.** `window_chrome.rs` still draws its
   own title row. Tracked in [#5958]; the tool library frame is PR [#6158].
9. **Settings window not yet on the kit Preferences window** (OK, Cancel,
   Apply, held drafts). PR [#6058] ([#5957]).
10. **Kit gaps with a local workaround:** the Machine page grid on
    `egui::Grid`, the dense tool library body, painted menu group headings
    without an AccessKit node, host token groups in a theme file. All are
    on [#6159].
11. **Colour literals.** Several non-test files in `egui_app/` still name a
    `Color32` constant or literal (for example `shell.rs`, `heights_key.rs`,
    `gcode_highlight.rs`). Some can be view-ink tables; each needs a check
    against the token rule. No issue exists yet.
12. **A raw button on a page banner.** The post offer in `pages.rs` uses `layout::status_banner`
    with a raw `ui.button` beside it, not the form seam ([#1122]).

## 5. Checklist for a UI PR

- [ ] Each new control or message is on the surface that section 1 gives it.
- [ ] A state shows as ONE word; its reason is only in the Issues card
      (section 2).
- [ ] A short notice is a toast; a refusal toast never times out; long work
      has progress with Cancel; a confirm asks only for a user decision
      (section 2).
- [ ] Enter gives no answer on a decision prompt
      (section 2).
- [ ] The surface uses the kit component. A kit gap is on [#6159] with a
      decision file (section 3).
- [ ] Each new kit id is in `layout/kit_text.rs` (section 3).
- [ ] No colour literal; colours and sizes from the theme tokens (section 3).
- [ ] Keyboard and AccessKit work for each new control, with a structural
      test (section 3).
- [ ] The Settings window holds its draft until OK or Apply; Cancel writes nothing
      (section 3).
- [ ] A state change is an undoable command (`crates/ui/AGENTS.md`).
- [ ] The PR does not add a gap from section 4. If it closes one, it says so.

## Sources

[#1104]: https://github.com/NeoTech/Camcraft/issues/1104
[#1122]: https://github.com/NeoTech/Camcraft/issues/1122
[#2257]: https://github.com/NeoTech/Camcraft/issues/2257
[#4245]: https://github.com/NeoTech/Camcraft/issues/4245
[#5228]: https://github.com/NeoTech/Camcraft/issues/5228
[#5233]: https://github.com/NeoTech/Camcraft/issues/5233
[#5502]: https://github.com/NeoTech/Camcraft/issues/5502
[#5504]: https://github.com/NeoTech/Camcraft/issues/5504
[#5506]: https://github.com/NeoTech/Camcraft/issues/5506
[#5952]: https://github.com/NeoTech/Camcraft/issues/5952
[#5953]: https://github.com/NeoTech/Camcraft/issues/5953
[#5955]: https://github.com/NeoTech/Camcraft/issues/5955#issuecomment-7492865637
[#5957]: https://github.com/NeoTech/Camcraft/issues/5957
[#5958]: https://github.com/NeoTech/Camcraft/issues/5958
[#5961]: https://github.com/NeoTech/Camcraft/issues/5961
[#5995]: https://github.com/NeoTech/Camcraft/pull/5995
[#6006]: https://github.com/NeoTech/Camcraft/issues/6006
[#6058]: https://github.com/NeoTech/Camcraft/pull/6058
[#6146]: https://github.com/NeoTech/Camcraft/pull/6146
[#6153]: https://github.com/NeoTech/Camcraft/pull/6153
[#6158]: https://github.com/NeoTech/Camcraft/pull/6158
[#6159]: https://github.com/NeoTech/Camcraft/issues/6159
[#6176]: https://github.com/NeoTech/Camcraft/issues/6176
[#6176 owner comment]: https://github.com/NeoTech/Camcraft/issues/6176#issuecomment-7513185766
[#6176 decisions]: https://github.com/NeoTech/Camcraft/issues/6176#issuecomment-7513967657
[#6185]: https://github.com/NeoTech/Camcraft/issues/6185
[#6372]: https://github.com/NeoTech/Camcraft/issues/6372
[#8226]: https://github.com/NeoTech/Camcraft/issues/8226
[5953-kit-issues-card]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5953-kit-issues-card.md
[5958-kit-dialogs]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5958-kit-dialogs.md
[5958-kit-dialogs-2]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5958-kit-dialogs-2.md
[5952-kit-browser]: https://github.com/NeoTech/Camcraft/pull/5995/files
[5960-kit-tables-2]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5960-kit-tables-2.md
[5960-kit-tables-3]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5960-kit-tables-3.md
[5964-kit-themes]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5964-kit-themes.md
[5965-kit-conform]: https://github.com/NeoTech/Camcraft/blob/c5aa918fb/docs/decisions/5965-kit-conform-to-solidcraft.md
