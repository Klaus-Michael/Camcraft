//! #8606: `verify` says no where only the post refused: one work offset for
//! two placements, and a post that does not serve the machine kind. Each
//! case asks both doors, and the case beside it that posts.
//! Gate map: covers app::posting (doors, mounts, preview, wcs_slot, serves),
//! app::lathe_voice and app::mcp (verify).
//! Provenance: our own block, our own numbers.

use super::verify_door::{doors, named};
use super::job;
use crate::{Client, tmp_dir};
use serde_json::json;
use std::path::Path;

/// The job with a second setup that has its zero in a different corner.
fn two_setups(dir: &Path) -> Client {
    let mut c = job(dir);
    c.ok("add_setup", json!({ "name": "Second" }));
    c.ok("fit_stock", json!({ "sides": [0, 0, 0, 0, 0, 0] }));
    c.ok("set_wcs", json!({ "stock_point": { "x": "max", "y": "min", "z": "max" } }));
    let params = json!({ "stepover": 5.0, "waterlines": false, "feed": 1000.0, "plunge_feed": 300.0,
        "clearance_z": 25.0, "retract_z": null, "top_z": 0.0, "bottom_z": -2.0 });
    c.ok("add_operation", json!({ "kind": "finish3d", "tool": "ball", "source": "part", "name": "Again", "params": params }));
    c
}

#[test]
fn verify_names_one_work_offset_for_two_placements() {
    let dir = tmp_dir("verify-post-offset");
    let mut c = two_setups(&dir);
    let (verify, why) = doors(&mut c, &dir);
    let text = "both post at G54 from different placements";
    assert!(why.is_some_and(|w| w.contains(text)));
    named(&verify, "shared_offset_word", text);
    // One file for each setup, or for each operation, has one zero: no hold.
    for one in [json!({ "between_setups": "file-per-setup" }), json!({ "between_setups": "pause", "per_op": true })] {
        c.ok("set_post_options", one.clone());
        both_write(&mut c, &dir, &one.to_string());
    }
}

/// The document's own post is judged. It starts with the Grbl post.
#[test]
fn verify_names_a_mill_post_on_a_turning_machine() {
    let dir = tmp_dir("verify-post-serves");
    let mut c = job(&dir);
    c.ok("load_machine", json!({ "path": concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/machines/lathe.mch") }));
    let (verify, why) = doors(&mut c, &dir);
    assert!(why.is_some());
    named(&verify, "post_serves", "post Grbl 1.1 does not serve");
}

/// A lathe post turns the work at the speed of the mill tool. Nothing but
/// the post says it: the job has no turning machine.
#[test]
fn verify_names_a_mill_operation_in_a_lathe_post() {
    let dir = tmp_dir("verify-post-lathe");
    let mut c = job(&dir);
    c.ok("select_post", json!({ "post": "Haas Lathe" }));
    c.ok("generate", json!({}));
    both_refuse(&mut c, &dir, "post_serves", "would be posted on the work spindle");
}

/// `doors` names the Grbl post. This is the post of the document: it
/// refuses with `text`, and verify says it with the gate kind `kind`.
fn both_refuse(c: &mut Client, dir: &Path, kind: &str, text: &str) {
    let verify = c.ok("verify", json!({}));
    let nc = dir.join("out.nc");
    let (refused, body) = c.call("post", json!({ "output": nc }));
    assert!(refused && !nc.exists() && body.as_str().is_some_and(|b| b.contains(text)), "{body}");
    assert_eq!(verify["ok"], json!(false));
    named(&verify, kind, text);
}

/// Verify is ok, and the post of the document writes.
fn both_write(c: &mut Client, dir: &Path, what: &str) {
    let verify = c.ok("verify", json!({}));
    assert_eq!(verify["ok"], json!(true), "{what}: {verify:#}");
    let (refused, body) = c.call("post", json!({ "output": dir.join("out.nc") }));
    assert!(!refused, "{what}: {body}");
}

/// #3012: a by-part folder writes an operation once per copy, which one file
/// for each operation cannot hold.
#[test]
fn verify_names_a_by_part_folder_in_one_file_for_each_operation() {
    for (order, per_op, writes) in [("by_part", false, true), ("by_tool", true, true), ("by_part", true, false)] {
        let dir = tmp_dir("verify-post-pattern");
        let mut c = job(&dir);
        c.ok("create_pattern_folder", json!({ "order": order, "members": ["Finish"],
            "pattern": { "type": "linear", "dir": [1, 0], "count": 2, "spacing": 1 } }));
        c.ok("generate", json!({}));
        if per_op {
            c.ok("set_post_options", json!({ "between_setups": "pause", "per_op": true }));
        }
        if writes {
            both_write(&mut c, &dir, order);
        } else {
            both_refuse(&mut c, &dir, "program_plan", "posts it once per copy");
        }
    }
}

/// The files of one file for each operation count up from the stated number.
/// With one file for each setup only the Klartext post does: `split_names.rs`.
#[test]
fn verify_names_a_program_number_past_the_last_one() {
    let each = json!({ "between_setups": "pause", "per_op": true });
    let setups = json!({ "between_setups": "file-per-setup" });
    for (options, number, writes) in [(&each, 9998, true), (&each, 9999, false), (&setups, 9999, true)] {
        let dir = tmp_dir("verify-post-number");
        let mut c = two_setups(&dir);
        c.ok("set_program", json!({ "number": number }));
        c.ok("set_post_options", options.clone());
        c.ok("generate", json!({}));
        if writes {
            both_write(&mut c, &dir, &format!("{options} {number}"));
        } else {
            both_refuse(&mut c, &dir, "program_plan", "program 2 would be number 10000, past O9999");
        }
    }
}

/// The post file of one setup is gone from the disk.
#[test]
fn verify_names_a_post_script_that_cannot_be_read() {
    let dir = tmp_dir("verify-post-script");
    let mut c = two_setups(&dir);
    let cps = dir.join("own.cps");
    std::fs::write(&cps, camcraft_app::posting::builtin_post_text("Grbl 1.1").expect("the post")).expect("own.cps");
    c.ok("set_setup_post", json!({ "setup": "Second", "post": cps }));
    c.ok("generate", json!({}));
    std::fs::remove_file(&cps).expect("remove");
    both_refuse(&mut c, &dir, "program_plan", "own.cps: ");
}

/// The user breaks the script after the generation: the kind says that the
/// file is wrong, not that the post serves a different machine.
#[test]
fn verify_names_a_post_script_that_does_not_load() {
    let dir = tmp_dir("verify-post-script-error");
    let mut c = two_setups(&dir);
    let cps = dir.join("own.cps");
    std::fs::write(&cps, camcraft_app::posting::builtin_post_text("Grbl 1.1").expect("the post")).expect("own.cps");
    c.ok("set_setup_post", json!({ "setup": "Second", "post": cps }));
    c.ok("generate", json!({}));
    std::fs::write(&cps, "function (").expect("a broken script");
    both_refuse(&mut c, &dir, "program_plan", "post engine: ");
}

/// A stored option of the user's post, and the file on the disk no longer
/// declares it. In one file, and in one file for each setup.
#[test]
fn verify_names_a_stored_option_that_the_post_no_longer_declares() {
    for between in ["pause", "file-per-setup"] {
        let dir = tmp_dir("verify-post-option");
        let mut c = if between == "pause" { job(&dir) } else { two_setups(&dir) };
        let cps = dir.join("own.cps");
        let declares = |key: &str| {
            let grbl = camcraft_app::posting::builtin_post_text("Grbl 1.1").expect("the post");
            std::fs::write(&cps, format!("{grbl}\ndeclaredOptions = {{ {key}: {{ type: \"number\", default: 1 }} }};\n")).expect("own.cps");
        };
        declares("probeKey");
        c.ok("select_post", json!({ "post": cps }));
        c.ok("set_post_options", json!({ "between_setups": between, "script_options": { "probeKey": 2 } }));
        c.ok("generate", json!({}));
        both_write(&mut c, &dir, between);
        for file in std::fs::read_dir(&dir).expect("the folder").flatten().map(|f| f.path()) {
            if file.extension().is_some_and(|e| e == "nc") {
                std::fs::remove_file(file).expect("remove the program");
            }
        }
        declares("otherKey");
        both_refuse(&mut c, &dir, "program_plan", "unknown post option 'probeKey'");
    }
}

/// The native Agie job holds one mount. A second setup has a different post.
#[test]
fn verify_names_an_agie_job_of_two_mounts() {
    let dir = tmp_dir("verify-post-agie");
    let mut c = two_setups(&dir);
    c.ok("set_setup_post", json!({ "setup": "Second", "post": "Agie Wire EDM (AgieVision)" }));
    c.ok("generate", json!({}));
    both_refuse(&mut c, &dir, "program_plan", "requires a single mount and setup");
}
