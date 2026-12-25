//! #6374 (S6b): the callout clause reads what the post writes. A copy of a
//! pattern folder, a stated bottom and the floor of a thread mill can each take
//! a tool into another replaced thread than the hole list says.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.

use camcraft_app::operation::OpParams;
use camcraft_app::thread_callouts_cmd::EditThreadCallouts;
use camcraft_app::{model, thread_callout_ops};
use serde_json::json;

use camcraft_app::commands::ImportModel;
use camcraft_app::modeled_threads::{self, Read};

use super::thread_callout_ops::{Job, X};

/// A second plate "partB", 50 mm to the right, with its M6x1 (at x 60) replaced.
fn second_plate(job: &mut Job) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/thread_plate.step");
    job.h.execute(&job.world, ImportModel::new(&path).expect("the plate reads").renamed("partB"));
    let e = model::find_by_name(&job.world, "partB").expect("the model");
    let Read::Record { record, .. } = modeled_threads::read(&job.world, &e) else { panic!("a record") };
    let m6 = record.threads.iter().find(|t| (t.found.axis_origin[0] - 10.0).abs() < 0.01).expect("the M6").id;
    EditThreadCallouts::replace(&job.world, "partB", &[m6]).expect("replaced").run(&mut job.h, &job.world);
    job.ok("move_model", json!({ "name": "partB", "position": [50.0, 0.0, 0.0] }));
}

/// The copy of a tap that stands in the M6 of ANOTHER part is held, as an operation of the part is.
#[test]
fn a_cut_into_the_replaced_thread_of_another_part_is_held_by_name() {
    let mut job = Job::new();
    job.replace();
    second_plate(&mut job);
    job.op("Drill", "DR-0680", "Open");
    job.op("Drill", "TAP-M8", "Tap");
    assert!(job.held().is_empty(), "{:?}", job.held());
    job.ok("create_pattern_folder", json!({ "members": ["Open", "Tap"], "order": "by_tool",
        "pattern": { "type": "linear", "dir": [1.0, 0.0], "count": 2, "spacing": 34.0 } }));
    let why = job.held().join("\n");
    assert!(why.contains("Tap: cuts a 8.000 x 1.2500 mm") && why.contains("(60.000, 12.000") && why.contains("'partB'") && why.contains("is M6x1"), "{why}");
    assert!(job.post("copy").expect_err("held").contains("is M6x1"));
}

#[test]
fn an_operation_that_lists_a_hole_in_another_part_is_held_by_name() {
    let mut job = Job::new();
    job.replace();
    second_plate(&mut job);
    job.ok("add_operation", json!({ "kind": "Drill", "tool": "TAP-M8", "source": "part", "name": "Far", "params": {
        "holes": [{ "xy": [60.0, 12.0], "radius": 3.4, "entry_z": 5.0, "floor_z": 0.0, "through": true }], "top_z": 8.0, "bottom_z": 0.0 } }));
    let why = job.held().join("\n");
    assert!(why.contains("Far: cuts") && why.contains("'partB'") && why.contains("is M6x1"), "{why}");
}

/// The tap is right at its own place. Its copy stands on the M6x1.
#[test]
fn a_pattern_copy_on_another_callout_is_held_by_name() {
    let mut job = Job::new();
    job.replace_all();
    job.op("Drill", "DR-0680", "Open");
    job.op("Drill", "TAP-M8", "Tap");
    assert!(job.held().is_empty(), "{:?}", job.held());
    for order in ["by_tool", "by_part"] {
        let folder = job.ok("create_pattern_folder", json!({ "members": ["Open", "Tap"], "order": order,
            "pattern": { "type": "linear", "dir": [-1.0, 0.0], "count": 2, "spacing": 16.0 } }));
        let why = job.held();
        assert_eq!(why.len(), 1, "{order}: {why:?}");
        assert!(why[0].contains("Tap: cuts a 8.000 x 1.2500 mm") && why[0].contains("(10.000, 12.000") && why[0].contains("is M6x1"), "{order}: {why:?}");
        assert!(job.post("copy").expect_err("held").contains("is M6x1"));
        // A folder without copies posts the members once.
        let key = folder["key"].as_str().expect("a key").to_owned();
        job.ok("edit_pattern_folder", json!({ "name": key, "suppressed": true }));
        assert!(job.held().is_empty(), "{order}: {:?}", job.held());
        job.ok("delete_pattern_folder", json!({ "name": key }));
    }
}

/// The hole list says Z 7 to 6, over the part. The stated bottom takes the tap through.
#[test]
fn a_tap_that_a_stated_bottom_takes_into_the_thread_is_held_by_name() {
    let mut job = Job::new();
    job.replace();
    job.op("Drill", "DR-0680", "Open");
    job.ok("edit_tool", json!({ "name": "TAP-M8", "patch": { "thread_hand": "left" } }));
    job.ok("add_operation", json!({ "kind": "Drill", "tool": "TAP-M8", "source": "part", "name": "Tap", "params": {
        "holes": [{ "xy": [X, 12.0], "radius": 3.4, "entry_z": 7.0, "floor_z": 6.0, "through": false }], "top_z": 8.0, "bottom_z": 0.0 } }));
    let why = job.held().join("\n");
    assert!(why.contains("left-hand thread") && why.contains("is M8x1.25"), "{why}");
    assert!(job.post("deep").is_err());
    job.ok("edit_operation", json!({ "name": "Tap", "params": { "bottom_z": 6.0 } }));
    assert!(job.held().is_empty(), "it stops over the part: {:?}", job.held());
}

/// The floor of a thread mill is the stated bottom too.
#[test]
fn a_thread_mill_that_a_stated_bottom_takes_into_the_thread_is_held_by_name() {
    let mut job = Job::new();
    job.replace();
    job.op("Drill", "DR-0680", "Open");
    job.ok("add_operation", json!({ "kind": "Thread", "tool": "TM-0600-P125", "source": "part", "name": "Mill", "params": { "hand": "left",
        "holes": [{ "xy": [X, 12.0], "radius": 3.3234375, "entry_z": 7.0, "floor_z": 6.0, "through": false }], "top_z": 8.0, "bottom_z": 1.0 } }));
    let why = job.held().join("\n");
    assert!(why.contains("left-hand thread") && why.contains("is M8x1.25"), "{why}");
}

#[test]
fn a_second_pick_on_a_replaced_thread_is_the_same_hole() {
    let mut job = Job::new();
    job.replace();
    job.op("Thread", "TM-0600-P125", "Mill");
    // On the wall that the model shows, but off the nominal radius by more than a pick forgives.
    let (failed, why) = job.call("add_picked_hole", json!({ "name": "Mill", "at": [X + 3.55, 12.0, 2.5] }));
    assert!(failed && why.to_string().contains("already in the list as number 1"), "{why}");
    // Remove finds the same hole that Add finds, and takes it out.
    let (failed, why) = job.call("remove_picked_hole", json!({ "name": "Mill", "at": [X + 3.55, 12.0, 2.5] }));
    assert!(!failed, "{why}");
    let op = model::operation_of(&job.world, &model::find_by_name(&job.world, "Mill").expect("the operation")).expect("params");
    let OpParams::Thread { holes, .. } = op.params else { panic!("a Thread") };
    assert!(holes.is_empty(), "{holes:?}");
}

/// A model that is the raw stock only says nothing of the finished part.
#[test]
fn a_callout_of_the_raw_stock_is_not_the_callout_of_the_part() {
    let mut job = Job::new();
    job.replace();
    job.ok("duplicate_model", json!({ "name": "part" }));
    let copy = model::named_entities(&job.world).into_iter().find(|(n, e)| n != "part" && model::is_model(&job.world, e)).expect("the copy").0;
    job.ok("set_stock", json!({ "from_model": copy }));
    EditThreadCallouts::restore(&job.world, "part", &[job.m8]).expect("restored").run(&mut job.h, &job.world);
    job.ok("add_operation", json!({ "name": "Mill", "kind": "Thread", "tool": "TM-0600-P125", "source": "stock", "params": {
        "holes": [{ "xy": [X, 12.0], "radius": 3.4, "entry_z": 5.0, "floor_z": 0.0, "through": true }] } }));
    let radius = |job: &Job| {
        let op = model::operation_of(&job.world, &model::find_by_name(&job.world, "Mill").expect("the operation")).expect("params");
        let mut params = op.params.clone();
        if let OpParams::Thread { holes, .. } = &mut params {
            holes[0].radius = 3.4;
        }
        thread_callout_ops::take_thread_radii(&job.world, &op.src, None, &mut params);
        let OpParams::Thread { holes, .. } = &params else { panic!("a Thread") };
        holes[0].radius
    };
    assert!((radius(&job) - 3.323_437_5).abs() < 1e-9, "a second part with the callout: {}", radius(&job));
    job.ok("set_raw_stock_only", json!({ "on": true }));
    assert_eq!(radius(&job), 3.4, "the same model as raw stock only");
}

/// A left-hand tap in a right-hand M8 on a plate that is tilted 0.05 degrees about the bottom of
/// the hole: in the material the axis error is under 0.005 mm, whatever the R plane (the top_z of the operation) says.
#[test]
fn the_r_plane_does_not_hide_a_wrong_hand_tap_in_a_tilted_part() {
    for r_plane in [10.0, 125.0] {
        let mut job = Job::new();
        job.replace();
        job.ok("move_model", json!({ "name": "part", "position": [0.0, 4.569e-6, -0.010_472], "rotation": [4.363_323e-4, 0.0, 0.0, 0.999_999_904_8] }));
        job.ok("edit_tool", json!({ "name": "TAP-M8", "patch": { "thread_hand": "left" } }));
        job.ok("add_operation", json!({ "kind": "Drill", "tool": "TAP-M8", "source": "part", "name": "Tap", "params": {
            "holes": [{ "xy": [X, 12.0], "radius": 3.4, "entry_z": 5.0, "floor_z": 0.0, "through": true }],
            "top_z": r_plane, "bottom_z": 0.0, "clearance_z": r_plane + 5.0 } }));
        let why = job.held().join("\n");
        assert!(why.contains("left-hand thread") && why.contains("is M8x1.25"), "R plane {r_plane}: {why}");
    }
}
