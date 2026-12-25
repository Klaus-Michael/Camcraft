//! #8935: a number that is typed for one operation, setup, fixture or
//! machine never lands in the one that takes the page without a press; it
//! is said when it is left behind.
//! Gate map: covers ui::egui_app::fields, ui::egui_app::pages, ui::egui_app::fixtures_page,
//! ui::egui_app::setup_pages, ui::egui_app::machine_editor, ui::egui_app::machines_window,
//! ui::egui_app::operation_graph.
//! Provenance: our own structural tests over the AccessKit tree and the
//! document; no HSMWorks material involved.

use camcraft_app::commands::CreateOperation;
use camcraft_app::operation::{OpType, SrcRef, seed_params};
use camcraft_app::setup;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use super::super::*;
use crate::state::{CommandKind, FixtureUi, SetupPage, UiTarget};

#[path = "number_owner_guard.rs"]
mod guards;

type H = Harness<'static, ShellUi>;
type Go = fn(&mut H);
const TYPED: &str = "43.5";
const LEFT: &str = "the number that was typed there was not applied";

fn shell(ui: ShellUi) -> H {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1400.0)).build_ui_state(super::super::frame, ui);
    h.run_steps(2);
    h
}

fn command(h: &mut H, c: CommandKind) {
    h.state_mut().state.pending.push_back(c);
    h.run_steps(1);
}

fn target(h: &mut H, t: UiTarget) {
    crate::actions::target(&mut h.state_mut().state, t);
    h.run_steps(4);
}

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

/// The number fields in the Properties pane, or in the whole frame when a
/// window has them: place, name and text.
fn fields(h: &H, window: bool) -> Vec<(egui::Rect, String, String)> {
    let area = if window { None } else { h.state().dock.body_of(&Tab::Properties) };
    h.query_all_by_role(Role::SpinButton)
        .chain(h.query_all_by_role(Role::TextInput))
        .filter(|n| area.is_none_or(|a| a.contains(n.rect().center())))
        .map(|n| {
            let node = n.accesskit_node();
            (n.rect(), node.label().unwrap_or_default().to_owned(), node.value().unwrap_or_default().to_owned())
        })
        .collect()
}

fn press(h: &mut H, at: egui::Pos2) {
    h.drag_at(at);
    h.run_steps(2);
    h.drop_at(at);
    h.run_steps(3);
}

/// Type a number in the first field `label`, and leave the keys there.
fn type_in(h: &mut H, label: &str, window: bool) {
    let all = fields(h, window);
    let found = all.iter().find(|(_, l, _)| l.trim() == label);
    let at = found.unwrap_or_else(|| panic!("{label} in {:?}", all.iter().map(|f| &f.1).collect::<Vec<_>>())).0.center();
    press(h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text(TYPED.into()));
    h.run_steps(2);
    assert!(fields(h, window).iter().any(|(.., v)| v.contains(TYPED)), "{label} takes the number");
}

/// Type for one thing, go to the next one, and press beside the fields, as a
/// user goes on: the number is on no field and `owner` is named.
fn never_lands(h: &mut H, label: &str, window: bool, owner: &str, way: &str, go: Go) {
    type_in(h, label, window);
    go(h);
    h.run_steps(4);
    assert!(status(h).contains(&format!("{owner}: {LEFT}")), "{way}, {label}: {}", status(h));
    press(h, egui::pos2(3.0, 1397.0));
    let on: Vec<_> = fields(h, window).into_iter().filter(|(.., v)| v.contains(TYPED)).collect();
    assert!(on.is_empty(), "{way}, {label}: the number is on {on:?}");
}

fn add_op(h: &mut H, name: &str, kind: OpType) {
    let st = &mut h.state_mut().state;
    let c = CreateOperation::new(&st.world, name, "EM-0600-4FL", SrcRef::Stock, seed_params(kind.ordinal())).unwrap_or_else(|e| panic!("{name}: {e}"));
    st.history.execute(&st.world, c);
    st.doc_version += 1;
}

/// Two equal operations, the page of the first on `tab`.
fn operations(kind: OpType, tab: usize) -> H {
    let mut h = shell(ShellUi::seeded());
    add_op(&mut h, "One", kind);
    add_op(&mut h, "Two", kind);
    h.state_mut().state.op_tab = tab;
    target(&mut h, UiTarget::Operation("One".into()));
    h
}

#[test]
fn a_number_typed_for_an_operation_never_lands_in_the_next_one() {
    use super::super::super::op_tabs::{SEC_FEEDS, SEC_HEIGHTS, SEC_PASSES};
    let ways: [(&str, Go); 3] = [
        ("the row of the other one, by a screen reader", |h| {
            let row = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l == "Browser: Two");
            h.query_all_by_role(Role::Button).find(row).unwrap_or_else(|| panic!("the row")).click_accesskit();
        }),
        ("a command that opens the other one", |h| target(h, UiTarget::Operation("Two".into()))),
        ("deleted, and a new one under its name", |h| {
            command(h, CommandKind::DeleteOperation("One".into()));
            add_op(h, "One", OpType::Pocket);
            target(h, UiTarget::Operation("One".into()));
        }),
    ];
    for (way, go) in ways {
        for tab in [SEC_HEIGHTS, SEC_PASSES, SEC_FEEDS] {
            let count = fields(&operations(OpType::Pocket, tab), false).iter().filter(|(.., v)| v.starts_with(|c: char| c.is_ascii_digit())).count();
            assert!(count > 0, "tab {tab} has number fields");
            let mut h = operations(OpType::Pocket, tab);
            let label = fields(&h, false).into_iter().find(|(.., v)| v.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| panic!("a number on tab {tab}")).1;
            never_lands(&mut h, label.trim(), false, "One", way, go);
        }
    }
}

/// The same operation under a new name keeps the number, and a press lands it.
#[test]
fn a_rename_keeps_the_number_of_the_operation() {
    let mut h = operations(OpType::Pocket, super::super::super::op_tabs::SEC_FEEDS);
    let label = fields(&h, false).into_iter().find(|(.., v)| v.starts_with(|c: char| c.is_ascii_digit())).unwrap_or_else(|| panic!("a number")).1;
    type_in(&mut h, label.trim(), false);
    command(&mut h, CommandKind::RenameOperation { name: "One".into(), label: "First".into() });
    h.run_steps(4);
    assert!(!status(&h).contains(LEFT), "{}", status(&h));
    press(&mut h, egui::pos2(3.0, 1397.0));
    assert!(fields(&h, false).iter().any(|(.., v)| v.contains(TYPED)), "the number is on its page");
}

/// Two setups, the first active.
fn setups() -> H {
    let mut h = shell(ShellUi::seeded());
    for _ in 0..2 {
        command(&mut h, CommandKind::CreateSetup { name: None, datum_from: None });
    }
    command(&mut h, CommandKind::ActivateSetup(Some("Setup1".into())));
    h
}

fn setup_two(h: &mut H) {
    command(h, CommandKind::ActivateSetup(Some("Setup2".into())));
    assert_eq!(setup::active(&h.state().state.world).as_deref(), Some("Setup2"));
}

#[test]
fn a_number_typed_for_a_setup_never_lands_in_the_next_one() {
    for label in ["X origin", "Y origin", "Z origin"] {
        let mut h = setups();
        target(&mut h, UiTarget::Wcs);
        never_lands(&mut h, label, false, "Work zero", "the other setup", setup_two);
    }
    for label in ["Extra material", "Depth"] {
        let mut h = setups();
        target(&mut h, UiTarget::Stock);
        never_lands(&mut h, label, false, "Stock", "the other setup", setup_two);
    }
    let mut h = setups();
    target(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    never_lands(&mut h, "Collet stick-out", false, "Setup1", "the page of the other setup", |h| {
        setup_two(h);
        target(h, UiTarget::SetupNode("Setup2".into(), SetupPage::Settings));
    });
}

/// Open puts a document in the blank tab: the same tab, another document.
#[test]
fn a_number_typed_in_the_blank_tab_never_lands_in_the_document_that_opens() {
    let mut h = shell(ShellUi::blank());
    target(&mut h, UiTarget::Stock);
    never_lands(&mut h, "Length (X)", false, "Stock", "Open", |h| {
        h.state_mut().state.adopt_loaded_document(camcraft_app::project::LoadedDocument::blank());
        target(h, UiTarget::Stock);
    });
}

/// Two tabs with the Stock page open: the same page of two documents.
#[test]
fn a_number_typed_in_one_tab_never_lands_in_the_other_tab() {
    let mut h = shell(ShellUi::seeded());
    let one = h.state().state.document_id();
    crate::actions::new_document(&mut h.state_mut().state);
    target(&mut h, UiTarget::Stock);
    let two = h.state().state.document_id();
    crate::actions::activate_document(&mut h.state_mut().state, one);
    target(&mut h, UiTarget::Stock);
    let key = |h: &H| h.state().state.document_key();
    let first = key(&h);
    crate::actions::activate_document(&mut h.state_mut().state, two);
    h.run_steps(2);
    assert_ne!(first, key(&h), "two tabs are two documents");
    crate::actions::activate_document(&mut h.state_mut().state, one);
    h.run_steps(2);
    assert_eq!(first, key(&h), "and a tab stays itself");
}

/// Setup1 with two equal vises, the place form of the first open.
fn vises() -> (H, Vec<String>) {
    let mut h = setups();
    for i in 0..2 {
        let params = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).unwrap_or_else(|| panic!("6 in"));
        let pos = [0.0, 0.0, 300.0 + 400.0 * f64::from(i)];
        command(&mut h, CommandKind::InsertBuiltinVise { setup: Some("Setup1".into()), params, fit_stock: false, pos, yaw_deg: 0.0 });
    }
    let names = camcraft_app::fixture::list(&h.state().state.world, Some("Setup1"));
    assert_eq!(names.len(), 2);
    h.state_mut().state.fixture_ui = FixtureUi { name: names[0].clone(), ..FixtureUi::default() };
    target(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    (h, names)
}

#[test]
fn a_number_typed_for_a_fixture_never_lands_in_the_one_that_takes_its_row() {
    for label in ["Place Z", "Jaw opening"] {
        let (mut h, names) = vises();
        never_lands(&mut h, label, false, &names[0], "an agent deletes the first vise", |h| {
            let list = camcraft_app::fixture::list(&h.state().state.world, Some("Setup1"));
            command(h, CommandKind::DeleteFixture(list[0].clone()));
            h.state_mut().state.fixture_ui = FixtureUi { name: list[1].clone(), ..FixtureUi::default() };
        });
    }
}

fn open_machine(h: &mut H, path: &str) {
    let m = camcraft_app::machine::of(&h.state().state.world).1.unwrap_or_else(|| panic!("a mounted machine"));
    h.state_mut().state.machine_editor = Some(crate::egui_app::machine_editor::MachineEditor { path: path.to_owned(), machine: m });
    h.run_steps(4);
}

fn machine() -> H {
    let mut h = setups();
    let first = camcraft_app::machine::library::builtins().into_iter().next().unwrap_or_else(|| panic!("a shipped machine")).name;
    command(&mut h, CommandKind::LoadBuiltinMachine(first));
    open_machine(&mut h, "a.mch");
    h
}

#[test]
fn a_number_typed_for_a_machine_never_lands_in_the_next_one() {
    let mut h = machine();
    let title = h.state().state.machine_editor.as_ref().map(|m| format!("Machine: {}", m.machine.model)).unwrap_or_default();
    never_lands(&mut h, "Axis Z travel max", true, &title, "the editor of the other machine", |h| open_machine(h, "b.mch"));
}

/// The post window on the page of `setup`, its script options open.
fn post_options(h: &mut H, setup: &str) {
    command(h, CommandKind::ActivateSetup(Some(setup.into())));
    h.state_mut().state.open_post_window(setup);
    h.run_steps(4);
    if h.query_by_label(FIRST_NUMBER).is_none() {
        h.get_by_label_contains("Post script options").scroll_to_me();
        h.run_steps(3);
        h.get_by_label_contains("Post script options").click();
        h.run_steps(4);
    }
    h.get_all_by_label(FIRST_NUMBER).last().unwrap_or_else(|| panic!("{FIRST_NUMBER}")).scroll_to_me();
    h.run_steps(3);
}
const FIRST_NUMBER: &str = "First sequence number";

#[test]
fn a_number_typed_for_the_post_of_a_setup_never_lands_in_the_next_one() {
    let mut h = setups();
    post_options(&mut h, "Setup1");
    never_lands(&mut h, FIRST_NUMBER, true, "Setup1", "the post of the other setup", |h| post_options(h, "Setup2"));
}

/// The editor of a machine file, with a rotary axis.
fn machine_file() -> (H, std::path::PathBuf) {
    use super::super::machines_axis_chain::{about, blank_mill};
    use super::super::machines_edit::{press, type_into};
    let (mut h, dir) = blank_mill("8935-axis");
    type_into(&mut h, "New axis", "a");
    about(&mut h, "Rotary turns about", "-X");
    press(&mut h, "Add axis");
    (h, dir)
}

#[test]
fn a_number_typed_for_a_machine_file_never_lands_in_the_next_one() {
    let (mut h, dir) = machine_file();
    let name = h.state().state.machines_pane.editor.as_ref().map(|e| e.draft.suggested_name()).unwrap_or_default();
    never_lands(&mut h, "A axis y", true, &name, "the editor of the other file", |h| {
        if let Some(e) = h.state_mut().state.machines_pane.editor.as_mut() {
            e.draft.path = Some("other.mch".into());
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Enter, Tab, Escape and a press beside the field are answers: none of them
/// says that a number was left behind.
#[test]
fn a_number_that_is_answered_says_nothing() {
    for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
        let mut h = setups();
        target(&mut h, UiTarget::Wcs);
        type_in(&mut h, "X origin", false);
        match key {
            Some(key) => h.key_press(key),
            None => press(&mut h, egui::pos2(3.0, 1397.0)),
        }
        h.run_steps(3);
        target(&mut h, UiTarget::Stock);
        assert!(!status(&h).contains(LEFT), "{key:?}: {}", status(&h));
    }
}
