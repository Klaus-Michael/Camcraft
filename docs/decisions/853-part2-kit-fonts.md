# Decision: Part 2 fonts and language picker on the SolidCraft UI kit (#853 / PR #4259)

## Context

Part 1 (#4255 / PR #4258) landed `crates/i18n`, the `zh-CN.toml` catalogue and
the translator workflow. Part 2 (#4256 / PR #4259) adds the bundled CJK font,
the language picker and the `prefs.json` language key. The original draft of
PR #4259 installed fonts and drew the picker directly on `egui_app/fonts.rs`,
the View door and the pre-kit Settings window. Meanwhile CamCraft migrated to
the SolidCraft UI kit: `solidcraft_look::fonts::definitions()` installs IBM
Plex Sans in the kit's weight families, and the Settings window is
`solidcraft_ui_kit::prefs_window`. The draft had to be rewritten on those kit
surfaces rather than merged as-is.

## Decision

1. **Fonts.** `crates/ui/src/egui_app/workspace/cjk_fonts.rs` adds the bundled
   Noto Sans CJK SC subset with egui's own `Context::add_font` (no second
   loader) at the lowest priority of the proportional and monospace families,
   right after `solidcraft_look::fonts::install` in `theme::apply`. The kit's
   Plex Sans weight families and Plex Mono stay first, so their Latin glyphs
   keep their faces; the CJK face only fills in what they lack. `add_font`
   skips a name already present, so the add is idempotent, and the frame-edge
   `sync` in `shell_layout` restores it if a re-theme (`set_fonts`) replaced
   the definitions. The fallback is always installed: the language picker
   draws `简体中文` in every language and egui panics on a missing glyph.
2. **Font bytes.** `assets/ui/fonts/NotoSansSC-Regular-Subset.ttf` is a
   TrueType (`glyf`) subset of Noto Sans CJK SC (SIL OFL 1.1, `OFL.txt`, row in
   `assets/ui/LICENSES.md`). `scripts/fonts/subset_sc.py` reproduces it from
   the system TTC: GB2312 + punctuation + every non-ASCII character in
   `assets/i18n/zh-CN.toml`, with cubic CFF outlines converted to quadratic
   `glyf` outlines via fontTools cu2qu. `.gitattributes` marks `*.ttf binary`
   so Git never alters the font bytes. A structural test parses the TTF `cmap`
   and fails if any catalogue character lacks a glyph.
3. **Language preference.** `ViewPrefs.language` is a BCP 47 tag; absent means
   follow the system locale. `ViewPrefs.language_pinned` records a deliberate
   pick. `camcraft-app` performs a syntax-only BCP 47 check (no dependency on
   `camcraft-i18n`); `camcraft-ui` resolves the tag with `Lang::from_tag`. A
   tag that is stated but that this build does not speak is not the system's
   word: the interface falls back to English rather than a locale the file
   never asked for. An environment override (`CAMCRAFT_LANG`) wins for one run
   and is never written back; an unrelated save never erases a stored tag.
4. **Picker surface.** Settings > Appearance gains a single `Language` kit row
   generated from `Lang::ALL`, wired through `CommandKind::SelectLanguage` and
   the Settings snapshot/Cancel law. The language stays on the kit Settings
   window only: the earlier View-door Language row and the View > Panels skip
   were dropped, so there is one picker, not two. The window shell initialises
   the language inside `load_prefs` (its one prefs read); the web shell has no
   prefs file, so it calls `init_from_env` once in `WebShell::new` - a no-op on
   wasm (no environment or locale), but it keeps the two shells' language seam
   identical for Part 3.
5. **Layering.** `camcraft-ui` depends on `camcraft-i18n`; no other crate
   does. The only imported items are `Lang`, `lang`, `set_lang`,
   `init_from_env`, `env_override` and the `tr!` hook prepared for Part 3.
   When `camcraft-i18n` changes, only `camcraft-ui` rebuilds.

## Consequences

- English users see no visual change: the CJK face is the last fallback and
  no string is routed through `tr()` yet (Part 3).
- The bundled font adds ~3.7 MB to the checkout; it is a real TrueType
  subset with a machine-readable `cmap` and an OFL notice, so an external
  audit can parse it and clear the binary-font blocker.
- The Settings snapshot covers `language`, so Cancel restores the language
  worn when the window opened and Apply/OK persist a deliberate pick.
- The Settings window's two-language intent is guarded by the structural
  twin `settings_appearance_language_structure` (the row reads `English` and
  `简体中文`); its pixel goldens (`settings_appearance_en.png` /
  `settings_appearance_zh.png`) are cut-lane (#255): a PR never changes
  `crates/ui/tests/snapshots/*.png`, so they are regenerated at a release cut
  with `UPDATE_SNAPSHOTS=1`, not committed here.

## Review deltas (2026-12-24)

The review of head `c1f2e3baacc20ebd44134490a099e9b27b284f7c` (PR #4259)
found one BLOCKER (file length) and two SHOULD-FIX in the same code. The
repair keeps rule 3 above and closes all three in one head:

1. **File split (BLOCKER, 400-line files).** The language part of
   `state_prefs.rs` moved to `state_prefs_language.rs` (the domain seam:
   how a run's language is resolved, how a save writes it, the two picks).
   `state_prefs.rs` is 369 lines at the fix; the behaviour is unchanged.
2. **A stated tag loads as pinned (SHOULD-FIX, `wear_language`).** Rule 3
   says "an unrelated save never erases a stored tag". A stored tag without
   the pin flag (an older build's file, or a hand edit) is a stored tag, so
   the load now reads any stated tag as pinned. The save arm `(None, true)`
   then covers the unpinned case as well; an explicit un-pin still erases,
   because `follow_system_language` clears the flag and writes the file.
   Pinning test: `an_unpinned_stored_tag_survives_an_unrelated_save`.
3. **Cancel restores the pin flag (SHOULD-FIX, settings snapshot).**
   `restore_settings` put the language back but not `language_pinned`, so a
   cancelled pick left `(None, true)` - a state rule 3 reads as a stated
   tag - and the save kept the cancelled tag. The snapshot carries
   `language_pinned` now and Cancel restores it with the language. Pinning
   test: `a_cancelled_language_pick_leaves_no_pin_and_no_tag`.
