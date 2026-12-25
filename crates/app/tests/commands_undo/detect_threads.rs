//! #6374 (S4): `detect_threads` scans the STEP text of a model again and
//! lands the record as one undo step; `detect_holes` says "threads not
//! checked" for a model with no record, and never reads that as "no
//! threads". A scan that would not stand on the facets of the model is
//! refused by name.
//! Provenance: our own pins over the repo's own plate fixture.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use camcraft_app::commands::{AlignPartToSetup, History, ImportModel, UpdateModel};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::mcp::answer_live;
use camcraft_app::modeled_threads::{Read, ThreadRecord, put_raw, raw, read};
use camcraft_geometry::thread_scan::{ScanState, ThreadScan};
use camcraft_app::model;
use camcraft_app::schema::Location;
use camcraft_app::thread_holes::{Named, named};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

static PLATE_IMPORT_COUNT: AtomicUsize = AtomicUsize::new(0);
static CACHED_PLATE: OnceLock<ImportModel> = OnceLock::new();

/// Shared read-only STEP import of `interface_plate_y.step` (#8679): imported
/// once per test binary so parallel tests do not re-parse the plate under load.
fn cached_plate() -> &'static ImportModel {
    CACHED_PLATE.get_or_init(|| {
        PLATE_IMPORT_COUNT.fetch_add(1, Ordering::Relaxed);
        let p: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testdata/models/plate/interface_plate_y.step");
        ImportModel::new(&p).expect("the plate reads")
    })
}

/// Fresh `ImportModel` built from the cached read-only plate import, under
/// `name`. Every field that `ImportModel::apply` writes is copied/cloned so
/// each test gets its own isolated world state.
pub(super) fn plate_import(name: &str) -> ImportModel {
    let base = cached_plate();
    ImportModel::from_mesh(name, base.mesh().clone())
        .with_fidelity(base.coarse_mm())
        .with_file_tolerance(base.file_tolerance())
        .with_coarse_cause(base.coarse_cause())
        .with_facet_budget(base.facet_budget())
        .with_hole(base.hole().map(str::to_owned))
        .with_step_source(base.step_source().map(str::to_owned))
        .with_source(base.source().cloned())
        .with_source_faces(base.source_faces())
        .with_brep_faces(base.brep_faces())
        .with_threads(base.threads())
}

/// One live tool call: whether it failed, and its answer (or its text).
fn call(world: &World, history: &mut History, name: &str, args: Value) -> (bool, Value) {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply: Value = serde_json::from_str(&answer_live(world, history, None, &line.to_string()).reply.expect("a reply")).expect("json");
    let failed = reply["result"]["isError"].as_bool().unwrap_or(true);
    let body = if failed { reply["result"]["content"][0]["text"].clone() } else { reply["result"]["structuredContent"].clone() };
    (failed, body)
}

/// The step that the reason names: the file is imported again over the model
/// of the same name (the live tool needs the user's approval for a path, so the
/// test runs the command that the tool runs).
fn import_again(world: &World, history: &mut History) {
    let next = cached_plate();
    let update = UpdateModel::new(world, "part", next.mesh().clone())
        .expect("update")
        .with_step_source(next.step_source().map(str::to_owned))
        .with_threads(next.threads());
    history.execute(world, update);
}

fn plate_without_record() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, plate_import("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    put_raw(&world, &e, None);
    assert!(matches!(read(&world, &e), Read::Missing));
    (world, h)
}

#[test]
fn detect_threads_lands_the_record_of_a_model_with_none_in_one_undo_step() {
    let (world, mut h) = plate_without_record();
    let (_, l) = call(&world, &mut h, "list_threads", json!({ "model": "part" }));
    assert_eq!(l["checked"], json!("not_checked"), "{l}");
    let (failed, d) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!((d["checked"].as_str(), d["ranges_valid"].as_bool()), (Some("complete"), Some(true)), "{d}");
    assert_eq!(d["threads"].as_array().map(Vec::len), Some(2), "{d}");
    assert_eq!(d["threads"][0]["label"], json!("M8x1.25"), "{d}");
    let e = model::find_by_name(&world, "part").expect("the model");
    assert!(raw(&world, &e).is_some());
    assert!(h.undo(&world), "one undo step");
    assert!(raw(&world, &e).is_none(), "undo puts back the model with no record");
    assert!(h.redo(&world));
    assert!(matches!(read(&world, &e), Read::Record { ranges_valid: true, .. }));
}

#[test]
fn detect_threads_refuses_a_model_whose_facets_differ_from_its_step_text() {
    let (world, mut h) = plate_without_record();
    h.execute(&world, UpdateModel::new(&world, "part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))).expect("update").keeping_fidelity());
    let e = model::find_by_name(&world, "part").expect("the model");
    put_raw(&world, &e, None);
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed, "{why}");
    assert!(why.as_str().is_some_and(|t| t.contains("differ from its STEP text")), "{why}");
    assert!(raw(&world, &e).is_none(), "a refusal lands nothing");
}

#[test]
fn detect_threads_refuses_by_name_what_it_cannot_scan() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))));
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "part" }));
    assert!(failed && why.as_str().is_some_and(|t| t.contains("no STEP text")), "{why}");
    let (failed, why) = call(&world, &mut h, "detect_threads", json!({ "model": "gone" }));
    assert!(failed && why.as_str().is_some_and(|t| t.contains("no model named")), "{why}");
}

#[test]
fn detect_holes_says_threads_not_checked_for_a_model_with_no_record() {
    let (world, mut h) = plate_without_record();
    let (failed, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    assert!(d["threads_reason"].as_str().is_some_and(|r| r.contains("not checked")), "{d}");
    assert_eq!(d["threads"], json!([]), "an empty list is not 'no threads': threads_checked says so: {d}");
    assert_eq!(d["hole_count"], json!(14), "{d}");
    let any_tag = d["groups"].as_array().into_iter().flatten().flat_map(|g| g["holes"].as_array().cloned().unwrap_or_default()).any(|h| h.get("modeled_thread").is_some());
    assert!(!any_tag, "no record, no tag: {d}");
}

#[test]
fn holes_name_no_thread_when_the_facet_ranges_are_void() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, plate_import("part"));
    let e = model::find_by_name(&world, "part").expect("the model");
    let same = camcraft_app::geometry::Mesh::from_shared(model::facets_of(&world, &e).expect("facets"));
    h.execute(&world, UpdateModel::new(&world, "part", same).expect("update").keeping_fidelity());
    assert!(matches!(read(&world, &e), Read::Record { ranges_valid: false, .. }));
    let (failed, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{d}");
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    assert!(d["threads_reason"].as_str().is_some_and(|r| r.contains("changed since the scan")), "{d}");
    assert_eq!(d["threads"], json!([]), "{d}");
    assert!(tag_states(&d).is_empty(), "no hole is named on a record that may be stale: {d}");
}

/// The hole tags of `detect_holes`: each tag's (state, cause), in answer order.
fn tag_states(d: &Value) -> Vec<(String, String)> {
    d["groups"].as_array().into_iter().flatten().flat_map(|g| g["holes"].as_array().cloned().unwrap_or_default()).filter_map(|h| h.get("modeled_thread").cloned()).map(|m| (m["state"].as_str().unwrap_or("").to_owned(), m["cause"].as_str().unwrap_or("").to_owned())).collect()
}

/// The plate whose two threads read as clean and replaceable ("ready").
fn plate_with_ready_threads() -> (World, History) {
    plate_with_record(ScanState::Complete)
}

/// The same, with a scan state that the caller names.
fn plate_with_record(state: ScanState) -> (World, History) {
    let world = new_world();
    let rec = cached_plate().threads().expect("the import scanned");
    let finds = rec
        .threads
        .iter()
        .map(|t| {
            let mut f = t.found.clone();
            f.not_replaceable = None;
            f.unverified.clear();
            f
        })
        .collect();
    let cmd = plate_import("part")
        .with_threads(Some(Arc::new(ThreadRecord::of_scan(&ThreadScan { state, assumed_mm: None, finds }))));
    let mut h = History::default();
    h.execute(&world, cmd);
    (world, h)
}

#[test]
fn a_model_update_that_changes_the_facets_names_no_hole_and_list_threads_says_not_replaceable() {
    let (world, mut h) = plate_with_ready_threads();
    let (_, before) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(tag_states(&before), vec![("ready".to_owned(), String::new()); 2], "{before}");
    let e = model::find_by_name(&world, "part").expect("the model");
    let mut facets = model::facets_of(&world, &e).expect("facets").to_vec();
    facets.push(facets[0]);
    h.execute(&world, UpdateModel::new(&world, "part", Mesh::from_shared(Arc::from(facets))).expect("update").keeping_fidelity());
    assert!(matches!(read(&world, &e), Read::Record { ranges_valid: false, .. }));
    let (_, listed) = call(&world, &mut h, "list_threads", json!({ "model": "part" }));
    let (failed, after) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{after}");
    assert_eq!(after["threads_checked"], json!("not_checked"), "{after}");
    assert!(tag_states(&after).is_empty(), "no hole is named after a facet change: {after}");
    for t in listed["threads"].as_array().expect("threads") {
        assert_eq!((t["state"].as_str(), t["cause"].as_str()), (Some("not_replaceable"), Some("model changed since detection")), "{listed}");
    }
    assert!(h.undo(&world), "undo of the update");
    let (_, undone) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(tag_states(&undone), vec![("ready".to_owned(), String::new()); 2], "undo brings the first state back: {undone}");
}

#[test]
fn an_operation_of_a_model_with_no_record_says_threads_not_checked_and_names_no_hole() {
    let (world, mut h) = plate_without_record();
    let (failed, why) = call(&world, &mut h, "set_stock", json!({ "from_model": "part" }));
    assert!(!failed, "{why}");
    let (failed, why) = call(&world, &mut h, "add_tool", json!({ "catalog": "DR-0680" }));
    assert!(!failed, "{why}");
    let (failed, why) = call(&world, &mut h, "detect_holes", json!({ "model": "part", "create": [0], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    assert!(!failed, "{why}");
    let (failed, v) = call(&world, &mut h, "verify", json!({}));
    assert!(!failed, "{v}");
    let row = v["operations"].as_array().expect("rows").iter().find(|r| r["name"] == json!("Open")).expect("the row");
    let notes = row["modeled_thread_notes"].as_array().expect("the fact that threads are not checked");
    assert_eq!(notes.len(), 1, "{row}");
    assert_eq!(notes[0]["threads_checked"], json!("not_checked"), "{row}");
    assert!(notes[0].get("thread").is_none() && notes[0].get("hole").is_none(), "no thread is named: {row}");
}

#[test]
fn an_incomplete_scan_shows_no_ready_or_replaceable_row_anywhere() {
    // A STEP with one good solid and a second solid that the scan refused
    // keeps the finds of the good one and says not_checked. The record is
    // made by hand here: the repo has no STEP with a solid over the budget.
    let (world, mut h) = plate_with_record(ScanState::NotChecked("a solid is over the face budget".to_owned()));
    let (failed, l) = call(&world, &mut h, "list_threads", json!({ "model": "part" }));
    assert!(!failed, "{l}");
    assert_eq!(l["checked"], json!("not_checked"), "{l}");
    let rows = l["threads"].as_array().expect("threads");
    assert_eq!(rows.len(), 2, "{l}");
    for t in rows {
        assert_eq!((t["state"].as_str(), t["replaceable"].as_bool()), (Some("not_replaceable"), Some(false)), "{t}");
        assert!(t["cause"].as_str().is_some_and(|c| c.contains("threads not checked")), "{t}");
    }
    let (_, d) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(d["threads_checked"], json!("not_checked"), "{d}");
    assert!(tag_states(&d).is_empty(), "no hole is tagged by an incomplete scan: {d}");
    call(&world, &mut h, "set_stock", json!({ "from_model": "part" }));
    call(&world, &mut h, "add_tool", json!({ "catalog": "DR-0680" }));
    let (failed, why) = call(&world, &mut h, "detect_holes", json!({ "model": "part", "create": [0], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    assert!(!failed, "{why}");
    let (_, v) = call(&world, &mut h, "verify", json!({}));
    let row = v["operations"].as_array().expect("rows").iter().find(|r| r["name"] == json!("Open")).expect("the row");
    let notes = row["modeled_thread_notes"].as_array().expect("one note");
    assert_eq!((notes.len(), notes[0]["threads_checked"].as_str()), (1, Some("not_checked")), "{row}");
    assert!(notes[0]["note"].as_str().is_some_and(|n| n.contains("a solid is over the face budget")), "the operation says why: {row}");
}

#[test]
fn a_model_whose_holes_moved_after_the_scan_names_no_hole_and_its_operations_say_not_checked() {
    let (world, mut h) = plate_with_ready_threads();
    let (_, before) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert_eq!(tag_states(&before).len(), 2, "{before}");
    call(&world, &mut h, "set_stock", json!({ "from_model": "part" }));
    call(&world, &mut h, "add_tool", json!({ "catalog": "DR-0680" }));
    let group = before["groups"].as_array().into_iter().flatten().position(|g| g["holes"].as_array().is_some_and(|hs| hs.iter().any(|x| x.get("modeled_thread").is_some()))).expect("a group with a thread");
    let (failed, why) = call(&world, &mut h, "detect_holes", json!({ "model": "part", "create": [group], "operations": [{ "kind": "Drill", "tool": "DR-0680", "name": "Open" }] }));
    assert!(!failed, "{why}");
    let e = model::find_by_name(&world, "part").expect("the model");
    let moved: Vec<Triangle> = model::facets_of(&world, &e).expect("facets").iter().map(|t| {
        let to = |p: Point3| Point3::new(p.x + 5.0, p.y, p.z);
        Triangle::new(to(t.a), to(t.b), to(t.c))
    }).collect();
    h.execute(&world, UpdateModel::new(&world, "part", Mesh::from_shared(Arc::from(moved))).expect("update").keeping_fidelity());
    let (failed, after) = call(&world, &mut h, "detect_holes", json!({ "model": "part" }));
    assert!(!failed, "{after}");
    assert_eq!(after["threads_checked"], json!("not_checked"), "{after}");
    assert!(tag_states(&after).is_empty(), "the holes are 5 mm off the recorded axes: no name: {after}");
    let (_, v) = call(&world, &mut h, "verify", json!({}));
    let row = v["operations"].as_array().expect("rows").iter().find(|r| r["name"] == json!("Open")).expect("the row");
    let notes = row["modeled_thread_notes"].as_array().expect("one note");
    assert_eq!((notes.len(), notes[0]["threads_checked"].as_str()), (1, Some("not_checked")), "{row}");
    assert!(notes[0].get("thread").is_none(), "the operation names no thread either: {row}");
}

#[test]
fn cached_plate_import_is_reused_and_isolated_across_worlds() {
    let world_a = new_world();
    let mut ha = History::default();
    ha.execute(&world_a, plate_import("part"));
    let entity_a = model::find_by_name(&world_a, "part").expect("model in world_a");
    put_raw(&world_a, &entity_a, None);
    assert!(matches!(read(&world_a, &entity_a), Read::Missing));

    let world_b = new_world();
    let mut hb = History::default();
    hb.execute(&world_b, plate_import("part"));
    let entity_b = model::find_by_name(&world_b, "part").expect("model in world_b");
    assert!(matches!(read(&world_b, &entity_b), Read::Record { ranges_valid: true, .. }));
    assert_eq!(PLATE_IMPORT_COUNT.load(Ordering::Relaxed), 1, "plate is imported once per test binary");
}

#[path = "detect_threads_notes.rs"]
mod detect_threads_notes;
