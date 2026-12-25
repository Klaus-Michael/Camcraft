//! #2339: save a panel setup, change the arrangement, load the saved one
//! back - and get it back after a restart too. The structural suite pins
//! the round trip as behaviour: which panels are open, where each is
//! attached (a split or a float), its leaf size, its tab order, its active
//! tab and its collapsed state. A corrupt or older file loads the default
//! layout with a diagnostic, never a crash.
//! Gate map: covers ui::egui_app::workspace (setups), ui::state
//! (state_setups) and camcraft_app::prefs (the setups file).
//! #5228: the tests build and read arrangements through the workspace seam.
//! Provenance: our own tests, specced from the workspace seam and
//! the egui_kittest vendored sources; no HSMWorks material involved.

use camcraft_app::prefs::{self, PanelSetups, SavedSetup};

use super::*;
use crate::state::PanelSetupAsk;

/// A store file of its own, so two runs of the suite never share one.
fn store(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-setups-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a temp folder for the setups");
    dir.join(prefs::SETUPS_FILE_NAME)
}

fn harness_with_store(path: std::path::PathBuf) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state.load_panel_setups_from(path);
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, sh)
}

/// Each panel as the user sees it (`workspace::PaneSnapshot`): its tab,
/// its surface, its card's side, column, place and size, its active state
/// and its folded state. #5229: read from the engine's placement, so an
/// arrangement compares before it ever drew.
fn leaves(dock: &Workspace) -> Vec<workspace::PaneSnapshot> {
    dock.arrangement()
}

/// The rect of each floating card, in section order.
fn floats(dock: &Workspace) -> Vec<egui::Rect> {
    dock.floats()
}

/// What the tests compare: the panels and the floats.
type Snap = (Vec<workspace::PaneSnapshot>, Vec<egui::Rect>);

fn snap(dock: &Workspace) -> Snap {
    (leaves(dock), floats(dock))
}

/// Rect equality that allows a point of rounding.
fn same_rect(a: egui::Rect, b: egui::Rect) -> bool {
    if a == b {
        return true;
    }
    (a.min - b.min).length() < 1.0 && (a.max - b.max).length() < 1.0
}

fn assert_same(got: &Workspace, want: &Snap) {
    let (a, fa) = snap(got);
    let (b, fb) = want;
    assert_eq!(a.len(), b.len(), "panel count: {a:?} vs {b:?}");
    for (x, y) in a.iter().zip(b) {
        assert_eq!(
            (x.tab, x.surface, x.zone, x.slot, x.active, x.folded),
            (y.tab, y.surface, y.zone, y.slot, y.active, y.folded),
            "same panel, place and state"
        );
        assert!((x.width - y.width).abs() < 1.0, "{} back at its saved width: {} vs {}", x.tab, x.width, y.width);
        assert!((x.weight - y.weight).abs() < 0.01, "{} back at its saved share: {} vs {}", x.tab, x.weight, y.weight);
        assert!(same_rect(x.float, y.float), "{} back at its float rect: {:?} vs {:?}", x.tab, x.float, y.float);
    }
    assert_eq!(fa.len(), fb.len(), "floating cards: {fa:?} vs {fb:?}");
    for (x, y) in fa.iter().zip(fb) {
        assert!(same_rect(*x, *y), "the floating card back at its saved rect: {x:?} vs {y:?}");
    }
}

/// An arrangement unlike the default: a second tab behind Properties and
/// Debug info floating at a
/// rect of its own (#3892: the old Tool library tab is dropped on load).
fn arrange(dock: &mut Workspace) {
    dock.add_tab_beside(&Tab::Properties, Tab::AiChat);
    dock.activate(&Tab::Properties);
    if !dock.is_open(&Tab::DebugInfo) {
        let at = egui::Rect::from_min_size(egui::pos2(700.0, 120.0), egui::vec2(260.0, 220.0));
        dock.float(Tab::DebugInfo, Some(at));
    }
}

/// The whole done-means of #2339, through the window's own buttons: save
/// the arrangement, reset the dock, load the saved one back.
#[test]
fn save_then_load_restores_the_panel_setup() {
    let path = store("round-trip");
    let mut h = harness_with_store(path.clone());
    h.run();
    arrange(&mut h.state_mut().dock);
    h.run_steps(2);
    let saved = snap(&h.state().dock);
    // The window opens from the View door, the way the user opens it.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Panels")
        .click();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::MenuItem, "Panel setups...")
        .click();
    h.run_steps(2);
    assert!(
        h.state().state.panel_setups_open,
        "the door opens the window"
    );
    h.state_mut().state.setup_name_draft = String::from("Bench");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Save current setup")
        .click();
    h.run_steps(2);
    let (stored, note) = prefs::load_setups(&path);
    assert!(note.is_none(), "a saved file reads clean: {note:?}");
    assert_eq!(
        stored.last.as_deref(),
        Some("Bench"),
        "the saved setup is remembered"
    );
    assert!(stored.find("Bench").is_some(), "the setup is in the file");
    // Change the arrangement the way the View door does.
    h.state_mut().dock.apply(crate::state::LayoutRequest::Reset);
    h.run_steps(2);
    assert_ne!(
        leaves(&h.state().dock).len(),
        saved.0.len(),
        "the reset really moved the dock"
    );
    // Load the saved one back from the window's row.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Load")
        .click();
    h.run_steps(2);
    assert_same(&h.state().dock, &saved);
    assert_eq!(h.state().state.status, "panel setup 'Bench' loaded");
    // View state only: nothing queued, nothing on the history.
    assert!(
        h.state().state.pending.is_empty(),
        "a setup load queued a command"
    );
    assert!(
        h.state().state.history.is_empty(),
        "a setup load landed in the history"
    );
}

/// The same setup comes back at the next start: a fresh State reads the
/// file and its dock starts as the arrangement, with auto-load on.
#[test]
fn the_saved_setup_starts_the_next_run() {
    let path = store("restart");
    let mut h = harness_with_store(path.clone());
    h.run();
    arrange(&mut h.state_mut().dock);
    h.run_steps(2);
    let saved = snap(&h.state().dock);
    h.state_mut().state.setup_name_draft = String::from("Bench");
    h.state_mut().state.panel_setup_ask = Some(PanelSetupAsk::Save(String::from("Bench")));
    h.run_steps(2);
    // The restart: a new State, the same file, the shell's start dock.
    let mut restarted = State::new();
    restarted.load_panel_setups_from(path);
    let dock = Workspace::start(&mut restarted);
    assert_same(&dock, &saved);
    assert!(
        !restarted.status.contains("panel setup"),
        "a good file starts without a diagnostic: {}",
        restarted.status
    );
    // The window's list shows the setup after the restart.
    let mut h2 = harness_with_store(
        restarted
            .panel_setups_path()
            .expect("a store")
            .to_path_buf(),
    );
    h2.state_mut().state.panel_setups_open = true;
    h2.run_steps(2);
    assert!(
        h2.query_by_label_contains("Bench").is_some(),
        "the saved setup is listed"
    );
    assert!(
        h2.query_by_label("Open with the panels as they were at the last close")
            .is_some()
    );
    assert!(h2.query_by_label("Reset to default").is_some());
}

/// Auto-load off: the next start takes the default layout, the file stays.
#[test]
fn auto_load_off_starts_with_the_default_layout() {
    let path = store("auto-off");
    let mut h = harness_with_store(path.clone());
    h.run();
    arrange(&mut h.state_mut().dock);
    h.run_steps(2);
    h.state_mut().state.panel_setup_ask = Some(PanelSetupAsk::Save(String::from("Bench")));
    h.run_steps(2);
    h.state_mut().state.panel_setups_open = true;
    h.run_steps(2);
    h.get_by_label("Open with the panels as they were at the last close")
        .click();
    h.run_steps(2);
    let (stored, _) = prefs::load_setups(&path);
    assert!(!stored.auto_load, "the choice is written at once");
    assert!(stored.find("Bench").is_some(), "the setup is still saved");
    let mut restarted = State::new();
    restarted.load_panel_setups_from(path);
    let dock = Workspace::start(&mut restarted);
    assert_same(&dock, &snap(&Workspace::default_layout()));
}

/// A saved arrangement this build cannot read loads the default layout and
/// says why - at the load and at the start alike.
#[test]
fn a_corrupt_setup_loads_the_default_layout_with_a_diagnostic() {
    let path = store("corrupt");
    let broken = PanelSetups {
        auto_load: true,
        last: Some(String::from("Old")),
        setups: vec![SavedSetup {
            name: String::from("Old"),
            dock: serde_json::json!({ "format": "a dock of another build" }),
        }],
        at_close: None,
    };
    prefs::save_setups(&path, &broken).expect("the broken file lands on disk");
    let mut state = State::new();
    state.load_panel_setups_from(path.clone());
    assert!(
        !state.status.contains("panel setup"),
        "a store that only holds a bad dock loads quiet: {}",
        state.status
    );
    let mut dock = Workspace::default_layout();
    dock.apply(crate::state::LayoutRequest::Toggle(crate::state::Panel::Browser),
    );
    state.panel_setup_ask = Some(PanelSetupAsk::Load(String::from("Old")));
    dock.settle(&mut state);
    assert_same(&dock, &snap(&Workspace::default_layout()));
    assert!(
        state.status.contains("not loaded"),
        "the refusal is named: {}",
        state.status
    );
    // The start takes the same road.
    let mut restarted = State::new();
    restarted.load_panel_setups_from(path);
    let started = Workspace::start(&mut restarted);
    assert_same(&started, &snap(&Workspace::default_layout()));
    assert!(
        restarted.status.contains("not restored"),
        "the start says why: {}",
        restarted.status
    );
}

/// A file of an older or unknown format is an empty store, named on the
/// status line, and the dock starts as the default.
#[test]
fn an_older_setups_file_starts_the_default_layout() {
    let path = store("old-format");
    std::fs::write(
        &path,
        r#"{ "format": "camcraft-panel-setups/0", "setups": [] }"#,
    )
    .expect("an older file lands on disk");
    let mut state = State::new();
    state.load_panel_setups_from(path);
    assert!(
        state.panel_setups.setups.is_empty(),
        "no setup is read from a foreign format"
    );
    assert!(
        state.reason_only_in_card("not camcraft-panel-setups/1"),
        "the format is named: {}",
        state.issues_view.reasons.text()
    );
    let dock = Workspace::start(&mut state);
    assert_same(&dock, &snap(&Workspace::default_layout()));
}

/// A setup saved in a floating window where the viewport is illegal is
/// refused too: only an arrangement that obeys the permanence law loads.
/// #5229: the view can no longer float at all, so the arrangement is a
/// real setup of an older build (the old dock's form) that holds one.
#[test]
fn a_viewport_in_a_float_is_refused() {
    let path = store("float-viewport");
    let saved = PanelSetups {
        auto_load: true,
        last: Some(String::from("Float")),
        setups: vec![SavedSetup { name: String::from("Float"), dock: workspace::old_setup("viewport_floating_bad") }],
        at_close: None,
    };
    prefs::save_setups(&path, &saved).expect("the file lands on disk");
    let mut state = State::new();
    state.load_panel_setups_from(path);
    let started = Workspace::start(&mut state);
    assert_same(&started, &snap(&Workspace::default_layout()));
    assert!(
        state.status.contains("floating window"),
        "the law is named: {}",
        state.status
    );
}

/// #3892: the tool library left the dock for its own window. A setup saved
/// with the old "Tool library" tab (beside Properties and in a float) still
/// loads; the retired tab, and the float that held only it, are dropped.
/// #5229: such a setup is an older build's (the old dock's form, a real one
/// with a float added that holds only the old tab).
#[test]
fn a_saved_setup_with_the_old_tool_library_tab_still_loads() {
    let path = store("old-tools-tab");
    let mut old = workspace::old_setup("old_build_with_tools_tab");
    let mut float = workspace::old_setup("machines_floating")["surfaces"][1].clone();
    float["Window"][0]["nodes"][0]["Leaf"]["tabs"] = serde_json::json!(["Tools"]);
    old["surfaces"].as_array_mut().expect("surfaces").push(float);
    let setup = SavedSetup { name: String::from("Old"), dock: old };
    let saved = PanelSetups { auto_load: true, last: Some(String::from("Old")), setups: vec![setup], at_close: None };
    prefs::save_setups(&path, &saved).expect("the file lands on disk");
    let mut state = State::new();
    state.load_panel_setups_from(path);
    let started = Workspace::start(&mut state);
    assert!(!started.is_open(&Tab::Tools), "the retired tab is dropped on load");
    assert!(floats(&started).is_empty(), "the float that held only the old tab goes too");
    assert!(started.is_open(&Tab::Properties), "the saved setup loaded: {}", state.status);
    assert!(!state.status.contains("panel setup"), "no refusal: {}", state.status);
}

/// #6570: the Machines tab is a window now. A setup of this build's form
/// that still holds the tab loads without it, and the rest stays.
#[test]
fn a_saved_setup_with_the_retired_machines_tab_loads_without_it() {
    let mut state = State::new();
    state.load_panel_setups_from(store("retired-machines"));
    let mut dock = Workspace::default_layout();
    dock.add_tab_beside(&Tab::Properties, Tab::Machines);
    assert!(dock.is_open(&Tab::Machines), "the tab is in the layout to save");
    state.panel_setup_ask = Some(PanelSetupAsk::Save(String::from("Mach")));
    dock.settle(&mut state);
    assert_eq!(state.status, "panel setup 'Mach' saved");
    let mut back = Workspace::default_layout();
    state.panel_setup_ask = Some(PanelSetupAsk::Load(String::from("Mach")));
    back.settle(&mut state);
    assert_eq!(state.status, "panel setup 'Mach' loaded");
    assert!(!back.is_open(&Tab::Machines), "the retired tab is dropped on load");
    assert!(back.is_open(&Tab::Properties) && back.is_open(&Tab::Browser), "the rest stays");
}

/// #5229: an older build's setup loads through the converter, and the
/// saved file is never rewritten by the load: it stays as the older build
/// wrote it (a read-only fallback for that build).
#[test]
fn an_old_setup_loads_and_its_file_stays_as_it_was() {
    let path = store("old-form");
    let saved = PanelSetups {
        auto_load: true,
        last: Some(String::from("Old")),
        setups: vec![SavedSetup { name: String::from("Old"), dock: workspace::old_setup("machines_beside_properties") }],
        at_close: None,
    };
    prefs::save_setups(&path, &saved).expect("the file lands on disk");
    let before = std::fs::read(&path).expect("the file");
    let mut state = State::new();
    state.load_panel_setups_from(path.clone());
    let started = Workspace::start(&mut state);
    // #6570: the retired Machines tab is dropped; its old neighbours stay.
    assert!(!started.is_open(&Tab::Machines), "the retired tab is dropped: {}", state.status);
    assert!(started.same_pane(&Tab::Properties, &Tab::AiChat), "the old tab group: {}", state.status);
    let mut dock = Workspace::default_layout();
    state.panel_setup_ask = Some(PanelSetupAsk::Load(String::from("Old")));
    dock.settle(&mut state);
    assert_eq!(state.status, "panel setup 'Old' loaded");
    assert!(dock.same_pane(&Tab::Properties, &Tab::AiChat), "loaded, not the default");
    assert_eq!(std::fs::read(&path).expect("the file"), before, "the load leaves the file as it was");
}
