//! #5102: marking-head editor fields and validation on sheet machines.

use egui_kittest::kittest::Queryable;

use super::super::machines_edit::{act, press, prompt, read_json, select_row, type_into, user_dir};
use super::{assert_no_commands, harness_with_user_dir, open_machines};
use crate::egui_app::machine_file_editor::Prompt;

#[test]
fn a_sheet_machine_takes_a_marking_head_refuses_bad_codes_and_saves() {
    let dir = user_dir("marking_head");
    let mut h = harness_with_user_dir(Some(dir.clone()));
    h.run_steps(10);
    open_machines(&mut h);
    select_row(&mut h, "Tormach 1300PL");
    act(&mut h, "Duplicate");

    type_into(&mut h, "Marking head X offset", "0");
    type_into(&mut h, "Marking head Y offset", "0");
    type_into(&mut h, "Marking head on M-code", "30");
    type_into(&mut h, "Marking head off M-code", "111");
    h.get_by_label("Validation: 1 refusal - save blocked");
    assert!(h.query_all_by_label_contains("an offset of zero is the cutting head itself").count() >= 1);
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), None);

    type_into(&mut h, "Marking head X offset", "2");
    type_into(&mut h, "Marking head Y offset", "-1");
    h.get_by_label("Validation: 1 refusal - save blocked");
    assert!(h.query_all_by_label_contains("the control already gives M30 a meaning").count() >= 1);

    type_into(&mut h, "Marking head on M-code", "110");
    h.get_by_label("Validation: passes");
    press(&mut h, "Save machine");
    assert_eq!(prompt(&h), Some(Prompt::SaveAs));
    press(&mut h, "Write file");
    let path = dir.join("tormach-1300pl-copy.mch");
    assert!(path.is_file());
    let v = read_json(&path);
    assert_eq!(
        v.pointer("/tooling/marking_head"),
        Some(&serde_json::json!({ "dx": 2, "dy": -1, "on_code": 110, "off_code": 111 }))
    );

    // Non-sheet machines do not include the Marking head group.
    for k in [
        camcraft_app::machine::Kind::Mill,
        camcraft_app::machine::Kind::Lathe,
        camcraft_app::machine::Kind::MillTurn,
        camcraft_app::machine::Kind::WireEdm,
        camcraft_app::machine::Kind::SinkerEdm,
    ] {
        assert!(
            camcraft_app::machine::draft::MachineDraft::blank(k)
                .groups()
                .iter()
                .all(|g| g.title != "Marking head"),
            "{k:?} should not expose Marking head"
        );
    }

    assert_no_commands(&h);
    let _ = std::fs::remove_dir_all(&dir);
}
