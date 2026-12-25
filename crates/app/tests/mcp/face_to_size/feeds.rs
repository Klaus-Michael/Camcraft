//! #8203: the Face that `face_to_size` makes carries each stated number in
//! its own field. `FaceToSizeSpec::new` takes its numbers by position, so
//! each test states six different values and reads each one back from
//! `get_job`: two numbers that change places turn a test red (the plunge
//! feed in the cutting feed's place enters the stock at the cutting feed).
//!
//! Provenance: our own fixture over plain facing practice; no vendor
//! material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs).

use serde_json::{json, Value};

use super::{job, Client, CUTTER};

/// The Face's parameters, as `get_job` reports them.
fn face(c: &mut Client) -> Value {
    let ops = c.ops();
    assert_eq!(ops.len(), 1, "{ops:?}");
    ops[0]["params"]["face"].clone()
}

fn num(face: &Value, key: &str) -> f64 {
    face[key].as_f64().unwrap_or_else(|| panic!("the Face reports no number {key}: {face}"))
}

#[test]
fn face_to_size_writes_each_stated_number_into_its_own_field_of_the_face() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    // Six different values: top Z, final Z, depth per pass, stepover, feed
    // and plunge feed. A swap of any two is seen in one field below.
    let mut stated = job();
    stated["top_z"] = json!(0.0);
    stated["final_z"] = json!(-1.5);
    stated["stepdown"] = json!(0.5);
    stated["stepover"] = json!(6.0);
    stated["feed"] = json!(900.0);
    stated["plunge_feed"] = json!(250.0);
    c.ok("face_to_size", stated);

    let f = face(&mut c);
    assert_eq!(num(&f, "feed"), 900.0, "the cutting feed: {f}");
    assert_eq!(num(&f, "plunge_feed"), 250.0, "the plunge feed: {f}");
    assert_eq!(num(&f, "stepdown"), 0.5, "the depth per pass: {f}");
    assert_eq!(num(&f, "stepover"), 6.0, "the stepover: {f}");
    assert_eq!(f["top_z"], json!({ "reference": "fixed", "offset": 0.0 }), "the top Z: {f}");
    assert_eq!(f["cut_z"], json!({ "reference": "fixed", "offset": -1.5 }), "the final Z: {f}");
}

#[test]
fn face_to_size_without_feeds_takes_the_cutting_and_plunge_defaults_in_their_places() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    let mut stated = job();
    let o = stated.as_object_mut().expect("the job is an object");
    o.remove("feed");
    o.remove("plunge_feed");
    c.ok("face_to_size", stated);

    let f = face(&mut c);
    assert_eq!(num(&f, "feed"), 1200.0, "the default cutting feed: {f}");
    assert_eq!(num(&f, "plunge_feed"), 300.0, "the default plunge feed: {f}");
}
