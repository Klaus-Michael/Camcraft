//! #6300 slice D (UI audit #6292 group D): the windows (fixture library,
//! post dialog, preferences, Settings window, tips, G-code viewer, guided
//! setup, guided tool, tool shape, AI provider) show a state word; the
//! reason is a row of the Issues card and is on no page or status line.
//! Each test reads the reason in the Issues store and, separately, the
//! page text, and checks that the reason is not on the page.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::state (status_reasons, state_fixture_library,
//! state_prefs, state_settings, state_setup_post_options) and
//! ui::egui_app::issues_card.

use crate::egui_app::issues_card::rows::{self, Fix, IssueRow};
use crate::state::{CommandKind, FixtureLibDialog, State};

fn row_of(state: &State, area: &str) -> Option<IssueRow> {
    rows::collect(state).into_iter().find(|r| matches!(&r.fix, Fix::Dismiss(id) if id.area() == Some(area)))
}

/// The reason of `area` as the Issues store holds it.
fn stored(state: &State, area: &str) -> String {
    state.issues_view.reasons.get(area).unwrap_or_default().to_owned()
}

fn library_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-6300d-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp folder");
    dir
}

fn insert(state: &mut State, rpy_deg: [f64; 3]) {
    let k = CommandKind::InsertFixtureFromLibrary { entry: "Missing".into(), setup: None, pos: [0.0; 3], rpy_deg };
    state.pending.push_back(k);
    state.drain_actions();
}

fn insert_error(state: &State) -> Option<String> {
    match state.fixture_lib.as_ref() {
        Some(FixtureLibDialog::Insert(d)) => d.error.clone(),
        _ => None,
    }
}

#[test]
fn an_unreadable_fixture_library_is_a_word_in_the_dialog_and_a_row_in_the_card() {
    let dir = library_dir("unread");
    let mut state = State::new();
    state.fixture_lib_dir = Some(dir.clone());
    let file = camcraft_app::fixture_library::library_path(&dir);
    std::fs::write(&file, b"this is { not a library").expect("write the bad library");
    state.open_fixture_library_insert("Setup1".into());
    let page = insert_error(&state).expect("the dialog says a word");
    let reason = stored(&state, "Fixture library");
    assert!(!reason.is_empty(), "the reason is in the Issues store");
    assert!(page.contains("see Issues"), "{page}");
    assert!(!page.contains(&reason) && !state.status.contains(&reason), "{page} / {}", *state.status);
    assert!(row_of(&state, "Fixture library").is_some_and(|r| r.cause.contains(&reason)));
    // The same area working again removes its row.
    std::fs::remove_file(&file).expect("remove the bad library");
    state.open_fixture_library_insert("Setup1".into());
    assert!(row_of(&state, "Fixture library").is_none(), "a good read removes the row");
    assert_eq!(insert_error(&state), None);
}

#[test]
fn a_refused_fixture_insert_is_a_word_in_the_dialog_and_a_row_in_the_card() {
    let dir = library_dir("insert");
    let mut state = State::new();
    state.fixture_lib_dir = Some(dir);
    state.open_fixture_library_insert("Setup1".into());
    insert(&mut state, [0.0; 3]);
    let page = insert_error(&state).expect("the dialog says a word");
    let reason = stored(&state, "Fixture library");
    assert!(reason.contains("Missing"), "{reason}");
    assert!(page.contains("see Issues") && !page.contains("Missing"), "{page}");
    assert!(!state.status.contains("Missing"), "{}", *state.status);
    assert!(row_of(&state, "Fixture library").is_some());
    // The non-finite angle arm.
    insert(&mut state, [f64::NAN, 0.0, 0.0]);
    assert!(stored(&state, "Fixture library").contains("finite"));
    assert!(!state.status.contains("finite"), "{}", *state.status);
}

#[test]
fn a_refused_fixture_save_is_a_word_in_the_dialog_and_a_row_in_the_card() {
    let dir = library_dir("save");
    let mut state = State::new();
    // A file where the library folder should be: the write cannot land.
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    state.fixture_lib_dir = Some(blocker.join("inner"));
    state.open_fixture_library_save("Setup1".into());
    state.save_fixtures_to_library(false);
    let Some(FixtureLibDialog::Save(d)) = state.fixture_lib.as_ref() else { panic!("the dialog stays open") };
    let page = d.error.clone().expect("a word");
    let reason = stored(&state, "Fixture library");
    assert!(!reason.is_empty());
    assert!(page.contains("see Issues") && !page.contains(&reason), "{page}");
    assert!(!state.status.contains(&reason), "{}", *state.status);
}

#[test]
fn a_failed_preferences_write_is_a_word_on_the_bar_and_the_reason_is_in_the_card() {
    let dir = library_dir("prefs");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join("prefs.json"));
    state.pending.push_back(CommandKind::SelectColorVision(camcraft_app::schema::ColorVision::Deutan));
    state.drain_actions();
    let why = state.prefs_save_failure.clone().expect("the write failed");
    assert!(state.status.contains("preferences not saved") && state.status.contains("see Issues"), "{}", *state.status);
    assert!(!state.status.contains(&why), "the bar must not repeat the reason: {}", *state.status);
    let row = rows::collect(&state).into_iter().find(|r| r.fix == Fix::OpenSettings).expect("the card row");
    assert!(row.cause.contains(&why), "{}", row.cause);
}

#[test]
fn a_failed_settings_write_is_a_word_in_the_window_and_a_row_in_the_card() {
    let dir = library_dir("settings");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_prefs_from(blocker.join("prefs.json"));
    state.hold_prefs();
    state.persist_prefs();
    let result = state.write_held_prefs(true);
    let window = result.expect_err("the write is refused");
    let reason = stored(&state, "Settings write");
    assert!(reason.contains("preferences file cannot be written"), "{reason}");
    assert!(window.contains("see Issues") && !window.contains("cannot be written"), "{window}");
    assert!(!state.status.contains("cannot be written"), "{}", *state.status);
    assert!(row_of(&state, "Settings write").is_some());
    // The write lands: the row goes.
    state.prefs_store = Some(dir.join("good-prefs.json"));
    state.persist_prefs();
    assert!(state.write_held_prefs(true).is_ok());
    assert!(row_of(&state, "Settings write").is_none());
}

#[test]
fn a_new_document_keeps_the_reasons_of_the_windows_of_slice_d() {
    let mut state = State::new();
    for area in ["Fixture library", "Post settings", "Settings write", "Guided setup", "Guided tool", "Tips", "AI provider"] {
        state.fail(area, "failed", "why");
    }
    state.pending.push_back(CommandKind::NewDocument);
    state.drain_actions();
    for area in ["Fixture library", "Post settings", "Settings write", "Guided setup", "Guided tool", "Tips", "AI provider"] {
        assert!(row_of(&state, area).is_some(), "{area} belongs to a window: a new document keeps it");
    }
}

#[test]
fn the_tool_refusal_row_exists_only_while_a_surface_shows_its_word() {
    let mut state = State::new();
    state.refuse(crate::state::ErrorScope::Tool, "tool not updated: boom-6300".into());
    let row = |s: &State| rows::collect(s).into_iter().any(|r| r.fix == Fix::ToolLibrary("refusal".into()));
    assert!(!row(&state), "no tool window and no tool page: no word, so no row");
    state.new_tool_form = true;
    assert!(row(&state), "the tool page shows the word: the row exists");
}
