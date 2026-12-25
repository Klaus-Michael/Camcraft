//! #8935: when an owner of a number field starts and ends, and the guard: it
//! goes red when a page that edits a named thing draws a number field that no
//! thing owns.
//! Gate map: covers ui::egui_app::fields.
//! Provenance: our own structural tests; no HSMWorks material involved.

use camcraft_app::operation::KIND_COUNT;

use super::*;
use crate::egui_app::fields::owner::guard;
use crate::state::ToolEditorTab;

/// A page with one number field: whether it draws, its number, and the words
/// that were said.
type Small = (bool, f64, Vec<String>);

fn small() -> Harness<'static, Small> {
    use crate::egui_app::fields::{self, numeric, owner};
    let page = |ui: &mut egui::Ui, (shown, v, said): &mut Small| {
        if *shown {
            owner::owned(ui, "one", "One", |ui| fields::named(numeric::add(ui, v, numeric::UNBOUNDED, numeric::Field::new(0.1)), "Small"));
        }
        said.extend(owner::left_behind(ui.ctx()));
    };
    let mut h = Harness::builder().with_size(egui::vec2(300.0, 100.0)).build_ui_state(page, (true, 7.0, Vec::new()));
    h.run_steps(2);
    h.get_by_role(Role::SpinButton).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(1);
    h.event(egui::Event::Text(TYPED.into()));
    h.run_steps(2);
    h
}

/// A page that is not drawn for a pass or two still has the number.
#[test]
fn a_field_that_comes_back_at_once_keeps_its_number_and_nothing_is_said() {
    let mut h = small();
    h.state_mut().0 = false;
    h.step();
    h.state_mut().0 = true;
    h.run_steps(4);
    assert_eq!((h.state().1, h.state().2.len()), (43.5, 0));
    let mut h = small();
    h.state_mut().0 = false;
    h.run_steps(6);
    h.state_mut().0 = true;
    h.run_steps(4);
    assert_eq!((h.state().1, h.state().2.clone()), (7.0, vec![format!("One: {LEFT}")]), "said one time, and gone");
}

/// The owner is that of its page only: the next field on the screen has none.
#[test]
fn an_owner_ends_with_its_page() {
    use crate::egui_app::fields::{self, numeric, owner};
    let page = |ui: &mut egui::Ui, v: &mut f64| {
        let field = |ui: &mut egui::Ui, v: &mut f64, name: &str| fields::named(numeric::add(ui, v, numeric::UNBOUNDED, numeric::Field::new(0.1)), name);
        owner::owned(ui, "one", "One", |ui| field(ui, v, "Mine"));
        field(ui, v, "Nobody's");
    };
    let mut h = Harness::builder().build_ui_state(page, 1.0);
    guard::take(&h.ctx);
    h.step();
    let (owned, lost) = guard::take(&h.ctx);
    assert_eq!((owned, lost.len()), (1, 1));
}

/// The guard: each page that edits a named thing says whose its fields are.
#[test]
fn each_number_field_of_a_named_thing_has_an_owner() {
    let check = |h: &mut H, page: &str, least: usize| {
        guard::take(&h.ctx);
        h.run_steps(2);
        let (owned, lost) = guard::take(&h.ctx);
        assert!(lost.is_empty(), "{page}: {} number fields have no owner; draw the page inside fields::owner::owned", lost.len());
        assert!(owned >= least, "{page}: {owned} number fields drew");
    };
    let mut h = operations(OpType::Pocket, 0);
    let pocket = h.state().state.op_ui.params.clone();
    for kind in 0..KIND_COUNT {
        let params = crate::operations::retype(&pocket, kind);
        for tab in 0..=6 {
            h.state_mut().state.op_ui.params = params.clone();
            h.state_mut().state.op_tab = tab;
            h.run_steps(2);
            check(&mut h, &format!("kind {kind}, tab {tab}"), 0);
        }
    }
    let mut h = operations(OpType::Pocket, crate::egui_app::op_tabs::SEC_FEEDS);
    check(&mut h, "a pocket", 1);
    let pocket = crate::egui_app::dialog_tests::opened(crate::egui_app::dialog_tests::pocket(camcraft_app::machining3d::Entry3D::Plunge));
    let draw = |ui: &mut egui::Ui, st: &mut State| crate::egui_app::operation_graph::body(ui, st, &camcraft_app::operation::stage_trace::NoStages);
    let mut graph = Harness::builder().with_size(egui::vec2(1800.0, 900.0)).build_ui_state(draw, pocket);
    graph.run_steps(3);
    let (owned, lost) = guard::take(&graph.ctx);
    assert!(owned > 0 && lost.is_empty(), "the operation graph: {owned} fields with an owner, {} without", lost.len());

    let (mut h, _) = vises();
    check(&mut h, "Fixtures", 1);
    for (page, t) in [
        ("Stock", UiTarget::Stock),
        ("Work zero", UiTarget::Wcs),
        ("Setup", UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)),
    ] {
        target(&mut h, t);
        check(&mut h, page, 1);
    }
    for (page, t) in [("Setups", UiTarget::Setups), ("Model", UiTarget::Model("Block".into())), ("Tool", UiTarget::Tool("EM-0600-4FL".into()))] {
        target(&mut h, t);
        check(&mut h, page, 0);
    }
    for (page, node) in [("Machine", SetupPage::Machine), ("Post", SetupPage::Post)] {
        target(&mut h, UiTarget::SetupNode("Setup1".into(), node));
        check(&mut h, page, 0);
    }
    let mut h = machine();
    check(&mut h, "the machine editor", 1);
    let mut h = setups();
    h.state_mut().state.open_tool_in_library("EM-0600-4FL");
    for tab in [ToolEditorTab::Recipes, ToolEditorTab::Details, ToolEditorTab::Tool] {
        if let Some(e) = h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
            e.face.tab = tab;
        }
        h.run_steps(4);
        check(&mut h, &format!("the tool editor, {tab:?}"), 0);
    }
    check(&mut h, "the tool editor", 1);
    let mut h = setups();
    command(&mut h, CommandKind::LoadBuiltinMachine("Tormach 770MX + microARC 4".into()));
    command(&mut h, CommandKind::SetupNoseToAxis { setup: "Setup1".into(), value: Some(250.0) });
    target(&mut h, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    check(&mut h, "the machine of a setup", 1);
    let mut h = super::super::super::tool_cutter_params::cutter_tab();
    check(&mut h, "the tool shape", 1);
    let mut h = setups();
    post_options(&mut h, "Setup1");
    check(&mut h, "the post of a setup", 1);
    let (mut h, dir) = machine_file();
    check(&mut h, "the machine file", 1);
    let _ = std::fs::remove_dir_all(&dir);
}
