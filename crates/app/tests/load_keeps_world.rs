//! A refused public load leaves the caller's world unchanged (#7822).
//!
//! `open_noted` on a world that already holds a document must return the
//! error and that same document. Each test below is one setup refusal that
//! used to run only after `units::set` (one pin for each moved refusal).
//!
//! Gate map (M4.4): covers app::project::apply, app::project::refuse_before_land,
//! app::project::wire.

use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::units::{self, Unit};
use camcraft_app::world::new_world;
use serde_json::{json, Value};

/// Loads one broken setup over a populated inch world (see `refused_load_keeps_world`).
fn refused_setup_keeps_world(field: &str, value: Value, why: &str) {
    let mut setup = json!({"stock": "Stock", "wcs": "WCS"});
    setup[field] = value;
    let entity = json!({
        "name": "BrokenSetup",
        "translation": [0.0, 0.0, 0.0],
        "kind": "setup",
        "setup": setup
    });
    refused_load_keeps_world(entity, "BrokenSetup", why);
}

/// Loads one broken entity over a populated inch world: the load must fail
/// with `why` and leave the units and the whole saved document as they were.
fn refused_load_keeps_world(entity: Value, name: &str, why: &str) {
    let world = new_world();
    units::set(&world, Unit::Inches);
    let _kept = model::spawn(&world, "Keep");
    let before = project::save_text(&world).expect("snapshot of the populated world");
    let mut incoming: Value = serde_json::from_str(&before).expect("project JSON");
    incoming["units"] = json!("mm");
    incoming["entities"] = json!([entity]);
    let text = serde_json::to_string(&incoming).expect("incoming text");

    let error = project::open_noted(&world, &text).expect_err(why);
    let error = error.to_string();
    assert!(error.contains(name) && error.contains(why), "{error}");
    assert_eq!(units::of(&world), Unit::Inches, "a refused load leaves the target world's units");
    assert_eq!(
        project::save_text(&world).expect("document after refusal"),
        before,
        "a refused load leaves every singleton and entity"
    );
}

#[test]
fn a_refused_load_keeps_the_callers_world() {
    refused_setup_keeps_world("workholding_max_rpm", json!(-1.0), "workholding maximum");
}

#[test]
fn an_unknown_work_offset_keeps_the_world() {
    refused_setup_keeps_world("work_offset", json!("G60"), "picks unknown work offset");
}

#[test]
fn a_non_rigid_alignment_keeps_the_world() {
    let skewed = json!({"translation": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0, 0.0]});
    refused_setup_keeps_world("part_alignment", skewed, "not a rigid transform");
}

#[test]
fn an_impossible_machine_keeps_the_world() {
    let machine = json!({"path": "M.mch", "machine": {"spindle_max": -1.0}});
    refused_setup_keeps_world("machine", machine, "cannot be meant");
}

#[test]
fn an_unknown_stock_source_keeps_the_world() {
    refused_setup_keeps_world("stock_source", json!("elsewhere"), "no stock source");
}

#[test]
fn bad_post_options_keep_the_world() {
    let options = json!({"threading": "bogus", "skip_stops": false, "per_op_files": false});
    refused_setup_keeps_world("post_options", options, "unknown threading output");
}

#[test]
fn properties_of_an_unknown_post_keep_the_world() {
    let properties = json!({"builtin:NoSuchPost": {"x": 1}});
    refused_setup_keeps_world("post_properties", properties, "not in the registry");
}

#[test]
fn a_bad_sheet_job_keeps_the_world() {
    let sheet = json!({
        "length": 0.0, "width": 100.0, "thickness": 10.0, "z_zero": "top",
        "xy_zero": "front_left", "allowance": 0.0, "clamp_clearance": 0.0
    });
    refused_setup_keeps_world("sheet_job", sheet, "sheet length");
}

#[test]
fn a_far_trunnion_pivot_keeps_the_world() {
    refused_setup_keeps_world("trunnion_pivot", json!([0.0, 0.0, 200000.0]), "trunnion A pivot");
}

#[test]
fn corrupt_probe_results_keep_the_world() {
    let face = json!({
        "stepover": 1.0, "clearance_z": 5.0, "cut_z": -1.0,
        "feed": 500.0, "plunge_feed": 100.0, "climb": false
    });
    let entity = json!({
        "name": "BrokenOp",
        "translation": [0.0, 0.0, 0.0],
        "kind": "operation",
        "operation": {
            "tool": "T",
            "src": "stock",
            "params": {"face": face},
            "probe_results": {"units": "furlong", "file": "trip.log", "entries": []}
        }
    });
    refused_load_keeps_world(entity, "BrokenOp", "probe results state unknown unit");
}

#[test]
fn a_far_swing_pivot_keeps_the_world() {
    refused_setup_keeps_world("wcs_from_pivot", json!([0.0, 0.0, 200000.0]), "from the rotary pivot");
}
