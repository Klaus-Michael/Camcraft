//! The Machines pane's frame tests (issue #287): the View door opens it
//! beside the properties pane, it lists the shipped library, selecting a
//! machine shows its properties and its validation - a clean pass, or
//! each refusal by name - and none of it touches the command queue (the
//! pane is view state) except "Use for this setup" (#384), which queues
//! the undoable machine assignment and is disabled, with its reason
//! shown, for a refused machine.
//! Provenance: our own tests, specced from the issue and the
//! egui_kittest vendored sources; no HSMWorks material involved.
//!
//! Gate map (M4.4): covers ui::egui_app::machines_pane, ui::egui_app::layout, ui::state, app::machine::library, app::machine::validate, app::commands::load_machine, ui::state_setup_mount.

use super::super::machines_pane::{row_label, verdict, USE_FOR_SETUP};
use super::*;

#[path = "machines_pane/assign.rs"]
mod assign;
#[path = "machines_pane/marking_head.rs"]
mod marking_head;
#[path = "machines_pane/order.rs"]
mod order;
#[path = "machines_pane/reasons_6300.rs"]
mod reasons_6300;

fn blank_harness() -> Harness<'static, ShellUi> {
    harness_with_user_dir(None)
}

/// A blank shell whose Machines pane lists `dir` as the user machines
/// folder (`None`: no user folder) - never the tester's real one.
pub(super) fn harness_with_user_dir(dir: Option<std::path::PathBuf>) -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    sh.state.machines_pane.user_dir = Some(dir);
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, sh)
}

/// #5987: a sorted list can put a row below the pane's clip edge, where a
/// click lands on nothing: scroll the row into view, then click it.
pub(super) fn click_row(h: &mut Harness<'static, ShellUi>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(10);
    h.get_by_label(label).click();
}

pub(super) fn click(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    click_steps(h, at);
}

/// [`click`] for a shell that never settles (a window is open: its toast and
/// animation keep the repaint going, so `Harness::run` gives up). One event
/// per frame, fixed frames, no settle.
pub(super) fn click_steps(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    use egui::{Event, Modifiers, PointerButton};
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run_steps(2);
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(2);
}

/// Open the Machines window on its Library page the way the Browser's door
/// does (#6570: the dock tab is retired).
pub(super) fn open_machines(h: &mut Harness<'static, ShellUi>) {
    open_groups(h);
    let st = &mut h.state_mut().state;
    st.open_machines_window("");
    st.machines_pane.page = crate::egui_app::machines_window::Page::Library;
    h.run_steps(4);
}

/// Open every kind group of the list, so a test finds any machine's row.
pub(super) fn open_groups(h: &mut Harness<'static, ShellUi>) {
    let browse = &mut h.state_mut().state.machines_pane.browse;
    (0..super::super::machines_window::rows::GROUPS.len()).for_each(|slot| browse.set_open(slot, true));
}

pub(super) fn assert_no_commands(h: &Harness<'static, ShellUi>) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "the pane queued a command: {:?}", st.pending);
    assert!(st.history.is_empty(), "the pane landed in the history");
}

/// #6570: the dock's Machines tab is retired: the View door has no row for
/// it, and the window shows the whole shipped library, in order.
#[test]
fn the_machines_window_lists_the_shipped_library_and_the_dock_has_no_tab() {
    let mut h = blank_harness();
    h.run_steps(10);
    assert!(!h.state().dock.is_open(&Tab::Machines), "no tab by default");
    open_machines(&mut h);
    assert!(!h.state().dock.is_open(&Tab::Machines), "the window is no dock tab");
    assert!(h.state().state.machines_pane.window.is_some(), "the window opened");
    let names: Vec<String> = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read").iter().map(|e| e.name.clone()).collect();
    let want: Vec<String> = camcraft_app::posting::MACHINES.iter().map(|(n, _)| (*n).to_owned()).collect();
    assert_eq!(names, want);
    assert_no_commands(&h);
}

#[test]
fn selecting_a_shipped_machine_shows_its_sheet_and_a_clean_validation() {
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let lathe = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.iter().find(|e| e.name == "Lathe").cloned())
        .expect("the library lists the lathe");
    click_row(&mut h, &row_label(&lathe));
    h.run_steps(2);
    let sel = h.state().state.machines_pane.selected;
    let picked = h.state().state.machines_pane.list.as_ref().and_then(|l| sel.and_then(|i| l.get(i)));
    assert_eq!(picked.map(|e| e.name.as_str()), Some("Lathe"));
    h.get_by_label("Valid machine");
    for group in ["Axes", "Spindle"] {
        h.get_by_role_and_label(egui::accesskit::Role::DisclosureTriangle, group);
    }
    assert_no_commands(&h);
}

/// #786: the Spindle group states rigid tapping in words - the 770M's
/// "no" says what it does to a program.
#[test]
fn the_sheet_states_rigid_tapping_in_words() {
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let m = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.iter().find(|e| e.name == "Tormach 770M").cloned())
        .expect("the library lists the 770M");
    // #3233: the list can push the row past the pane's clip edge, where a
    // click lands on nothing. Scroll it into view first.
    assert!(h.query_by_label(&row_label(&m)).is_some(), "the pane shows the 770M row");
    h.get_by_label(&row_label(&m)).scroll_to_me();
    h.run_steps(10);
    click_row(&mut h, &row_label(&m));
    h.run_steps(2);
    h.get_by_label("Rigid tapping");
    h.get_by_label("no - tap cycles are refused");
    assert_no_commands(&h);
}

#[test]
fn a_refused_machine_file_shows_each_refusal_by_name() {
    let text = r#"{
      "general": { "model": "BACKWARDS MILL", "kind": "mill" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": 10.0, "max": 5.0 } },
        { "name": "Y", "type": "linear" }, { "name": "Z", "type": "linear" }
      ] } }
    }"#;
    let path = std::env::temp_dir().join(format!("camcraft_ui_machines_pane_{}.mch", std::process::id()));
    std::fs::write(&path, text).expect("write the fixture file");
    let mut h = blank_harness();
    // #4681: the reader now refuses the inverted travel by axis name, so the
    // document holds the same file with a proper travel. The pane re-reads
    // the bad text from the path and must still name the refusal.
    let refused = camcraft_app::machine::parse_mch(text).expect_err("the reader refuses the inverted travel");
    assert!(refused.contains("axis X"), "{refused}");
    let m = camcraft_app::machine::parse_mch(&text.replace("\"min\": 10.0, \"max\": 5.0", "\"min\": 0.0, \"max\": 5.0"))
        .expect("the same file with a proper travel parses");
    camcraft_app::testkit::machine(&h.state().state.world, &path.display().to_string(), Some(&m));
    h.run_steps(10);
    open_machines(&mut h);
    let bad = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.last().cloned())
        .expect("the document's file is listed last");
    // The pane cannot read a model from the refused text, so the row shows
    // the file name.
    assert_eq!(Some(bad.name.as_str()), path.file_name().and_then(|n| n.to_str()));
    let label = row_label(&bad);
    // The document's row is last, below the list's fold: scroll it in,
    // let the scroll settle, then press it with the real pointer.
    h.get_by_label(&label).scroll_to_me();
    h.run_steps(10);
    let at = h.get_by_label(&label).rect().center();
    click(&mut h, at);
    assert_eq!(verdict(&bad), "Validation: 1 refusal");
    h.get_by_label("Validation: 1 refusal");
    // #6300: the pane says only "See Issues"; the refusal is an Issues row.
    assert_eq!(h.query_all_by_label_contains("X travel: min 10 must be below max 5").count(), 0);
    h.get_by_label("See Issues");
    let rows = super::super::issues_card::rows::collect(&h.state().state);
    assert!(rows.iter().any(|r| r.cause.contains("X travel: min 10 must be below max 5")), "{rows:?}");
    assert_no_commands(&h);
    let _ = std::fs::remove_file(&path);
}

fn ctrl_z(h: &mut Harness<'static, ShellUi>) {
    h.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(2);
}

fn button_disabled(h: &Harness<'static, ShellUi>) -> bool {
    use egui_kittest::kittest::NodeT;
    h.get_by_label(USE_FOR_SETUP).accesskit_node().is_disabled()
}

#[test]
fn use_for_this_setup_assigns_the_selected_machine_and_undo_restores_it() {
    let mut h = blank_harness();
    h.run_steps(10);
    let before = camcraft_app::machine::of(&h.state().state.world);
    let lathe_path = camcraft_app::posting::builtin_path("Lathe");
    assert_ne!(before.0, lathe_path, "the fixture must start on another machine");
    open_machines(&mut h);
    let lathe = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.iter().find(|e| e.name == "Lathe").cloned())
        .expect("the library lists the lathe");
    click_row(&mut h, &row_label(&lathe));
    h.run_steps(2);
    assert!(!button_disabled(&h), "a valid, unmounted machine can be assigned");
    h.get_by_label(USE_FOR_SETUP).click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "the queued command was drained: {:?}", st.pending);
    assert_eq!(camcraft_app::machine::of(&st.world).0, lathe_path, "status: {}", st.status);
    assert_eq!(camcraft_app::machine::kind_of(&st.world), camcraft_app::machine::Kind::Lathe);
    assert!(!st.history.is_empty(), "the assignment is in the history");
    // Now it is the setup's machine: the button says so and stays shut.
    assert!(button_disabled(&h), "the mounted machine cannot be assigned again");
    h.get_by_label("Cannot assign: it is already this setup's machine");
    // Ctrl+Z puts the previous machine back exactly.
    ctrl_z(&mut h);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before, "undo restores the machine");
}

#[test]
fn a_refused_machine_cannot_be_assigned_and_names_why() {
    let text = r#"{
      "general": { "model": "BACKWARDS MILL", "kind": "mill" },
      "kinematics": { "default": { "units": { "length": "mm" }, "parts": [
        { "name": "X", "type": "linear", "travel": { "min": 10.0, "max": 5.0 } },
        { "name": "Y", "type": "linear" }, { "name": "Z", "type": "linear" }
      ] } }
    }"#;
    let path = std::env::temp_dir().join(format!("camcraft_ui_machines_assign_{}.mch", std::process::id()));
    std::fs::write(&path, text).expect("write the fixture file");
    let mut h = blank_harness();
    h.run_steps(10);
    let before = camcraft_app::machine::of(&h.state().state.world);
    open_machines(&mut h);
    // The refused file is in the catalogue but NOT mounted, so the only
    // thing keeping the button shut is its validation.
    let bad = camcraft_app::machine::library::MachineEntry::from_file(&path);
    assert!(!bad.is_valid());
    {
        let p = &mut h.state_mut().state.machines_pane;
        let list = p.list.as_mut().expect("the catalogue was read");
        std::sync::Arc::make_mut(list).push(bad.clone());
        p.selected = Some(list.len() - 1);
    }
    h.run_steps(2);
    assert!(button_disabled(&h), "a refused machine's button is disabled");
    h.get_by_label("Cannot assign - fails validation");
    // Pressing the disabled button does nothing.
    let at = h.get_by_label(USE_FOR_SETUP).rect().center();
    click(&mut h, at);
    assert_no_commands(&h);
    assert_eq!(camcraft_app::machine::of(&h.state().state.world), before);
    // Even queued directly, the command door refuses it by name.
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::UseCatalogueMachine(bad.source.clone()));
    h.run_steps(2);
    let st = &h.state().state;
    assert!(st.history.is_empty(), "a refused machine never lands in the history");
    assert!(st.status.contains("X travel: min 10 must be below max 5"), "status: {}", st.status);
    assert_eq!(camcraft_app::machine::of(&st.world), before);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn use_for_this_setup_replaces_an_own_machine_and_leaves_the_document_alone() {
    let mut h = blank_harness();
    h.run_steps(10);
    {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.run_steps(2);
    let s = camcraft_app::setup::active(&h.state().state.world).expect("a setup is active");
    h.state_mut().state.pending.push_back(CommandKind::SetupOwnMachine { setup: s.clone(), own: true });
    h.run_steps(2);
    let world = &h.state().state.world;
    assert!(camcraft_app::setup_mount::own_machine(world, Some(&s)).is_some(), "the setup owns its machine");
    let doc_before = camcraft_app::machine::document_of(world);
    let own_before = camcraft_app::machine::of(world);
    let lathe_path = camcraft_app::posting::builtin_path("Lathe");
    assert_ne!(own_before.0, lathe_path);
    open_machines(&mut h);
    let lathe = h
        .state()
        .state
        .machines_pane
        .list
        .as_ref()
        .and_then(|l| l.iter().find(|e| e.name == "Lathe").cloned())
        .expect("the library lists the lathe");
    click_row(&mut h, &row_label(&lathe));
    h.run_steps(2);
    h.get_by_label(&format!("Use for {s}")).click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(camcraft_app::machine::of(&st.world).0, lathe_path, "status: {}", st.status);
    let own = camcraft_app::setup_mount::own_machine(&st.world, Some(&s)).map(|d| d.path);
    assert_eq!(own.as_deref(), Some(lathe_path.as_str()), "the setup's own machine took the pick");
    assert_eq!(camcraft_app::machine::document_of(&st.world), doc_before, "the document's machine is untouched");
    ctrl_z(&mut h);
    let world = &h.state().state.world;
    assert_eq!(camcraft_app::machine::of(world), own_before, "undo restores the setup's machine");
    assert_eq!(camcraft_app::machine::document_of(world), doc_before);
}

/// #1119: the Machines pane's kind filter combo carries an accessible name.
#[test]
fn the_machines_pane_names_every_input() {
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
    assert!(seen >= 1, "only {seen} inputs found in the machines pane");
    assert!(bad.is_empty(), "unnamed inputs in machines pane: {bad:?}");
}

/// #6570: every kind that the library holds has a group, which names it and
/// folds exactly its own rows.
#[test]
fn every_machine_kind_has_a_group_that_folds_its_rows() {
    use super::super::machines_window::rows::GROUPS;
    use egui::accesskit::Role;
    let mut h = blank_harness();
    h.run_steps(10);
    open_machines(&mut h);
    let list = h.state().state.machines_pane.list.clone().expect("the catalogue was read");
    for (kind, label) in GROUPS.into_iter().filter(|(k, _)| list.iter().any(|e| e.kind == *k)) {
        for open in [false, true] {
            h.get_by_role_and_label(Role::DisclosureTriangle, label).scroll_to_me();
            h.run_steps(10);
            let at = h.get_by_role_and_label(Role::DisclosureTriangle, label).rect().center();
            click(&mut h, at);
            for e in list.iter() {
                assert_eq!(h.query_by_label(&row_label(e)).is_some(), open || e.kind != kind, "{} with {label} open: {open}", e.name);
            }
        }
    }
    assert_no_commands(&h);
}
