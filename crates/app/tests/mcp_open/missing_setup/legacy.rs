//! #8206: a file can name a setup that it does not hold and still hold that
//! setup's work offset; a file older than v54 opens so on purpose (#342).
//! Such an operation has its own zero, so it generates and posts there.
//! Pinned against the same job in a setup that exists, with its work offset
//! at the same place. A line break in the name is refused all the same: by
//! the load in a setup's name, by the check of the post in a reference.
//! Gate map: covers app::posting (review) and app::project (wcs_one).

use super::{RECORDS, job, row, saved, write};
use crate::{Client, tmp_dir};
use serde_json::{Value, json};
use std::path::Path;

/// The work offset in these files: 3 mm off in X, on the stock top.
fn offset(name: &str, z: f64) -> Value {
    json!({ "name": name, "translation": [3.0, 0.0, z], "kind": "wcs" })
}

/// `doc` with `op` in a setup `setup` that is not there, and the work offset
/// `wcs` in the file.
fn gone(doc: &Value, op: &str, setup: &str, wcs: Value) -> Value {
    let mut doc = doc.clone();
    row(&mut doc, op)["operation"]["setup"] = json!(setup);
    doc["entities"].as_array_mut().expect("entities").push(wcs);
    doc
}

/// Open, generate and post: the answer of the post and the program.
fn posted(dir: &Path, doc: &Value) -> (Value, String) {
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": write(dir, "legacy.camproj", doc) }));
    c.ok("generate", json!({}));
    let nc = dir.join("legacy.nc");
    let _ = std::fs::remove_file(&nc);
    let answer = c.ok("post", json!({ "output": nc, "post": "Grbl 1.1" }));
    (answer, std::fs::read_to_string(&nc).expect("the program"))
}

/// The lowest and the highest value of the word `axis` on the feed moves.
fn range(text: &str, axis: char) -> (f64, f64) {
    text.lines()
        .filter(|l| l.starts_with("G1"))
        .flat_map(|l| l.split_whitespace().filter_map(|w| w.strip_prefix(axis)?.parse::<f64>().ok()))
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

const NOTE: &str = "no stock 'Gone/Stock'";

#[test]
fn an_operation_with_the_work_offset_of_a_missing_setup_posts_at_that_zero() {
    let dir = tmp_dir("missing-setup-offset");
    let doc = saved(&mut job(&dir), &dir);
    let mut real = doc.clone();
    *row(&mut real, "G54") = offset("G54", 15.0);
    let (_, expected) = posted(&dir, &real);
    let (answer, text) = posted(&dir, &gone(&doc, "Finish", "Gone", offset("Gone/WCS", 15.0)));
    assert_eq!(text.replace("(SETUP: Gone)", "(SETUP: Top)"), expected);
    // In the frame of no setup it was X-20 to X20 at Z15.
    assert_eq!((range(&text, 'X'), range(&text, 'Z')), ((-23.0, 17.0), (0.0, 0.0)));
    assert!(answer["not_judged"].as_str().is_some_and(|n| n.contains(NOTE)), "{answer}");
}

/// The same through the v53 file and its migration, with the stock of the
/// missing setup in it. A Face on that stock: a model of so old a file is
/// held for its mesh fidelity.
#[test]
fn an_operation_of_a_v53_file_keeps_its_zero_in_the_program() {
    let dir = tmp_dir("missing-setup-v53");
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_setup", json!({ "name": "Top" }));
    c.ok("set_wcs", json!({ "origin": [3.0, 0.0, 20.0] }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let params = json!({ "stepover": 3.0, "clearance_z": 25.0, "cut_z": 19.5 });
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1", "params": params }));
    let mut real = saved(&mut c, &dir);
    real["version"] = json!(53);
    row(&mut real, "Top")["setup"]["wcs"] = json!(["G54"]);
    let (_, expected) = posted(&dir, &real);
    let mut old = gone(&real, "F1", "Gone", offset("Gone/G54", 20.0));
    let mut stock = row(&mut old, "Stock").clone();
    stock["name"] = json!("Gone/Stock");
    old["entities"].as_array_mut().expect("entities").push(stock);
    let (_, text) = posted(&dir, &old);
    assert_eq!(text.replace("(SETUP: Gone)", "(SETUP: Top)"), expected);
}

/// A setup whose work zero was never placed is a setup all the same: its
/// operation generates and posts as before.
#[test]
fn an_operation_in_a_setup_with_no_work_offset_posts() {
    let dir = tmp_dir("missing-setup-unplaced");
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_setup", json!({ "name": "Top" }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1" }));
    let mut doc = saved(&mut c, &dir);
    assert_eq!(row(&mut doc, "F1")["operation"]["setup"], "Top");
    assert!(doc["entities"].as_array().expect("entities").iter().all(|e| e["kind"] != "wcs"), "no work offset in the file");
    assert!(posted(&dir, &doc).1.contains("(SETUP: Top)"));
}

/// Row 3 of the report with a frame. A setup of that name is refused by the
/// load (#8065). A work offset of that name opens, and the reference to it is
/// refused at generation and at the post, by this check.
#[test]
fn records_in_a_reference_with_a_frame_do_not_reach_a_program() {
    let dir = tmp_dir("missing-setup-crafted");
    let doc = saved(&mut job(&dir), &dir);
    let mut with_setup = doc.clone();
    row(&mut with_setup, "Finish")["operation"]["setup"] = json!(RECORDS);
    row(&mut with_setup, "Top")["name"] = json!(RECORDS);
    if with_setup["active_setup"] == "Top" {
        with_setup["active_setup"] = json!(RECORDS);
    }
    let why = Client::new().refused("open_project", json!({ "path": write(&dir, "crafted.camproj", &with_setup) }));
    assert!(why.contains("malformed project file: setup name 'Gone\\nPARAM") && why.contains("has a control character"), "{why}");

    // U+2028 ends a line too, and the record stream does not refuse it (#7999).
    for (setup, shown) in [(RECORDS, "Gone\\nPARAM"), ("Gone\u{2028}G1", "Gone\\u{2028}G1")] {
        let with_offset = gone(&doc, "Finish", setup, offset(&format!("{setup}/WCS"), 15.0));
        match super::open_and_post(&dir, &with_offset) {
            Err(why) => assert!(why.contains(&format!("Finish: its setup name \"{shown}")) && !why.contains(['\n', '\u{2028}']), "{why}"),
            Ok((lo, hi, text)) => panic!("{shown}: posted at Z {lo} to {hi}, X999 in it: {}", text.contains("X999")),
        }
    }
}
