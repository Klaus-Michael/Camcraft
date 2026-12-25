//! #8608: when an operation names a setup that is not in the document, the
//! Setup field shows that missing name and clicking the document's only setup
//! moves the operation to it via `SetOperationSetup`.
//! Gate map: covers ui::egui_app::op_page (header), ui::egui_app::fields (combo_with_missing).
//! Provenance: our own UI test over the `project::load` missing-setup format.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::*;

#[test]
fn missing_setup_is_shown_and_clicking_only_setup_moves_operation() {
    let dir = std::env::temp_dir().join(format!("camcraft-ui-8608-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let path = dir.join("missing_setup.camproj");
    let doc = serde_json::json!({
        "version": 53,
        "entities": [
            { "name": "Stock", "translation": [0.0, 0.0, 0.0], "kind": "stock", "stock": { "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } } },
            { "name": "Setup1", "translation": [0.0, 0.0, 0.0], "kind": "setup", "setup": { "stock": "Stock", "wcs": ["G54"] } },
            { "name": "F1", "translation": [0.0, 0.0, 0.0], "kind": "operation", "operation": {
                "tool": "T",
                "src": "stock",
                "params": { "face": { "stepover": 3.0, "clearance_z": 25.0, "cut_z": 19.5, "feed": 1200.0, "plunge_feed": 300.0, "climb": true } },
                "setup": "Gone"
            } }
        ]
    });
    std::fs::write(&path, serde_json::to_string(&doc).expect("json")).expect("write");

    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::OpenProjectFile(path));
    h.run_steps(3);
    let _ = std::fs::remove_dir_all(&dir);

    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("F1".into()));
    h.run_steps(3);

    // The Setup combo must show the missing name instead of the first setup.
    let combo = h.get_by_role_and_label(Role::ComboBox, "Setup");
    let shown = combo
        .accesskit_node()
        .value()
        .unwrap_or_else(|| {
            combo
                .children_recursive()
                .filter_map(|n| n.accesskit_node().value())
                .collect::<Vec<_>>()
                .join(" ")
        });
    assert!(shown.contains("Gone"), "expected missing setup name 'Gone', got '{shown}'");

    // Clicking the combo and choosing the sole setup moves the operation.
    combo.click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::Button, "Setup1").click();
    h.run_steps(3);

    let after = {
        let w = &h.state().state.world;
        let op = model::find_by_name(w, "F1").expect("F1");
        model::operation_of(w, &op).and_then(|o| o.setup)
    };
    assert_eq!(after.as_deref(), Some("Setup1"), "operation must move to Setup1");
}
