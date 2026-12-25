//! #877: the theme and the colour-vision mode are the user's
//! preferences, not the document's. A pick is written to the per-user
//! file at once, survives a restart, is not an unsaved change, and
//! neither File > New nor opening a project (even an older one that
//! still names a theme) changes it. A corrupt file starts at the
//! defaults with a status note. The tests point the store at a temp
//! folder: a headless State never touches the user's real file.
//! Provenance: our own tests over our own shell; no HSMWorks material.
//!
//! Gate map (M4.4): covers ui::state (state_prefs).

use std::path::PathBuf;

use camcraft_app::commands::{color_vision_of, theme_of};
use camcraft_app::prefs::{self, FILE_NAME};
use camcraft_app::schema::{ColorVision, ThemeRef};

use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::state::{CommandKind, State};

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-prefs-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    d
}

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn light() -> ThemeRef {
    ThemeRef::Named("light".into())
}

#[test]
fn a_pick_survives_new_open_and_a_restart() {
    let d = temp_dir("keep");
    let store = d.join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Dark, "no file yet: the default");
    run(&mut state, CommandKind::SelectTheme(light()));
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    let (saved, _) = prefs::load(&store);
    assert_eq!((saved.theme, saved.color_vision), (light(), ColorVision::Deutan), "written at the pick");
    assert!(!state.history.is_dirty(), "a preference is not an unsaved change");

    run(&mut state, CommandKind::NewDocument);
    assert_eq!(theme_of(&state.session_prefs), light(), "File > New keeps the theme");
    let old = d.join("old.camproj");
    std::fs::write(&old, r#"{"version": 41, "theme": {"named": "dark"}, "entities": []}"#).expect("old project");
    run(&mut state, CommandKind::OpenProjectFile(old));
    assert_eq!(theme_of(&state.session_prefs), light(), "an older file's theme key does not win");
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Deutan);

    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(theme_of(&restarted.session_prefs), light(), "the theme survives a restart");
    assert_eq!(color_vision_of(&restarted.session_prefs), ColorVision::Deutan, "so does the colour-vision mode");
}

#[test]
fn a_corrupt_preferences_file_starts_dark_and_says_why() {
    let store = temp_dir("corrupt").join(FILE_NAME);
    std::fs::write(&store, "{ not json").expect("corrupt file");
    let mut state = State::new();
    state.load_prefs_from(store);
    assert_eq!(theme_of(&state.session_prefs), ThemeRef::Dark);
    assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Off);
    assert!(state.status.contains("preferences ignored"), "{}", state.status);
}

/// #6303: a pick whose write fails is named on the status line; the pick
/// stays in force, and the next pick writes the file again.
#[test]
fn a_failed_preferences_write_is_named_and_the_next_pick_tries_again() {
    let dir = temp_dir("write-fails");
    // The file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join(FILE_NAME));
    run(&mut state, CommandKind::SelectTheme(light()));
    assert_eq!(theme_of(&state.session_prefs), light(), "the pick stays in force this session");
    assert!(state.status.contains("preferences not saved"), "named: {}", state.status);
    let store = dir.join(FILE_NAME);
    state.prefs_store = Some(store.clone());
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    assert_eq!(prefs::load(&store).0.color_vision, ColorVision::Deutan, "the next save tries again and lands");
}

/// #6303: the failed write stands as one failed row in the Issues card,
/// until a write lands; the row names the refusal and the retry.
#[test]
fn a_failed_preferences_write_is_a_row_until_a_write_lands() {
    let dir = temp_dir("row");
    // The file's folder is a plain file: no write can make it.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join(FILE_NAME));
    run(&mut state, CommandKind::SelectTheme(light()));
    let row = rows::collect(&state)
        .into_iter()
        .find(|r| r.fix == Fix::OpenSettings)
        .expect("the failed write is a row of the card");
    assert_eq!(row.level, Level::Failed);
    assert_eq!(row.subject(), Some("Preferences"));
    assert!(row.cause.starts_with("Preferences not saved:"), "{}", row.cause);
    assert!(row.cause.contains("The next save tries again."), "{}", row.cause);
    // A write that lands clears the row.
    let store = dir.join(FILE_NAME);
    state.prefs_store = Some(store.clone());
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Deutan));
    assert_eq!(prefs::load(&store).0.color_vision, ColorVision::Deutan, "the write lands");
    assert!(state.prefs_save_failure.is_none(), "the reason is gone");
    let rows = rows::collect(&state);
    assert!(rows.iter().all(|r| r.fix != Fix::OpenSettings), "the row goes with the landed write");
}

/// #6893: the theme and colour vision live in the session, not in the
/// document world. A pick changes the session only: the document saves
/// byte for byte as before, nothing lands on the history, and the
/// document version does not move. An older project file that still
/// carries a theme or a colour-vision key opens cleanly and leaves the
/// session as it was (the keys are ignored).
#[test]
fn a_pick_changes_the_session_and_never_the_document() {
    let d = temp_dir("session");
    let mut state = State::new();
    let (before, after) = (d.join("before.camproj"), d.join("after.camproj"));
    camcraft_app::project::save(&state.world, &before).expect("save before the pick");
    let version = state.doc_version;
    run(&mut state, CommandKind::SelectTheme(light()));
    run(&mut state, CommandKind::SelectColorVision(ColorVision::Protan));
    assert_eq!(state.session_prefs.theme, light(), "the pick is the session's");
    assert_eq!(state.session_prefs.color_vision, ColorVision::Protan);
    camcraft_app::project::save(&state.world, &after).expect("save after the pick");
    let read = |p: &PathBuf| std::fs::read_to_string(p).expect("read back");
    assert_eq!(read(&before), read(&after), "a pick leaves the document as it was");
    assert!(!state.history.can_undo() && !state.history.is_dirty(), "a pick is not on the history");
    assert_eq!(state.doc_version, version, "a pick is not a document change");

    for (tag, text) in [
        ("theme", r#"{"version": 41, "theme": {"named": "dark"}, "entities": []}"#),
        ("vision", r#"{"version": 41, "colorVision": "tritan", "color_vision": "off", "entities": []}"#),
        ("both", r#"{"version": 40, "theme": {"file": "C:/gone.json"}, "colorVision": "deutan", "entities": []}"#),
    ] {
        let old = d.join(format!("{tag}.camproj"));
        std::fs::write(&old, text).expect("old project");
        run(&mut state, CommandKind::OpenProjectFile(old));
        assert_eq!(state.project_path.as_deref().and_then(|p| p.file_stem()), Some(std::ffi::OsStr::new(tag)), "{tag} opens");
        assert_eq!(theme_of(&state.session_prefs), light(), "{tag}: the session's theme stays");
        assert_eq!(color_vision_of(&state.session_prefs), ColorVision::Protan, "{tag}: so does the mode");
    }
}

#[test]
fn a_headless_state_keeps_its_picks_in_memory() {
    let mut state = State::new();
    run(&mut state, CommandKind::SelectTheme(light()));
    assert_eq!(theme_of(&state.session_prefs), light());
    assert!(state.prefs_path().is_none(), "no store: the user's file is never written by a test");
}

/// #1873, #1876: the cadmpeg path has its own setter, so a pick that
/// writes the preferences keeps the path that the file states.
#[test]
fn a_pick_keeps_the_stated_cadmpeg_path() {
    let store = temp_dir("cadmpeg").join(FILE_NAME);
    let stated = prefs::ViewPrefs { cadmpeg_path: Some("/opt/cad/cadmpeg".into()), ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the path");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, note) = prefs::load(&store);
    assert_eq!(note, None);
    assert_eq!(saved.theme, light(), "the pick is written");
    assert_eq!(saved.cadmpeg_path.as_deref(), Some("/opt/cad/cadmpeg"), "the path is still there");
}

/// #3812: no control sets the external MCP servers yet, so a pick keeps
/// those of the file. A refused entry stays too, byte for byte: a save
/// never removes text that the app did not change.
#[test]
fn a_pick_keeps_the_external_mcp_servers() {
    let store = temp_dir("mcp-servers").join(FILE_NAME);
    let rows = serde_json::json!([
        {"args": ["mcp"], "command": "solidcraft-cli", "id": "solidcraft"},
        {"args": ["--tokenizer=bpe"], "command": "x", "id": "refused"},
        {"command": "y", "id": "other"},
    ]);
    // The list as the writer prints it: two-space indent, one level deep.
    let pretty = serde_json::to_string_pretty(&rows).expect("json").replace('\n', "\n  ");
    let block = format!("\"externalMcpServers\": {pretty}");
    let text = format!("{{\n  \"format\": \"{}\",\n  {block}\n}}", prefs::FORMAT);
    std::fs::write(&store, &text).expect("a file with servers");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.theme, light(), "the pick is written");
    let ids: Vec<_> = saved.external_mcp_servers.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["solidcraft", "other"], "the refused entry is not used");
    let written = std::fs::read_to_string(&store).expect("read back");
    assert!(written.contains(&block), "the stated list is kept byte for byte:\n{written}");
}

/// #853 Part 2: a language pick is written to `prefs.json`, survives a
/// restart, and is not on the undo history.
#[test]
fn a_language_pick_is_written_and_survives_a_restart() {
    let store = temp_dir("language").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectLanguage(camcraft_i18n::Lang::ZhCn));
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::ZhCn);
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "the pick is written");
    assert!(saved.language_pinned);
    assert!(!state.history.is_dirty(), "a preference is not an unsaved change");

    // Restore the source language before reading the file again: the test
    // must not pass on a stale thread-local, nor pollute later tests.
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    let mut restarted = State::new();
    restarted.load_prefs_from(store);
    assert_eq!(restarted.language, Some(camcraft_i18n::Lang::ZhCn), "the tag survives a restart");
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::ZhCn, "the stored tag is worn on load");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
}

/// #853 Part 2: an unrelated save keeps the stored language.
#[test]
fn an_unrelated_save_keeps_the_stored_language() {
    let store = temp_dir("language-keep").join(FILE_NAME);
    let stated = prefs::ViewPrefs { language: Some("zh-CN".into()), language_pinned: true, ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the tag");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.theme, light(), "the pick is written");
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "the tag is still there");
}

/// #853 Part 2: an environment override (`CAMCRAFT_LANG`) is never written
/// back into `prefs.json`: the stored tag stays for the next run. The seam
/// `init_from` poses the override the way `init_from_env` reads it, without
/// mutating the process environment (so the flag is really in force, and the
/// `env_override() ||` disjunct of the save rule is exercised).
#[test]
fn an_environment_override_is_never_written_back() {
    let store = temp_dir("language-env").join(FILE_NAME);
    let stated = prefs::ViewPrefs { language: Some("zh-CN".into()), language_pinned: true, ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the tag");
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(state.language, Some(camcraft_i18n::Lang::ZhCn), "the stored tag loads");
    // A real override wins for this run and must not be written back.
    camcraft_i18n::init_from(Some("en"));
    assert!(camcraft_i18n::env_override(), "the override is in force");
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::En, "the override wins");
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("zh-CN"), "the stored tag is untouched");
    assert_eq!(saved.theme, light(), "the unrelated pick lands");
    camcraft_i18n::init_from(None); // clear the override flag for whatever follows
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En); // and leave the source language
}

/// #853 Part 2: "follow the system locale" is an un-pin, not English. A pick
/// is undone by `follow_system_language` (Restore page defaults): the stored
/// language goes back to absent, the effective language back to the locale.
#[test]
fn follow_system_language_unpins_and_returns_to_the_locale() {
    let store = temp_dir("language-follow").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    run(&mut state, CommandKind::SelectLanguage(camcraft_i18n::Lang::ZhCn));
    assert_eq!(state.language, Some(camcraft_i18n::Lang::ZhCn), "the pick pins");
    assert!(state.language_pinned);
    state.follow_system_language();
    assert_eq!(state.language, None, "follow-system is an un-pin, not English");
    assert!(!state.language_pinned);
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::system_lang(), "the locale is in force");
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language, None, "the un-pin is written (absent key)");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
}

/// #853 Part 2: an unknown-but-well-formed tag in the file (a language this
/// build does not ship) is not worn: the interface falls back to English, and
/// the file keeps its tag for display rather than being rewritten. The save
/// step (SHOULD-FIX 4 of the review of 75ceae06): the decision rule "an
/// unrelated save never erases a stored tag" also covers a tag this build
/// does not speak - the fallback to English is for this run, and an
/// unrelated pick writes the file again without dropping the user's word.
#[test]
fn an_unknown_language_in_the_file_falls_back_to_english() {
    let store = temp_dir("language-unknown").join(FILE_NAME);
    let stated = prefs::ViewPrefs { language: Some("de".into()), language_pinned: true, ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the tag");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    assert_eq!(state.language, None, "an unshipped tag is not worn");
    assert_eq!(camcraft_i18n::lang(), camcraft_i18n::Lang::En, "the interface stays English");
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("de"), "the file keeps its tag for display");
    // The save step: an unrelated pick writes the file again.
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.theme, light(), "the unrelated pick is written");
    assert_eq!(saved.language.as_deref(), Some("de"), "an unrelated save keeps the stated tag");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
}

/// #853 Part 2, review delta SHOULD-FIX: a stored tag without the pin flag
/// (a file of an older build, or a hand edit) is still the person's stated
/// word: an unrelated save never erases it, pinned or not.
#[test]
fn an_unpinned_stored_tag_survives_an_unrelated_save() {
    let store = temp_dir("language-unpinned").join(FILE_NAME);
    let stated = prefs::ViewPrefs { language: Some("de".into()), language_pinned: false, ..prefs::ViewPrefs::default() };
    prefs::save(&store, &stated).expect("a file with the tag");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language.as_deref(), Some("de"), "an unrelated save keeps the stated tag");
    assert!(state.language_pinned, "a stated tag loads as pinned");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
}

/// #853 Part 2, review delta SHOULD-FIX: Cancel puts the whole start back,
/// the pin flag with the language. A Cancel that left the pin behind made
/// `(None, true)` reachable from a cancelled pick, and the save rule then
/// kept the cancelled tag in the file.
#[test]
fn a_cancelled_language_pick_leaves_no_pin_and_no_tag() {
    use solidcraft_ui_kit::prefs_window::Host;
    let store = temp_dir("language-cancel").join(FILE_NAME);
    let mut state = State::new();
    state.load_prefs_from(store.clone());
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
    // The window opens on the unpinned, tagless start.
    let snapshot = state.take_snapshot();
    // A deliberate pick writes the tag and pins.
    run(&mut state, CommandKind::SelectLanguage(camcraft_i18n::Lang::ZhCn));
    assert!(state.language_pinned, "the pick pins");
    // Cancel puts the start back - the pin with the language.
    state.restore(&snapshot).expect("the settings go back");
    assert_eq!(state.language, None, "Cancel puts the language back");
    assert!(!state.language_pinned, "Cancel puts the pin back");
    // An unrelated save now writes the file the start stated: no tag.
    run(&mut state, CommandKind::SelectTheme(light()));
    let (saved, _) = prefs::load(&store);
    assert_eq!(saved.language, None, "the cancelled pick leaves no tag");
    camcraft_i18n::set_lang(camcraft_i18n::Lang::En);
}
