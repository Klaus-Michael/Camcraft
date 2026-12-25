//! Provenance: original browser-menu tests over the existing undoable delete commands.
//! Gate map (M4.4): covers ui::egui_app::browser_pane, ui::egui_app::fixture_menu, ui::egui_app::tree_menu.
//! #7697: a tool has no row and no menu in the Browser any more, so the
//! tool's delete is asserted in `tests::tool_library_delete_tool`, where the
//! tool library window's door lives.

use super::*;

fn delete_from_menu(harness: &mut Harness<'static, ShellUi>, name: &str) {
    let delete_buttons = harness.query_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").count();
    harness.get_by_label(&format!("Browser: {name}")).click_secondary();
    harness.run();
    assert_eq!(
        harness.query_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").count(),
        delete_buttons + 1,
        "{name} adds a Delete menu entry",
    );
    // The foreground menu follows the shell's existing Delete buttons in the tree.
    harness.get_all_by_role_and_label(egui::accesskit::Role::Button, "Delete")
        .last().expect("the menu Delete button").click();
    harness.run_steps(2);
}

fn exists(harness: &Harness<'static, ShellUi>, name: &str) -> bool {
    model::find_by_name(&harness.state().state.world, name).is_some()
}

#[test]
fn model_context_delete_uses_clicked_model_and_supports_undo_redo() {
    let mut harness = shell_harness();
    // #5860: the seeded Block is used, so the menu's delete runs on a model that nothing uses.
    let mesh = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(5.0, 5.0, 5.0));
    harness.state_mut().state.land_import_for_test("spare.step".into(), camcraft_app::commands::ImportModel::from_mesh("spare", mesh));
    harness.state_mut().state.pending.push_back(CommandKind::Select(Some("Contour1".into())));
    harness.run_steps(2);

    delete_from_menu(&mut harness, "spare");
    assert!(!exists(&harness, "spare"));
    assert!(exists(&harness, "Contour1"), "the previous selection survives");
    assert!(harness.state().state.tree_menu.is_none());

    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(2);
    assert!(exists(&harness, "spare"));
    harness.state_mut().state.pending.push_back(CommandKind::Redo);
    harness.run_steps(2);
    assert!(!exists(&harness, "spare"));
    assert!(exists(&harness, "Contour1"));

    // #5860: the same menu entry refuses the model that is still used, and says who uses it.
    delete_from_menu(&mut harness, "Block");
    assert!(exists(&harness, "Block"), "a used model stays");
    let status = harness.state().state.status.to_string();
    assert!(status.starts_with("delete failed: model 'Block' is used by "), "{status}");
}

