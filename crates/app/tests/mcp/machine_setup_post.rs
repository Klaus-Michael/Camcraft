//! #6132: machine setup UX fixes -
//! 1. Posting a mismatched built-in post on a machine that names its own
//!    post warns by name (preserving #2374: a mount never switches the post).
//! 2. `set_work_offset` works on a document without declared setups (one
//!    undo step, adopted by the first `add_setup`, saved/loaded, and posted).
//! 3. `load_machine` with a missing assets folder reports the cause instead
//!    of an empty `"names:"`.
//!
//! Provenance: our own tests over our own MCP server and setup commands.

use super::Client;
#[path = "../scratch_support/mod.rs"]
mod scratch;
use serde_json::{json, Value};
use std::process::Command;

const MISSING_ASSETS_CHILD: &str = "CAMCRAFT_TEST_6132_MISSING_ASSETS";
const MISSING_ASSETS_TEST: &str = "machine_setup_post::load_machine_refusal_names_cause_when_machine_folder_missing";

fn client_with_face() -> Client {
    let mut c = Client::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let block = dir.path().join("block.stl");
    super::write_box_stl(&block);
    c.ok("import_model", json!({ "path": block }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "rpm": 6000.0 } }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    c
}

#[test]
fn posting_mismatched_post_on_machine_naming_its_post_warns() {
    let mut c = client_with_face();
    // #6542: a user-picked post stays across a machine mount and keeps the machine's post offer.
    c.ok("select_post", json!({ "post": "Haas" }));
    let mounted = c.ok("load_machine", json!({ "builtin": "Fehlmann Picomax 55 (iTNC 530)" }));
    assert_eq!(mounted["post_offer"]["post"], json!("Heidenhain Klartext"), "{mounted}");

    // Switching to Fanuc on Fehlmann Picomax 55 is refused by the manualToolChange gate.
    c.ok("select_post", json!({ "post": "Fanuc" }));
    let dir = tempfile::tempdir().expect("temp dir");
    let out_fanuc = dir.path().join("fanuc.nc");
    let refused = c.refused("post", json!({ "output": out_fanuc }));
    assert!(refused.contains("manualToolChange"), "Fanuc on Picomax 55 must be refused: {refused}");

    // Switching to Heidenhain (DIN/ISO) passes manualToolChange but still differs from
    // the machine's named Heidenhain Klartext post, so post warns by name.
    c.ok("select_post", json!({ "post": "Heidenhain" }));
    let out_din = dir.path().join("din.i");
    let posted_din = c.ok("post", json!({ "output": out_din }));
    let warning = posted_din["warning"].as_str().unwrap_or_default();
    assert!(
        warning.contains("Heidenhain")
            && warning.contains("Fehlmann Picomax 55 (iTNC 530)")
            && warning.contains("Heidenhain Klartext"),
        "posting a mismatched built-in post on Picomax 55 must warn: {posted_din}"
    );

    // Selecting the machine's named post clears the mismatch warning.
    c.ok("select_post", json!({ "post": "Heidenhain Klartext" }));
    let out_klartext = dir.path().join("klartext.h");
    let posted_ok = c.ok("post", json!({ "output": out_klartext }));
    assert!(
        posted_ok.get("warning").is_none() || posted_ok["warning"] == Value::Null,
        "matching post must not emit a mismatch warning: {posted_ok}"
    );

    // On a machine with ATC naming its own post (Tormach 770MX -> Tormach PathPilot),
    // explicitly selecting Fanuc succeeds on post and warns of the post mismatch.
    let mut c2 = client_with_face();
    c2.ok("load_machine", json!({ "builtin": "Tormach 770MX" }));
    c2.ok("select_post", json!({ "post": "Fanuc" }));
    let out_tormach_fanuc = dir.path().join("tormach_fanuc.nc");
    let posted_mismatch = c2.ok("post", json!({ "output": out_tormach_fanuc }));
    let w2 = posted_mismatch["warning"].as_str().unwrap_or_default();
    assert!(
        w2.contains("Fanuc") && w2.contains("Tormach 770MX") && w2.contains("Tormach PathPilot"),
        "posting Fanuc on Tormach 770MX must warn of post mismatch: {posted_mismatch}"
    );
}

#[test]
fn work_offset_preset_can_be_set_without_declared_setup() {
    let mut c = client_with_face();
    c.ok("load_machine", json!({ "builtin": "Fehlmann Picomax 55 (iTNC 530)" }));
    c.ok("select_post", json!({ "post": "Heidenhain Klartext" }));

    // Set preset 5 without declaring any setup.
    let set = c.ok("set_work_offset", json!({ "index": 5 }));
    assert_eq!(set["setup"], Value::Null, "{set}");
    assert_eq!(set["index"], json!(5), "{set}");
    assert_eq!(set["name"], json!("preset 5"), "{set}");
    assert_eq!(set["label"], json!("WCS (preset 5)"), "{set}");

    // Posting emits preset 5 (CYCL DEF 247 / Q339=+5).
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("preset5.h");
    c.ok("post", json!({ "output": out }));
    let nc = std::fs::read_to_string(&out).expect("read posted program");
    assert!(nc.contains("Q339=+5"), "posted Klartext program must use preset 5:\n{nc}");

    // Save and reopen preserves the document work offset (written at conditional project v99).
    let proj = dir.path().join("preset5.camcraft");
    c.ok("save_project", json!({ "path": proj }));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&proj).expect("read saved project"))
        .expect("parse saved project JSON");
    assert_eq!(saved["version"], json!(99), "document work offset must write project version 99: {saved}");
    let mut c2 = Client::new();
    c2.ok("open_project", json!({ "path": proj }));
    let out2 = dir.path().join("preset5_reopened.h");
    c2.ok("post", json!({ "output": out2 }));
    let nc2 = std::fs::read_to_string(&out2).expect("read reopened posted program");
    assert!(nc2.contains("Q339=+5"), "reopened document must keep preset 5:\n{nc2}");

    // Undo restores preset 1.
    c.ok("undo", json!({}));
    let out_undo = dir.path().join("preset1.h");
    c.ok("post", json!({ "output": out_undo }));
    let nc_undo = std::fs::read_to_string(&out_undo).expect("read undone program");
    assert!(nc_undo.contains("Q339=+1"), "undo must restore preset 1:\n{nc_undo}");

    // Redo puts preset 5 back, and add_setup adopts it onto Setup1.
    c.ok("redo", json!({}));
    c.ok("add_setup", json!({}));
    let out_setup = dir.path().join("setup1.h");
    c.ok("post", json!({ "output": out_setup }));
    let nc_setup = std::fs::read_to_string(&out_setup).expect("read Setup1 program");
    assert!(nc_setup.contains("Q339=+5"), "first declared setup must adopt document preset 5:\n{nc_setup}");
}

#[test]
fn load_machine_refusal_names_cause_when_machine_folder_missing() {
    if std::env::var_os(MISSING_ASSETS_CHILD).is_some() {
        let mut c = Client::new();
        let reply = c.request(
            "tools/call",
            json!({ "name": "load_machine", "arguments": { "builtin": "Unknown Machine" } }),
        );
        let result = &reply["result"];
        assert_eq!(result["isError"], json!(true), "must refuse: {reply}");
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        assert!(
            !text.ends_with("names: ") && !text.ends_with("names:"),
            "refusal must not end with an empty names list: {text}"
        );
        assert!(
            text.contains("assets") || text.contains("machines"),
            "refusal must name the missing machines assets folder cause: {text}"
        );
        return;
    }

    // The executable is linked into a scratch folder with no assets (#7969).
    let root = scratch::Scratch::new("6132-missing-assets");
    let exe = root.place_exe(&std::env::current_exe().expect("test executable"));
    let output = Command::new(exe)
        .args(["--exact", MISSING_ASSETS_TEST, "--nocapture", "--test-threads=1"])
        .env(MISSING_ASSETS_CHILD, "1")
        .output()
        .expect("run isolated missing-assets test");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "missing-assets child failed: {}\n{stdout}\n{stderr}",
        output.status
    );
    assert!(
        stdout.contains("1 passed"),
        "child must run the test, not zero tests: {stdout}"
    );
}

/// #6885: `load_machine` reports what the mount leaves unfit - the
/// operations the new machine does not run, and the post that does not serve
/// it. These are the ribbon's mode-switch findings from one app function
/// (`machine_modes::switch_findings`), so an agent and a user read the same
/// answer. The post's own law then refuses exactly the operation that the
/// findings name.
#[test]
fn load_machine_reports_the_operations_and_the_post_the_new_machine_leaves_unfit() {
    let mut c = client_with_face();
    let mounted = c.ok("load_machine", json!({ "builtin": "Lathe" }));
    let findings = &mounted["switch_findings"];
    assert_eq!(findings["unfit"], json!(["Face1"]), "a Face operation does not run on a lathe: {mounted}");
    assert_eq!(findings["post"], json!("Fanuc"), "the default mill post does not serve a lathe: {mounted}");
    assert_eq!(findings["fits"], json!(false), "{mounted}");
    assert_eq!(
        findings["lines"][0],
        json!("1 operation does not fit this machine: Face1"),
        "the prompt's line, word for word: {mounted}"
    );

    // The post refuses the same operation by name: no unsafe program follows.
    let dir = tempfile::tempdir().expect("temp dir");
    let refused = c.refused("post", json!({ "output": dir.path().join("lathe.nc") }));
    assert!(
        refused.contains("Face1") && refused.contains("turning machine"),
        "the post must refuse the operation the findings named: {refused}"
    );
}

/// #7917: `load_machine` with a `setup` that is not active reports the post of
/// that setup. `switch_findings.post` and `posts_with` in one reply then name
/// the same post.
#[test]
fn load_machine_on_an_inactive_setup_judges_that_setups_own_post() {
    let mut c = Client::new();
    for (setup, post) in [("Setup1", "Haas"), ("Setup2", "Fanuc Lathe")] {
        c.ok("add_setup", json!({ "name": setup }));
        c.ok("set_setup_post", json!({ "setup": setup, "post": post }));
    }
    // `add_setup` made Setup2 the active setup.

    // A miss before the fix: the active Setup2's lathe post serves a lathe.
    let lathe = c.ok("load_machine", json!({ "setup": "Setup1", "builtin": "Lathe" }));
    let findings = &lathe["switch_findings"];
    assert_eq!(findings["post"], json!("Haas"), "Setup1's mill post does not serve a lathe: {lathe}");
    assert_eq!(findings["lines"], json!(["The post Haas does not serve a turning machine"]), "{lathe}");
    assert_eq!(findings["fits"], json!(false), "{lathe}");
    assert!(lathe["posts_with"].as_str().unwrap_or_default().contains("Haas"), "{lathe}");

    // A false warning before the fix: Setup2's lathe post is not Setup1's.
    let mill = c.ok("load_machine", json!({ "setup": "Setup1", "builtin": "VMC 3-axis" }));
    assert_eq!(mill["switch_findings"]["post"], Value::Null, "{mill}");
    assert_eq!(mill["switch_findings"]["fits"], json!(true), "{mill}");
}
