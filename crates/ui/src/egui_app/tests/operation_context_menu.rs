//! Operation and Operations context menus, including saved cut recipes (#3393).
//! Gate map: covers camcraft_ui::egui_app::browser_pane and camcraft_ui::egui_app::tree_menu.
//! Provenance: original UI tests using the demo document and the recipe library.

use std::path::PathBuf;

use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::operation::{FeatureSel, OpType, seed_params};
use camcraft_app::schema::Operation;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::{
    Event, Harness, Key, Modifiers, Queryable, ShellUi, SrcRef, TreeMenuTarget, click_viewport,
    model, shell_harness, vp_center,
};
use crate::egui_app::browser_pane::cut_recipe_dialog::prompts::REPLACE_ID;
use crate::egui_app::browser_pane::cut_recipe_dialog::{APPLY_TITLE, SAVE_TITLE, set_test_library_path};

// #6301: the prompt tests of the recipe windows share these helpers.
#[path = "cut_recipe_windows.rs"]
mod cut_recipe_windows;

pub(super) fn recipe_harness(tag: &str) -> (Harness<'static, ShellUi>, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "camcraft-ui-cut-recipe-{tag}-{}",
        std::process::id()
    ));
    let path = cut_recipe::library_path(&dir);
    if path.exists() {
        std::fs::remove_file(&path).expect("remove a previous test library");
    }
    let mut h = shell_harness();
    set_test_library_path(&h.ctx, path.clone());
    h.run_steps(2);
    (h, path)
}

pub(super) fn from_context_menu(h: &mut Harness<'static, ShellUi>, row: &str, item: &str) {
    h.get_by_label(row).click_secondary();
    h.run();
    h.get_by_label(item).click();
    h.run();
}

/// The kit window (#5958) titled `title`: AccessKit role Window, labelled by its title.
pub(super) fn kit_window<'a>(h: &'a Harness<'static, ShellUi>, title: &str) -> Option<egui_kittest::Node<'a>> {
    h.query_all_by_role(Role::Window).find(|n| n.accesskit_node().label().as_deref() == Some(title))
}

pub(super) fn click_save_dialog_button(h: &mut Harness<'static, ShellUi>, label: &str) {
    kit_window(h, SAVE_TITLE)
        .expect("the recipe save kit window")
        .get_by_role_and_label(Role::Button, label)
        .click();
    h.run();
}

pub(super) fn enter_recipe_name(h: &mut Harness<'static, ShellUi>, name: &str) {
    enter_text(h, "Recipe name", name);
}

/// Replace the text of the field `label` with `name`.
pub(super) fn enter_text(h: &mut Harness<'static, ShellUi>, label: &str, name: &str) {
    h.get_by_role_and_label(Role::TextInput, label)
        .click();
    h.run();
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run();
    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::NONE));
    h.get_by_role_and_label(Role::TextInput, label)
        .type_text(name);
    h.run();
}

fn only_added_operation(h: &Harness<'static, ShellUi>) -> Operation {
    let state = &h.state().state;
    let ops = camcraft_app::setup::operation_order(&state.world);
    assert_eq!(ops.len(), 2, "apply status: {}", state.status);
    assert_eq!(ops[0].0, "Contour1");
    model::operation_of(&state.world, &ops[1].1).expect("the new operation")
}

#[test]
fn operations_heading_menu_pastes_the_copied_operation() {
    let mut harness = shell_harness();
    harness.state_mut().state.copy_operation("Contour1");
    harness.run_steps(2);
    harness
        .get_by_label("Browser: Operations")
        .click_secondary();
    harness.run();
    assert_eq!(
        harness.state().state.tree_menu,
        Some(TreeMenuTarget::Operations)
    );
    assert!(harness.query_by_label("Paste operation").is_some(), "the kit menu is open");

    harness.get_by_label("Paste operation").click();
    harness.run_steps(2);
    assert!(model::find_by_name(&harness.state().state.world, "Contour1 Copy").is_some());
}

#[test]
fn saved_cut_recipe_menu_saves_and_confirms_replacement() {
    let (mut h, library) = recipe_harness("save");
    let name = "Finish block";
    let original = CutRecipe::capture(&h.state().state.world, "Contour1", name).expect("fixture");
    let history_before = h.state().state.history.done_len();

    from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
    enter_recipe_name(&mut h, name);
    click_save_dialog_button(&mut h, "Save");
    assert_eq!(
        cut_recipe::load(&library).expect("saved recipe"),
        std::slice::from_ref(&original)
    );

    let mut previous = original.clone();
    previous.tool = "Previous tool".into();
    cut_recipe::add(&library, previous.clone(), true).expect("older settings");
    for decision in ["Cancel", "Replace"] {
        from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
        enter_recipe_name(&mut h, name);
        click_save_dialog_button(&mut h, "Save");
        assert_eq!(
            cut_recipe::load(&library).expect("existing recipe"),
            std::slice::from_ref(&previous)
        );
        cut_recipe_windows::click_prompt(&mut h, REPLACE_ID, &if decision == "Cancel" { decision.to_owned() } else { format!("Replace {name}") });
        if decision == "Cancel" {
            click_save_dialog_button(&mut h, "Cancel");
            h.run_steps(3);
            assert!(kit_window(&h, SAVE_TITLE).is_none(), "Cancel of the window closes it");
            assert_eq!(
                cut_recipe::load(&library).expect("canceled replacement"),
                std::slice::from_ref(&previous)
            );
        }
    }
    assert_eq!(
        cut_recipe::load(&library).expect("confirmed recipe"),
        [original]
    );
    assert_eq!(h.state().state.history.done_len(), history_before);
    std::fs::remove_file(library).expect("remove the test library");
}

#[test]
fn saved_cut_recipe_menu_applies_to_stock_and_undoes_in_one_step() {
    let (mut h, library) = recipe_harness("stock");
    let recipe = CutRecipe {
        name: "Stock contour".into(),
        tool: "EM-0600-4FL".into(),
        material: None,
        params: seed_params(OpType::Contour.ordinal()),
        spindle_rpm: None,
    };
    let mut other = recipe.clone();
    other.name = "Another contour".into();
    other.tool = "Other tool".into();
    cut_recipe::add(&library, other, false).expect("alternate recipe");
    cut_recipe::add(&library, recipe.clone(), false).expect("fixture recipe");
    from_context_menu(&mut h, "Browser: Operations", "Apply Cut Recipe…");
    h.get_by_label(&recipe.name).click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Apply to Stock")
        .click();
    h.run_steps(2);

    let added = only_added_operation(&h);
    assert_eq!(added.src, SrcRef::Stock);
    assert_eq!(added.tool, recipe.tool);
    assert_eq!(added.params, recipe.params);

    h.input_mut()
        .events
        .push(Event::ModifiersChanged(Modifiers::COMMAND));
    h.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    h.run_steps(2);
    let ops = camcraft_app::setup::operation_order(&h.state().state.world);
    assert_eq!(
        ops.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
        ["Contour1"]
    );
    std::fs::remove_file(library).expect("remove the test library");
}

#[test]
fn saved_cut_recipe_menu_applies_to_the_current_viewport_pick() {
    let (mut h, library) = recipe_harness("pick");
    let recipe = CutRecipe::capture(&h.state().state.world, "Contour1", "Model contour")
        .expect("fixture recipe");
    cut_recipe::add(&library, recipe.clone(), false).expect("fixture recipe");

    let center = vp_center(h.state());
    click_viewport(&mut h, center);
    assert_eq!(h.state().state.status, "selected Block");
    from_context_menu(&mut h, "Browser: Operations", "Apply Cut Recipe…");
    h.get_by_label(&recipe.name).click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Apply to Current Pick")
        .click();
    h.run_steps(2);

    let added = only_added_operation(&h);
    assert_eq!(added.src, SrcRef::Entity("Block".into()));
    assert_eq!(added.params, recipe.params);
    std::fs::remove_file(library).expect("remove the test library");
}

#[test]
fn saved_cut_recipe_menu_uses_a_face_pick_on_the_selected_model() {
    let (mut h, library) = recipe_harness("face");
    let recipe = CutRecipe {
        name: "Face boundary contour".into(),
        tool: "EM-0600-4FL".into(),
        material: None,
        params: seed_params(OpType::Contour.ordinal()),
        spindle_rpm: None,
    };
    cut_recipe::add(&library, recipe.clone(), false).expect("fixture recipe");

    let center = vp_center(h.state());
    click_viewport(&mut h, center);
    assert_eq!(h.state().state.status, "selected Block");
    h.get_by_label("Faces").click();
    h.run();

    let state = &h.state().state;
    let original = model::find_by_name(&state.world, "Contour1").expect("fixture operation");
    let before = model::operation_of(&state.world, &original).unwrap().src;
    let ([x, y], [right, bottom]) = state.viewport_rect;
    let (width, height) = (right - x, bottom - y);
    let [eye_x, eye_y, _] = state.cam.eye_f32();
    let side = if (eye_x - 30.0).abs() > (eye_y - 30.0).abs() {
        [if eye_x > 30.0 { 60.0 } else { 0.0 }, 30.0, 15.0]
    } else {
        [30.0, if eye_y > 30.0 { 60.0 } else { 0.0 }, 15.0]
    };
    let mvp = state.cam.mvp(f64::from(width / height));
    let [u, v] = crate::interact::project_uv(&mvp, side).expect("the visible side face");
    click_viewport(&mut h, egui::pos2(x + u * width, y + v * height));

    let state = &h.state().state;
    let block = model::find_by_name(&state.world, "Block").expect("seed model");
    assert!(state.selection.is_selected(&state.world, &block));
    let picked = model::operation_of(&state.world, &original).unwrap().src;
    assert_ne!(
        picked, before,
        "the viewport click changes the operation source"
    );
    assert!(matches!(&picked, SrcRef::Selection(items)
        if matches!(items.as_slice(), [item] if matches!(item.feature, FeatureSel::Face(_)))));

    from_context_menu(&mut h, "Browser: Operations", "Apply Cut Recipe…");
    h.get_by_label(&recipe.name).click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Apply to Current Pick")
        .click();
    h.run_steps(2);
    assert_eq!(only_added_operation(&h).src, picked);
    std::fs::remove_file(library).expect("remove the test library");
}

#[test]
fn saved_cut_recipe_menu_shows_refusal_without_creating_an_operation() {
    let (mut h, library) = recipe_harness("refused");
    let history_before = h.state().state.history.done_len();
    let mut recipe =
        CutRecipe::capture(&h.state().state.world, "Contour1", "Missing tool").expect("fixture");
    recipe.tool = "Gone-3mm".into();
    cut_recipe::add(&library, recipe.clone(), false).expect("fixture recipe");
    from_context_menu(&mut h, "Browser: Operations", "Apply Cut Recipe…");
    h.get_by_label(&recipe.name).click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Apply to Stock")
        .click();
    h.run_steps(2);

    let refusal = "cut recipe 'Missing tool': its tool 'Gone-3mm' is not in the document - add it, or save the recipe again with a tool that is";
    assert_eq!(h.state().state.status, refusal);
    assert!(
        h.query_all_by_label_contains(refusal).next().is_some(),
        "expected refusal: {refusal}"
    );
    let ops = camcraft_app::setup::operation_order(&h.state().state.world);
    assert_eq!(
        ops.into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
        ["Contour1"]
    );
    assert_eq!(h.state().state.history.done_len(), history_before);
    std::fs::remove_file(library).expect("remove the test library");
}

/// #5958: the save dialog is a kit Window; its title-row close drops the
/// draft and writes no recipe and no command.
#[test]
fn saved_cut_recipe_save_dialog_is_a_kit_window_and_its_close_drops_the_draft() {
    let (mut h, library) = recipe_harness("kit-close");
    let history_before = h.state().state.history.done_len();
    from_context_menu(&mut h, "Browser: Contour1", "Save as Cut Recipe");
    enter_recipe_name(&mut h, "Dropped");
    // The kit's close reads its word, not its catalog id (`ui.close`).
    kit_window(&h, SAVE_TITLE)
        .expect("the save dialog is a kit window")
        .query_by_role_and_label(Role::Button, crate::egui_app::layout::KIT_CLOSE)
        .expect("the kit title row's close button, named by the catalog")
        .click();
    h.run_steps(3);
    assert!(kit_window(&h, SAVE_TITLE).is_none(), "the close button closes the window");
    assert!(!library.exists(), "a closed draft saves no recipe");
    assert_eq!(h.state().state.history.done_len(), history_before);
}

/// #7030: The indexed Apply Cut Recipe command opens the same kit window as
/// the browser row, and its apply is one undoable command.
#[test]
fn apply_cut_recipe_command_opens_the_kit_window() {
    let (mut h, library) = recipe_harness("menu");
    let recipe = CutRecipe {
        name: "Menu contour".into(),
        tool: "EM-0600-4FL".into(),
        material: None,
        params: seed_params(OpType::Contour.ordinal()),
        spindle_rpm: None,
    };
    cut_recipe::add(&library, recipe.clone(), false).expect("fixture recipe");
    assert!(kit_window(&h, APPLY_TITLE).is_none(), "closed at the start");
    crate::egui_app::panes::run_cmd(
        crate::egui_app::panes::Cmd::ApplyCutRecipe,
        &mut h.state_mut().state,
    );
    h.run_steps(3);
    assert!(kit_window(&h, APPLY_TITLE).is_some(), "the command opens the kit window");
    h.get_by_label(&recipe.name).click();
    h.run();
    h.get_by_role_and_label(Role::Button, "Apply to Stock").click();
    h.run_steps(2);
    let added = only_added_operation(&h);
    assert_eq!(added.src, SrcRef::Stock);
    assert_eq!(added.params, recipe.params);
    assert!(kit_window(&h, APPLY_TITLE).is_none(), "an apply closes the window");
    std::fs::remove_file(library).expect("remove the test library");
}
