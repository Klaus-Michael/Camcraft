//! #6374 (S6d): a thread mill on the bore of a replaced thread, to the posted
//! program. The solid law reads the thread against the bore that the callout
//! states. Each thread that does not fit that bore stays refused.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.

use serde_json::{Value, json};

use super::thread_callout_ops::Job;

/// The axis and the basic minor radius of the M8, and those of the M6.
const M8: (f64, f64) = (26.0, 3.323_437_5);
const M6: (f64, f64) = (10.0, 2.458_75);

fn hole(x: f64, y: f64, radius: f64) -> Value {
    json!([{ "xy": [x, y], "radius": radius, "entry_z": 5.0, "floor_z": 0.0, "through": true }])
}

/// The M8 replaced, drilled and milled with `params` laid over the operation.
fn m8(params: Value) -> Job {
    let mut job = Job::new();
    job.replace();
    job.op("Drill", "DR-0680", "Open");
    job.op("Thread", "TM-0600-P125", "Mill");
    job.ok("edit_operation", json!({ "name": "Mill", "params": params }));
    job
}

/// Whether the gouge law holds the thread mill: at generation, or by a finding that blocks the post.
fn refused(params: Value) -> bool {
    let mut job = m8(params.clone());
    let (failed, body) = job.call("generate", json!({}));
    let row = body["generated"].as_array().and_then(|r| r.iter().find(|r| r["name"] == json!("Mill")).cloned());
    let blocked = failed || row.is_none_or(|r| r["status"] != json!("ok"));
    let post = job.post("refused");
    assert_eq!(blocked, post.is_err(), "{params}: {body}");
    blocked
}

#[test]
fn a_thread_mill_that_stops_at_the_exit_face_posts() {
    // No run past the exit: the proof of the exit face (#7298) is not asked for.
    let mut job = m8(json!({ "break_through": 0.0 }));
    assert_eq!(job.generate("Mill")["status"], json!("ok"));
    assert!(job.held().is_empty(), "{:?}", job.held());
    let nc = job.post("mill").expect("the program posts");
    assert!(nc.contains("G3") || nc.contains("G03"), "a helix: {nc}");
}

#[test]
fn the_post_judges_a_thread_on_the_stock_by_the_same_bore() {
    // The part is not the source: the post judges it again as a kept part.
    let mut job = Job::new();
    job.replace();
    for (kind, tool, name) in [("Drill", "DR-0680", "Open"), ("Thread", "TM-0600-P125", "Mill")] {
        job.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "stock", "name": name }));
        let r = if kind == "Drill" { 3.4 } else { M8.1 };
        job.ok("edit_operation", json!({ "name": name, "params": { "holes": hole(M8.0, 12.0, r), "break_through": 0.0 } }));
    }
    assert_eq!(job.generate("Mill")["status"], json!("ok"));
    job.post("stock").expect("the program posts");
}

#[test]
fn a_thread_that_does_not_fit_the_bore_of_its_callout_stays_refused() {
    let at = |x: f64, y: f64, r: f64| json!({ "break_through": 0.0, "holes": hole(x, y, r) });
    assert!(!refused(at(M8.0, 12.0, M8.1)), "the control: the thread of the callout");
    assert!(refused(at(M8.0, 12.0, 3.45)), "too wide for the bore");
    assert!(refused(at(M8.0 + 0.05, 12.0, M8.1)), "off the centre");
    assert!(refused(at(M8.0, 12.05, M8.1)), "off the centre");
    // The bore as the minor radius would cut 8.153 mm: the law passes that on a plain hole, the callout holds it.
    let mut job = m8(at(M8.0, 12.0, 3.4));
    assert!(job.held().join("\n").contains("8.153"));
    job.post("bore").expect_err("another thread");
}

#[test]
fn a_wire_insert_on_a_replaced_thread_is_refused_by_name() {
    // The hole on the callout keeps the minor radius of M8x1.25, not the one of the tapped hole of an insert.
    let mut job = m8(json!({ "break_through": 0.0 }));
    let (failed, why) = job.call("edit_operation", json!({ "name": "Mill", "params": { "insert": { "nominal_diameter": 8.0, "pitch": 1.25 } } }));
    assert!(failed && why.to_string().contains("needs its STI minor between"), "{why}");
    assert_eq!(job.generate("Mill")["status"], json!("ok"), "the operation stays as it was");
}

#[test]
fn a_wire_insert_that_passes_its_door_changes_no_program_on_a_replaced_thread() {
    // 6.5 x 1.25 is no insert of M8, but its band holds the minor radius of M8x1.25. The stated bore is still read first.
    let mut job = m8(json!({ "break_through": 1.25 }));
    assert_eq!(job.generate("Mill")["status"], json!("ok"));
    let plain = job.post("plain").expect("the control posts");
    job.ok("edit_operation", json!({ "name": "Mill", "params": { "insert": { "nominal_diameter": 6.5, "pitch": 1.25 } } }));
    assert_eq!(job.generate("Mill")["status"], json!("ok"));
    assert!(job.held().is_empty(), "{:?}", job.held());
    assert_eq!(job.post("insert").expect("the program posts"), plain, "the same program");
}

#[test]
fn the_thread_mills_of_both_replaced_holes_post() {
    // The picked holes keep the run of one pitch past the exit face (#7298).
    let mut job = Job::new();
    job.replace_all();
    job.ok("add_tool", json!({ "catalog": "DR-0500" }));
    job.ok("add_tool", json!({ "catalog": "TM-0600-P125", "name": "TM-M6" }));
    job.ok("edit_tool", json!({ "name": "TM-M6", "patch": { "diameter": 4.0, "pitch": 1.0 } }));
    for (kind, tool, name, (x, r)) in [("Drill", "DR-0680", "Open8", M8), ("Drill", "DR-0500", "Open6", M6), ("Thread", "TM-0600-P125", "Mill8", M8), ("Thread", "TM-M6", "Mill6", M6)] {
        job.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": name }));
        job.ok("add_picked_hole", json!({ "name": name, "at": [x + if r > 3.0 { 3.4 } else { 2.5 }, 12.0, 2.5] }));
    }
    let g = job.ok("generate", json!({}));
    let post = job.post("both");
    assert!(post.is_ok(), "the threads of the plate post: {g} / {post:?}");
}
