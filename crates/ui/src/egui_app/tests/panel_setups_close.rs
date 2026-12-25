//! #7841: a pane moved by hand stays where the user put it after a
//! restart, with no named panel setup. The window keeps the arrangement
//! it closes with in the per-user panel-setups file
//! (`workspace::keep_at_close`, called by the native shell's shutdown),
//! and the next start opens with it while auto-load is on. It wins over
//! the last named setup; one that does not read back is named on the
//! status line and the named setup, or else the default, stands.
//! Gate map: covers ui::egui_app::workspace (setups), ui::state
//! (state_setups) and camcraft_app::prefs (the setups file).
//! Provenance: our own tests, specced from issue #7841 and the workspace
//! seam; no HSMWorks material involved.

use camcraft_app::prefs::{self, PanelSetups};

use super::*;
use crate::state::LayoutRequest;

/// A store file of its own, so two runs of the suite never share one.
fn store(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-at-close-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp folder for the setups");
    dir.join(prefs::SETUPS_FILE_NAME)
}

/// A State that reads and writes `path`, and the dock it starts with.
fn start(path: &std::path::Path) -> (State, Workspace) {
    let mut state = State::new();
    state.load_panel_setups_from(path.to_path_buf());
    let dock = Workspace::start(&mut state);
    (state, dock)
}

/// Each open pane: its title, its side, its column and card rank.
fn places(dock: &Workspace) -> Vec<(&'static str, &'static str, (usize, usize))> {
    dock.arrangement().into_iter().map(|p| (p.tab, p.zone, p.slot)).collect()
}

fn side_of(dock: &Workspace, tab: &Tab) -> &'static str {
    let title = tab.title();
    dock.arrangement().into_iter().find(|p| p.tab == title).map_or("closed", |p| p.zone)
}

/// The report's move: Properties out of its right column, into a card
/// below the Browser on the left.
fn properties_to_the_left(dock: &mut Workspace) {
    dock.close(&Tab::Properties);
    dock.split_pane(&Tab::Browser, workspace::Side::Below, 0.5, Tab::Properties);
    assert_eq!(side_of(dock, &Tab::Properties), "left", "the move itself");
}

/// The report, end to end: move Properties to the left, close the window,
/// start again - Properties is still on the left, under the Browser.
#[test]
fn a_pane_moved_by_hand_is_where_the_user_left_it_after_a_restart() {
    let path = store("moved");
    let (mut state, mut dock) = start(&path);
    assert_eq!(side_of(&dock, &Tab::Properties), "right", "the default puts Properties on the right");
    properties_to_the_left(&mut dock);
    let moved = places(&dock);
    workspace::keep_at_close(&mut state, &dock);
    let (stored, note) = prefs::load_setups(&path);
    assert_eq!(note, None, "the file reads back clean");
    assert!(stored.at_close.is_some(), "the close wrote the arrangement to the file");
    assert!(stored.setups.is_empty(), "no named setup was made for it");
    let (restarted, dock) = start(&path);
    assert_eq!(places(&dock), moved, "the panes open where the window closed");
    assert_eq!(side_of(&dock, &Tab::Properties), "left");
    assert!(!restarted.status.contains("panel"), "a good file starts quiet: {}", restarted.status);
}

/// The arrangement at close is newer than the last named setup, so it wins.
#[test]
fn the_arrangement_at_close_wins_over_the_last_named_setup() {
    let path = store("over-named");
    let (mut state, dock) = start(&path);
    workspace::keep_at_close(&mut state, &dock);
    let default_dock = state.panel_setups.at_close.clone().expect("kept");
    state.save_panel_setup("Bench", default_dock).expect("saved");
    let mut dock = dock;
    properties_to_the_left(&mut dock);
    workspace::keep_at_close(&mut state, &dock);
    let (_, dock) = start(&path);
    assert_eq!(side_of(&dock, &Tab::Properties), "left", "the close, not 'Bench'");
}

/// Auto-load off still starts with the default layout. A close with it
/// off still writes the arrangement, so turning it on again opens with
/// that close; the toggle's status line says what the next start does.
#[test]
fn auto_load_off_starts_with_the_default_after_a_close() {
    let path = store("auto-off");
    let (mut state, mut dock) = start(&path);
    state.set_setup_auto_load(false);
    assert_eq!(state.status, "panel setups: the default layout loads at the next start");
    properties_to_the_left(&mut dock);
    workspace::keep_at_close(&mut state, &dock);
    let (mut restarted, dock) = start(&path);
    assert_eq!(places(&dock), places(&Workspace::default_layout()));
    restarted.set_setup_auto_load(true);
    assert_eq!(restarted.status, "panel setups: the panels open as they were at the last close");
    let (_, dock) = start(&path);
    assert_eq!(side_of(&dock, &Tab::Properties), "left", "on again: the close made while it was off");
}

/// A setups file this build does not read clean is never rewritten by a
/// close: one of another format, and one with an entry that the load drops
/// with a note, are byte for byte what they were.
#[test]
fn a_close_leaves_a_file_it_could_not_read_as_it_was() {
    let other = r#"{"format":"camcraft-panel-setups-99","setups":[{"name":"Bench","dock":{"a":1}}]}"#;
    let dropped = format!(r#"{{"format":"{}","setups":[{{"name":"Bench","dock":{{"a":1}}}},{{"name":"","dock":{{"a":2}}}}]}}"#, prefs::SETUPS_FORMAT);
    for (tag, text) in [("other-format", other.to_owned()), ("dropped-entry", dropped)] {
        let path = store(tag);
        std::fs::write(&path, &text).expect("the file lands");
        let (mut state, mut dock) = start(&path);
        properties_to_the_left(&mut dock);
        workspace::keep_at_close(&mut state, &dock);
        let after = std::fs::read_to_string(&path).expect("the file is still there");
        assert_eq!(after, text, "{tag}: the close left the file as it was");
    }
}

/// Reset to default, then close: the next start is the default layout.
#[test]
fn a_reset_before_the_close_starts_with_the_default() {
    let path = store("reset");
    let (mut state, mut dock) = start(&path);
    properties_to_the_left(&mut dock);
    dock.apply(LayoutRequest::Reset);
    workspace::keep_at_close(&mut state, &dock);
    let (_, dock) = start(&path);
    assert_eq!(places(&dock), places(&Workspace::default_layout()));
}

/// An arrangement at close that does not read back is named on the status
/// line, and the last named setup stands.
#[test]
fn a_broken_close_arrangement_falls_back_to_the_named_setup() {
    let path = store("broken-named");
    let (mut state, mut dock) = start(&path);
    properties_to_the_left(&mut dock);
    workspace::keep_at_close(&mut state, &dock);
    let left = state.panel_setups.at_close.clone().expect("kept");
    state.save_panel_setup("Bench", left).expect("saved");
    state.remember_at_close(serde_json::json!({ "format": "a dock of another build" }));
    let (restarted, dock) = start(&path);
    assert_eq!(side_of(&dock, &Tab::Properties), "left", "'Bench' stands");
    assert!(restarted.status.contains("the panels of the last close not restored"), "{}", restarted.status);
    assert!(restarted.status.ends_with("panel setup 'Bench' is in use"), "{}", restarted.status);
}

/// With no named setup to fall back to, the default stands, and the line
/// says so.
#[test]
fn a_broken_close_arrangement_alone_starts_with_the_default() {
    let path = store("broken-alone");
    let (mut state, _) = start(&path);
    state.remember_at_close(serde_json::json!({ "format": "a dock of another build" }));
    let (restarted, dock) = start(&path);
    assert_eq!(places(&dock), places(&Workspace::default_layout()));
    assert!(restarted.status.contains("the panels of the last close not restored"), "{}", restarted.status);
    assert!(restarted.status.ends_with("the default layout is in use"), "{}", restarted.status);
}

/// The file form: the arrangement round-trips, a file without one reads as
/// none, and one that is not a dock object is dropped with a note.
#[test]
fn the_setups_file_keeps_the_arrangement_at_close() {
    let kept = PanelSetups { at_close: Some(serde_json::json!({ "a": 1 })), ..PanelSetups::default() };
    let (back, notes) = PanelSetups::from_json(&kept.to_json()).expect("reads");
    assert_eq!((back, notes), (kept, Vec::new()));
    let none = PanelSetups::default();
    assert!(!none.to_json().contains("atClose"), "nothing written when there is none");
    let text = format!(r#"{{"format":"{}","atClose":[1,2]}}"#, prefs::SETUPS_FORMAT);
    let (read, notes) = PanelSetups::from_json(&text).expect("reads");
    assert_eq!(read.at_close, None);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("last close"), "{notes:?}");
}

/// Two windows (#7841 review): a close changes only `at_close`. A named
/// setup that window B saved stays when window A, started before it,
/// closes later.
#[test]
fn a_close_keeps_a_setup_that_a_second_window_saved() {
    let path = store("two-windows-setup");
    let (mut a, mut dock_a) = start(&path);
    let (mut b, dock_b) = start(&path);
    b.save_panel_setup("Bench", serde_json::json!({ "a": 1 })).expect("saved");
    workspace::keep_at_close(&mut b, &dock_b);
    properties_to_the_left(&mut dock_a);
    workspace::keep_at_close(&mut a, &dock_a);
    let (stored, note) = prefs::load_setups(&path);
    assert_eq!(note, None);
    assert!(stored.find("Bench").is_some(), "'Bench' stays after the second close");
    assert_eq!(stored.at_close, a.panel_setups.at_close, "the last close's arrangement is the one kept");
}

/// Auto-load turned off by window B stays off when window A closes.
#[test]
fn a_close_keeps_auto_load_that_a_second_window_turned_off() {
    let path = store("two-windows-auto");
    let (mut a, dock_a) = start(&path);
    let (mut b, dock_b) = start(&path);
    b.set_setup_auto_load(false);
    workspace::keep_at_close(&mut b, &dock_b);
    workspace::keep_at_close(&mut a, &dock_a);
    let (stored, note) = prefs::load_setups(&path);
    assert_eq!(note, None);
    assert!(!stored.auto_load, "auto-load stays off");
}

/// Both the arrangement at close and the last named setup fail to read
/// back: the status line names both.
#[test]
fn both_broken_names_both_on_the_status_line() {
    let path = store("both-broken");
    let (mut state, _) = start(&path);
    state.save_panel_setup("Bench", serde_json::json!({ "format": "a dock of another build" })).expect("saved");
    state.remember_setup("Bench");
    state.remember_at_close(serde_json::json!({ "format": "a dock of another build" }));
    let (restarted, dock) = start(&path);
    assert_eq!(places(&dock), places(&Workspace::default_layout()));
    assert!(restarted.status.contains("the panels of the last close not restored"), "{}", restarted.status);
    assert!(restarted.status.contains("panel setup 'Bench' not restored"), "{}", restarted.status);
}
