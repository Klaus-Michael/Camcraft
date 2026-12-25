//! #6300 slice A (UI audit #6292 group A): a failed open, save, drop,
//! panel setup or export tells only a state word on the status line; its
//! reason is a row of the Issues card, with a Dismiss fix. A post that
//! wrote its file with a warning does the same at the Review level.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::state (status_reasons) and ui::egui_app::issues_card.

use std::path::PathBuf;

use crate::egui_app::issues_card::rows::{self, Fix, IssueRow, Level};
use crate::state::{CommandKind, State};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn row_of(state: &State, area: &str) -> Option<IssueRow> {
    rows::collect(state).into_iter().find(|r| matches!(&r.fix, Fix::Dismiss(id) if id.area() == Some(area)))
}

fn bar_says_only_the_word(state: &State, word: &str, reason_part: &str) {
    assert!(state.status.starts_with(word), "{}", *state.status);
    assert!(state.status.contains("see Issues"), "{}", *state.status);
    assert!(!state.status.contains(reason_part), "the bar must not repeat the reason: {}", *state.status);
}

#[test]
fn a_failed_open_is_one_row_and_the_bar_says_the_word() {
    let mut state = State::new();
    let gone = PathBuf::from("no-such-folder-6300").join("gone.camproj");
    run(&mut state, CommandKind::OpenProjectFile(gone));
    bar_says_only_the_word(&state, "open failed", "no-such-folder-6300");
    let row = row_of(&state, "Open").expect("the reason is a row of the card");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.starts_with("Open: ") && row.cause.contains("no-such-folder-6300"), "{}", row.cause);
}

#[test]
fn a_failed_save_is_one_row_and_dismiss_removes_it() {
    let mut state = State::new();
    let bad = std::env::temp_dir().join("camcraft-6300-no-folder").join("a").join("out.camproj");
    run(&mut state, CommandKind::SaveProjectFile(bad));
    bar_says_only_the_word(&state, "save failed", "camcraft-6300-no-folder");
    let row = row_of(&state, "Save").expect("the reason is a row of the card");
    assert!(row.cause.contains("camcraft-6300-no-folder") || row.cause.starts_with("Save: "), "{}", row.cause);
    rows::collect(&state);
    crate::egui_app::issues_card::apply(&mut state, row.fix);
    assert!(row_of(&state, "Save").is_none(), "Dismiss removes the row");
}

#[test]
fn a_new_document_starts_without_the_old_failures() {
    let mut state = State::new();
    state.fail("Export", "stock export refused", "no stock");
    assert!(row_of(&state, "Export").is_some());
    run(&mut state, CommandKind::NewDocument);
    assert!(row_of(&state, "Export").is_none(), "the failures belong to the document that was open");
}

#[test]
fn a_failed_panel_setup_write_is_a_row() {
    let dir = std::env::temp_dir().join(format!("camcraft-6300-panel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make the test folder");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_panel_setups_from(blocker.join("setups.json"));
    state.remember_setup("Wide");
    bar_says_only_the_word(&state, "panel setup choice not written", "setups.json");
    let row = row_of(&state, "Panel setup").expect("the reason is a row of the card");
    assert_eq!(row.level, Level::Failed);
}

#[test]
fn the_warning_of_a_post_is_a_review_row_not_a_status_line() {
    let mut state = State::new();
    *state.status = String::from("posted 1 file(s) to out");
    state.warn_post("the stock was not judged");
    state.warn_post("the stock was not judged");
    assert_eq!(*state.status, "posted 1 file(s) to out - WARNING - see Issues");
    let row = row_of(&state, "Post warning").expect("the warning is a row of the card");
    assert_eq!(row.level, Level::Review);
    assert_eq!(row.cause.matches("the stock was not judged").count(), 1, "{}", row.cause);
}

#[test]
fn a_refused_drop_and_a_refused_command_line_open_are_rows() {
    let mut state = State::new();
    crate::launch_file::queue(&mut state, &["notes.txt".to_owned()], false);
    bar_says_only_the_word(&state, "open refused", "notes.txt");
    let row = row_of(&state, "Open").expect("the reason is a row of the card");
    assert!(row.cause.contains("notes.txt is not a model or project file"), "{}", row.cause);
}

#[test]
fn a_good_save_after_a_failed_one_removes_the_row() {
    let mut state = State::new();
    let bad = std::env::temp_dir().join("camcraft-6300-no-folder-2").join("a").join("out.camproj");
    run(&mut state, CommandKind::SaveProjectFile(bad));
    assert!(state.area_reason_off_bar("Save"));
    let good = std::env::temp_dir().join(format!("camcraft-6300-save-{}.camproj", std::process::id()));
    run(&mut state, CommandKind::SaveProjectFile(good.clone()));
    assert!(row_of(&state, "Save").is_none(), "{}", *state.status);
    // An opened project replaces the failed open of before.
    run(&mut state, CommandKind::OpenProjectFile(PathBuf::from("no-such-folder-6300/gone.camproj")));
    assert!(row_of(&state, "Open").is_some());
    run(&mut state, CommandKind::OpenProjectFile(good.clone()));
    assert!(row_of(&state, "Open").is_none(), "an opened project clears the failed open: {}", *state.status);
    let _ = std::fs::remove_file(&good);
}

#[test]
fn a_good_export_after_a_failed_one_removes_the_row() {
    let mut state = State::new();
    let bad = std::env::temp_dir().join("camcraft-6300-no-folder-3").join("a").join("sheet.txt");
    run(&mut state, CommandKind::SetupSheetFile(bad));
    assert!(state.area_reason_off_bar("Export"), "{}", *state.status);
    let good = std::env::temp_dir().join(format!("camcraft-6300-sheet-{}.txt", std::process::id()));
    run(&mut state, CommandKind::SetupSheetFile(good.clone()));
    assert!(row_of(&state, "Export").is_none(), "{}", *state.status);
    let _ = std::fs::remove_file(&good);
}

#[test]
fn a_new_document_keeps_the_reasons_of_the_window_and_the_user() {
    let mut state = State::new();
    state.fail("MCP server", "MCP server not started", "127.0.0.1:1: in use");
    state.fail("Panel setup", "panel setup not written", "disk full");
    state.fail("Open", "open failed", "gone");
    run(&mut state, CommandKind::NewDocument);
    assert!(row_of(&state, "MCP server").is_some(), "the window's reason stays");
    assert!(row_of(&state, "Panel setup").is_some(), "the user's reason stays");
    assert!(row_of(&state, "Open").is_none(), "the old document's reason goes");
}

#[test]
fn the_same_area_working_again_removes_its_row() {
    let mut state = State::new();
    state.fail("STEP import", "STEP facet budget refused", "too big");
    assert!(state.set_step_budget("100000").is_ok());
    assert!(row_of(&state, "STEP import").is_none());
    state.fail("Panel setup", "panel setup not written", "disk full");
    state.remember_setup("Wide");
    assert!(row_of(&state, "Panel setup").is_none(), "a write without a store has nothing to fail");
}

fn asset(rel: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(rel)).expect("a shipped asset")
}

fn pick(purpose: crate::file_pick::PickFor, name: &str, bytes: Vec<u8>) -> CommandKind {
    CommandKind::OpenPicked(crate::file_pick::PickedFile {
        purpose,
        owner: None,
        name: name.into(),
        bytes: Ok(bytes),
    })
}

/// Each area that has no pin of its own: a failure, then the same area
/// working again, and its row is gone (a table of the areas that a State
/// alone can reach: the others need a window).
#[test]
fn each_area_clears_its_row_when_it_works_again() {
    use crate::file_pick::PickFor;
    let mut state = State::new();
    // Machine file: a bad file, then a good one.
    run(&mut state, pick(PickFor::Machine, "bad-6300.mch", b"[]".to_vec()));
    assert!(state.area_reason_off_bar("Machine file"), "{}", *state.status);
    run(&mut state, pick(PickFor::Machine, "good-6300.mch", asset("machines/tormach-770mx.mch")));
    assert!(row_of(&state, "Machine file").is_none(), "Machine file: {}", *state.status);
    // Post file.
    run(&mut state, pick(PickFor::Post, "bad-6300.cps", b"throw 1;".to_vec()));
    assert!(state.area_reason_off_bar("Post file"), "{}", *state.status);
    run(&mut state, pick(PickFor::Post, "good-6300.cps", asset("posts/grbl.cps")));
    assert!(row_of(&state, "Post file").is_none(), "Post file: {}", *state.status);
    // Drop of setup files: a refused one, then a clean set.
    state.add_setup_files(vec![("bad2-6300.cps".into(), Ok(b"throw 1;".to_vec()))]);
    assert!(state.area_reason_off_bar("Drop"), "{}", *state.status);
    state.add_setup_files(vec![("good2-6300.cps".into(), Ok(asset("posts/grbl.cps")))]);
    assert!(row_of(&state, "Drop").is_none(), "Drop: {}", *state.status);
    // Delete: a model that is gone, then one that goes.
    state.fail("Delete", "delete failed", "no such entity");
    let cube = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/cube.stl");
    run(&mut state, CommandKind::ImportFile(cube));
    while state.import_in_progress() {
        state.drain_actions();
        std::thread::yield_now();
    }
    run(&mut state, CommandKind::Select(Some("cube".into())));
    run(&mut state, CommandKind::DeleteSelected);
    assert!(row_of(&state, "Delete").is_none(), "Delete: {}", *state.status);
}

#[test]
fn review_n5_post_warning_expires_on_document_edit() {
    let mut state = State::new();
    state.warn_post("old file warning");
    assert!(row_of(&state, "Post warning").is_some());
    state.doc_version += 1;
    assert!(row_of(&state, "Post warning").is_none());
}

#[test]
fn review_n5_post_warning_follows_the_shown_file() {
    use crate::state::PostView;
    let mut state = State::new();
    state.post_view = Some(PostView { path: PathBuf::from("first.nc"), program: String::new(), line_pos: Vec::new(), open: false, line: 0, blocks: Vec::new(), trace: false, not_judged: None });
    state.warn_post("first file warning");
    assert!(row_of(&state, "Post warning").is_some());
    state.post_view.as_mut().expect("file").path = PathBuf::from("second.nc");
    assert!(row_of(&state, "Post warning").is_none());
    state.clear_reason("Post warning");
    state.warn_post("second file warning");
    let row = row_of(&state, "Post warning").expect("current file warning");
    assert!(row.cause.contains("second file warning") && !row.cause.contains("first file warning"));
}
