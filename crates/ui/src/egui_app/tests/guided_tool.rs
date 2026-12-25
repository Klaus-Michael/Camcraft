//! Structural tests for CamCraft's New tool guide (#4567).
//! Gate map: covers ui::egui_app::guided_tool, ui::egui_app::layout::guide, ui::state.

use camcraft_app::testkit;
use super::*;
use crate::egui_app::guided_tool::START;
use crate::egui_app::tool_library_dialog::list_header::{GUIDED, NEW};
use crate::state::guided_tool::GuidedTool;
use camcraft_app::commands::{AddTool, ChangeTool, HolderPick};
use camcraft_app::holder_library::{self, HolderRef};
use camcraft_app::schema::{AssemblyLink, ToolAssembly};
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;
use camcraft_app::{cutting, machine, spun::SpunProfile, tool_assembly, tool_body, tool_cutter};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

pub(super) mod review_fixes;
mod type_availability;

type H = Harness<'static, ShellUi>;
const DOCUMENT_SOURCE: &str = "EM-0600-4FL";

fn open() -> H {
    let mut h = shell_harness();
    // Keep the library's own document row out of the source picker queries.
    h.state_mut().state.tool_search = "no matching tool".into();
    h.run_steps(2);
    click(&mut h, "Tools");
    assert!(
        !h.get_by_role_and_label(Role::Button, NEW)
            .accesskit_node()
            .is_disabled()
    );
    click(&mut h, GUIDED);
    h
}

fn click(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label)
        .click_accesskit();
    h.run_steps(3);
}

fn source(h: &mut H, choice: &str, field: &str, name: &str) {
    h.pick_choice(START, choice);
    h.run_steps(2);
    assert!(
        h.get_by_role_and_label(Role::Button, "Next")
            .accesskit_node()
            .is_disabled()
    );
    pick(h, field, name);
    click(h, "Next");
}

fn pick(h: &mut H, field: &str, name: &str) {
    h.get_by_role_and_label(Role::ComboBox, field).click();
    // The name field's blinking caret can request repaints while the
    // popup is open. Advance frames without waiting for repaint silence.
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, name).scroll_to_me();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, name).click();
    h.run_steps(3);
}

pub(super) fn draft(h: &mut H) -> &mut GuidedTool {
    h.state_mut()
        .state
        .guided_tool
        .as_mut()
        .expect("guide is open")
}

/// #5392: open the combo named `field`, type `text`, press Enter.
fn search_pick(h: &mut H, field: &str, text: &str) {
    h.get_by_role_and_label(Role::ComboBox, field).click();
    h.run_steps(3);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// #5392: the wizard's source tool list filters as the user types and
/// Enter picks the match.
#[test]
fn guided_source_tool_list_type_to_search_and_enter_selects() {
    let mut h = open();
    let original = {
        let state = &h.state().state;
        let e = model::find_by_name(&state.world, DOCUMENT_SOURCE).expect("source tool");
        model::tool_of(&state.world, &e).expect("source definition")
    };
    h.pick_choice(START, "Copy a document tool");
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, "Next").accesskit_node().is_disabled());
    search_pick(&mut h, "Document tool", &DOCUMENT_SOURCE.to_lowercase());
    assert!(!h.get_by_role_and_label(Role::Button, "Next").accesskit_node().is_disabled(), "the typed pick is taken");
    assert_eq!(draft(&mut h).draft.diameter, original.diameter);
}

/// #5392: the wizard's holder list filters as the user types and Enter
/// picks the match.
#[test]
fn guided_holder_list_type_to_search_and_enter_selects() {
    let mut h = open();
    source(&mut h, "Copy a document tool", "Document tool", DOCUMENT_SOURCE);
    draft(&mut h).draft.name = "Search holder test".into();
    click(&mut h, "Next");
    search_pick(&mut h, "Holder", "bt30 er20");
    assert_eq!(draft(&mut h).holder, HolderPick::Named("BT30 ER20".into()));
}

#[test]
fn guided_empty_start_keeps_edits_on_back_and_cancel_writes_nothing() {
    let mut h = open();
    let state = &h.state().state;
    let (done, names) = (state.history.done_len(), state.tool_names());
    assert!(h.get_by_label("Step 1 of 4: Starting point").is_focused());
    assert!(
        h.get_by_role_and_label(Role::Button, "Back")
            .accesskit_node()
            .is_disabled()
    );

    h.get_by_role_and_label(Role::Button, "Next").focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run_steps(3);
    assert!(h.get_by_label("Step 2 of 4: Cutter geometry").is_focused());
    assert!(h.query_by_label("Advanced cutter geometry").is_some());
    draft(&mut h).draft.name = "Cancel this tool".into();
    click(&mut h, "Back");
    click(&mut h, "Next");
    assert_eq!(draft(&mut h).draft.name, "Cancel this tool");
    click(&mut h, "Cancel");

    let state = &h.state().state;
    assert!(state.guided_tool.is_none());
    assert_eq!(state.tool_names(), names);
    assert_eq!(state.history.done_len(), done);
    click(&mut h, NEW);
    assert!(h.state().state.new_tool_form);
}

#[test]
fn guided_catalog_start_adds_a_new_tool_and_keeps_the_catalog() {
    let mut h = open();
    let catalog = camcraft_app::tools::catalog();
    let catalog_name = "EM-0400-2FL";
    source(
        &mut h,
        "Start from a catalog tool",
        "Catalog tool",
        catalog_name,
    );
    assert_eq!(draft(&mut h).draft.diameter, 4.0);
    draft(&mut h).draft.name = "Catalog guide test".into();
    draft(&mut h).draft.diameter = 3.5;
    click(&mut h, "Next");
    click(&mut h, "Next");
    click(&mut h, "Finish");
    let state = &h.state().state;
    assert!(state.guided_tool.is_none());
    let entity = model::find_by_name(&state.world, "Catalog guide test").expect("new tool");
    assert_eq!(
        model::tool_of(&state.world, &entity)
            .expect("definition")
            .diameter,
        3.5
    );
    assert!(model::find_by_name(&state.world, catalog_name).is_none());
    assert_eq!(camcraft_app::tools::catalog(), catalog);
}

#[test]
fn guided_document_copy_finishes_holder_and_cutting_data_in_one_undo_step() {
    let mut h = open();
    let source_name = DOCUMENT_SOURCE;
    let state = &h.state().state;
    let source_entity = model::find_by_name(&state.world, source_name).expect("source tool");
    let original = model::tool_of(&state.world, &source_entity).expect("source definition");
    let done = state.history.done_len();
    source(&mut h, "Copy a document tool", "Document tool", source_name);
    assert_eq!(draft(&mut h).draft.diameter, original.diameter);
    draft(&mut h).draft.name = "Document guide test".into();
    click(&mut h, "Next");
    pick(&mut h, "Holder", "BT30 ER20");
    for label in ["Stick-out", "Gauge length"] {
        assert!(
            h.query_by_label(label).is_some(),
            "the holder step shows {label}"
        );
    }
    assert!(h.query_all_by_label_contains("Fits:").next().is_some());
    let checks = draft(&mut h).review_checks;
    h.run_steps(3);
    assert_eq!(
        draft(&mut h).review_checks,
        checks,
        "a still frame reuses the assembly check"
    );
    draft(&mut h).draft.shank_d += 0.5;
    h.run_steps(3);
    assert_eq!(
        draft(&mut h).review_checks,
        checks + 1,
        "a different shank is checked again"
    );
    click(&mut h, "Next");
    assert!(
        h.query_by_label("Document tool library (Untitled)")
            .is_some()
    );
    h.get_by_role_and_label(Role::CheckBox, "Edit cutting data (optional)")
        .click_accesskit();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Add material row")
        .scroll_to_me();
    h.run_steps(2);
    click(&mut h, "Add material row");
    let expected_rows = draft(&mut h).draft.cutting.clone();
    assert!(expected_rows.len() > original.cutting.len());
    click(&mut h, "Finish");
    let state = &h.state().state;
    let entity = model::find_by_name(&state.world, "Document guide test").expect("new tool");
    let body = camcraft_app::tool_body::body_of(&state.world, &entity).expect("landed holder");
    assert_eq!(body.library.expect("library reference").entry, "BT30 ER20");
    assert_eq!(
        model::tool_of(&state.world, &entity)
            .expect("definition")
            .cutting,
        expected_rows
    );
    assert_eq!(state.history.done_len(), done + 1);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let state = &h.state().state;
    assert!(model::find_by_name(&state.world, "Document guide test").is_none());
    assert_eq!(model::tool_of(&state.world, &source_entity), Some(original));
    assert_eq!(state.history.done_len(), done);
}

#[test]
fn guided_simple_document_copy_preserves_the_stand_in_even_with_a_machine_default() {
    let mut h = open();
    let state = &h.state().state;
    let entity = model::find_by_name(&state.world, DOCUMENT_SOURCE).expect("source");
    let original = model::tool_of(&state.world, &entity).expect("definition");
    assert!(tool_body::body_of(&state.world, &entity).is_none());
    let mut machine = machine::of(&state.world).1.unwrap_or_default();
    machine.default_holder = Some("BT30 ER20".into());
    testkit::machine(&state.world, "guide test", Some(&machine));
    let automatic = AddTool::with_holder(
        &state.world,
        "Unused",
        original.clone(),
        HolderPick::MachineDefault,
    )
    .expect("ordinary add can select a machine holder");
    assert!(
        automatic.holder_reference().is_some(),
        "the fixture has a fitting machine default"
    );
    let done = state.history.done_len();

    source(
        &mut h,
        "Copy a document tool",
        "Document tool",
        DOCUMENT_SOURCE,
    );
    draft(&mut h).draft.name = "Faithful copy".into();
    click(&mut h, "Next");
    click(&mut h, "Next");
    click(&mut h, "Finish");
    let state = &h.state().state;
    let copy = model::find_by_name(&state.world, "Faithful copy").expect("added copy");
    assert!(tool_body::body_of(&state.world, &copy).is_none());
    assert_eq!(model::tool_of(&state.world, &copy), Some(original.clone()));
    assert_eq!(model::tool_of(&state.world, &entity), Some(original));
    assert_eq!(state.history.done_len(), done + 1);
}

fn assert_document_copy_refused(h: &mut H, diagnosis: &str) {
    let done = h.state().state.history.done_len();
    h.pick_choice(START, "Copy a document tool");
    h.run_steps(2);
    pick(h, "Document tool", DOCUMENT_SOURCE);
    assert!(
        h.get_by_role_and_label(Role::Button, "Next")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        h.query_all_by_label_contains(diagnosis).next().is_some(),
        "{diagnosis}"
    );
    assert_eq!(h.state().state.history.done_len(), done);
}

#[test]
fn guided_document_copy_refuses_geometry_it_cannot_carry() {
    for diagnosis in [
        "linked component stack",
        "drawn cutter",
        "library holder with stored placement",
        "drawn holder body",
        "imported or assembled body",
    ] {
        let mut h = open();
        let world = &h.state().state.world;
        let entity = model::find_by_name(world, DOCUMENT_SOURCE).expect("source");
        let tool = model::tool_of(world, &entity).expect("definition");
        match diagnosis {
            "linked component stack" => tool_assembly::set_assembly(
                world,
                &entity,
                Some(&ToolAssembly(vec![AssemblyLink {
                    component: "linked-holder".into(),
                    mount: None,
                }])),
            ),
            "drawn cutter" => {
                let cutter = SpunProfile::cutter_of(&tool).expect("cutter outline");
                tool_cutter::set_cutter(world, &entity, Some(&cutter));
            }
            _ => {
                let entry = holder_library::find("BT30 ER20").expect("library holder");
                let reference = HolderRef::to(
                    &entry,
                    entry.gauge_len + 5.0,
                    tool.flute_len + tool.shank_len,
                );
                let mut body = tool_body::build_library(&reference)
                    .expect("body with customized gauge length");
                if diagnosis != "library holder with stored placement" {
                    body.library = None;
                }
                if diagnosis == "imported or assembled body" {
                    body.spun = None;
                }
                tool_body::set_body(world, &entity, Some(&body));
            }
        }
        assert_document_copy_refused(&mut h, diagnosis);
    }
}

#[test]
fn guided_document_copy_refuses_material_reseeding_of_stored_running_data() {
    let mut h = open();
    let state = &mut h.state_mut().state;
    let entity = model::find_by_name(&state.world, DOCUMENT_SOURCE).expect("source");
    let mut tool = model::tool_of(&state.world, &entity).expect("definition");
    let material = WorkMaterial::Aluminium6061;
    tool.cutting.push(CuttingRow::plain(
        Some(material),
        tool.rpm * 0.8,
        tool.feed * 0.8,
    ));
    let command = ChangeTool::new(&state.world, DOCUMENT_SOURCE, tool.clone())
        .expect("tool with a material row");
    state.history.execute(&state.world, command);
    // Match a loaded document: load does not reseed posted values.
    cutting::material_set(&state.world, Some(material));
    assert_eq!(
        model::tool_of(&state.world, &entity)
            .expect("stored tool")
            .rpm,
        tool.rpm
    );
    assert_document_copy_refused(&mut h, "material in force would change the copy");
}

#[test]
fn guided_document_copy_refuses_material_reseeding_at_review_after_an_edit() {
    let mut h = open();
    let material = WorkMaterial::Aluminium6061;
    cutting::material_set(&h.state().state.world, Some(material));
    let done = h.state().state.history.done_len();
    source(
        &mut h,
        "Copy a document tool",
        "Document tool",
        DOCUMENT_SOURCE,
    );
    click(&mut h, "Next");
    click(&mut h, "Next");
    let draft = &mut draft(&mut h).draft;
    draft.cutting.push(CuttingRow::plain(
        Some(material),
        draft.rpm * 0.8,
        draft.feed * 0.8,
    ));
    h.run_steps(3);
    assert!(
        h.get_by_role_and_label(Role::Button, "Finish")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        h.query_all_by_label_contains("material in force would change the draft")
            .next()
            .is_some()
    );
    assert_eq!(h.state().state.history.done_len(), done);
}

#[test]
fn guided_review_refusal_disables_finish_and_keeps_the_document() {
    let mut h = open();
    let done = h.state().state.history.done_len();
    click(&mut h, "Next");
    draft(&mut h).draft.diameter = 0.0;
    click(&mut h, "Next");
    click(&mut h, "Next");
    assert!(
        h.get_by_role_and_label(Role::Button, "Finish")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        h.query_all_by_label_contains("diameter 0 mm")
            .next()
            .is_some()
    );
    assert_eq!(h.state().state.history.done_len(), done);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.guided_tool.is_none());
    assert_eq!(h.state().state.history.done_len(), done);
}
