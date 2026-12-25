//! MCP tests for `add_program_entry`, `edit_program_entry`, and `after` on
//! `add_operation` / `edit_operation` (#5802).
//!
//! Gate map: covers app::mcp::program_entry_tools, app::mcp::edit,
//! app::program_entry.

use super::{tmp_dir, Client};
use serde_json::json;

// #6133: suppressing an operation, the other way out of the program.
#[path = "op_suppress.rs"]
mod op_suppress;

#[test]
fn add_edit_undo_and_post_program_entries_and_after_action() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    let op1 = c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Op1", "after": "optional-stop" }));
    assert_eq!(op1["after"], json!("optional-stop"));
    // One undo removes the operation added with `after` in a single step.
    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["operations"].as_array().unwrap().len(), 0);
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["after"], json!("optional-stop"));

    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Op2" }));

    let e1 = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Op1" }));
    let key = e1["entry"].as_str().unwrap().to_owned();
    assert_eq!(e1["action"], json!("program-stop"));
    assert_eq!(e1["suppressed"], json!(false));

    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["after"], json!("optional-stop"));
    assert_eq!(job["program_entries"][0]["key"], json!(key));
    assert_eq!(job["program_entries"][0]["action"], json!("program-stop"));

    let edited = c.ok("edit_program_entry", json!({ "name": key, "action": "go-home", "suppressed": true }));
    assert_eq!(edited["action"], json!("go-home"));
    assert_eq!(edited["suppressed"], json!(true));

    c.ok("undo", json!({}));
    let entry_after_undo = &c.ok("get_job", json!({}))["program_entries"][0];
    assert_eq!(entry_after_undo["suppressed"], json!(false));
    assert_eq!(entry_after_undo["action"], json!("program-stop"));

    // edit_operation with both params and after folds into one undo step.
    let op2_edited = c.ok("edit_operation", json!({
        "name": "Op2",
        "params": { "stepover": 2.5 },
        "after": "program-stop"
    }));
    assert_eq!(op2_edited["after"], json!("program-stop"));
    assert_eq!(op2_edited["params"]["face"]["stepover"], json!(2.5));
    c.ok("undo", json!({}));
    let job_after_undo = c.ok("get_job", json!({}));
    assert_eq!(job_after_undo["operations"][1]["after"], json!("none"));
    assert_ne!(job_after_undo["operations"][1]["params"]["face"]["stepover"], json!(2.5));

    // Suppress Pause1 so Op1 has one after-action (optional-stop), and add Pause2 (program-stop) after Op2.
    c.ok("edit_program_entry", json!({ "name": key, "suppressed": true }));
    c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Op2" }));

    // Generate and post to confirm `after: optional-stop` (M01) and `add_program_entry: program-stop` (M00) land in NC.
    let dir = tmp_dir("program_entry_mcp");
    let nc_path = dir.join("out.nc");
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"].as_array().unwrap().len(), 2);
    c.ok("post", json!({ "output": nc_path.display().to_string() }));
    let nc = std::fs::read_to_string(&nc_path).expect("posted nc");
    assert!(nc.lines().any(|l| l.trim() == "M1"), "expected optional-stop M1 in posted NC:\n{nc}");
    assert!(nc.lines().any(|l| l.trim() == "M0"), "expected program-stop M0 in posted NC:\n{nc}");
    let _ = std::fs::remove_dir_all(&dir);

    let bad = c.refused("add_program_entry", json!({ "action": "program-stop", "after": "Nope" }));
    assert!(bad.contains("Nope"), "{bad}");
    let bad_edit = c.refused("edit_program_entry", json!({ "name": key }));
    assert!(bad_edit.contains("action"), "{bad_edit}");
}

/// #6879: a grouped edit whose second command is refused leaves the entry and
/// both stacks as they were. The redo entry of an earlier undo still
/// re-applies that edit, not the half group.
#[test]
fn a_refused_grouped_edit_leaves_the_entry_and_both_stacks_as_they_were() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "name": "T1", "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "face", "tool": "T1", "name": "Op1" }));
    let e1 = c.ok("add_program_entry", json!({ "action": "program-stop", "after": "Op1" }));
    let key = e1["entry"].as_str().unwrap().to_owned();

    // Suppress the entry, then change its action; one undo puts the redo
    // stack back with the action edit on it.
    c.ok("edit_program_entry", json!({ "name": key, "suppressed": true }));
    c.ok("edit_program_entry", json!({ "name": key, "action": "go-home" }));
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["can_redo"], json!(true));
    assert_eq!(job["program_entries"][0]["action"], json!("program-stop"));

    // The grouped edit changes the action and asks for suppressed, which the
    // entry already reads: the second command is refused.
    let why = c.refused(
        "edit_program_entry",
        json!({ "name": key, "action": "optional-stop", "suppressed": true }),
    );
    assert!(why.contains("already reads that way"), "{why}");
    let job = c.ok("get_job", json!({}));
    let entry = &job["program_entries"][0];
    assert_eq!(entry["action"], json!("program-stop"), "the action change was rolled back");
    assert_eq!(entry["suppressed"], json!(true));
    assert_eq!(job["can_redo"], json!(true), "the redo stack survived the refusal");

    // Redo re-applies the earlier action edit, not the refused group.
    c.ok("redo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["program_entries"][0]["action"], json!("go-home"));
}
