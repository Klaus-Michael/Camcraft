//! #6594 (S1b): a STEP model's B-rep face table rides the project file under
//! the optional key `brep_faces`, with no version step. It saves and loads
//! equal (the box and the interface plate). A key that does not read, does
//! not tile the facets, has lists that do not agree, states a chord coarser
//! than its model's, or has a vertex off its face is dropped with a load
//! note that names the model, and the file still opens. A file without the
//! key, or with a `null` key, opens as before; an older reader ignores the
//! key; a model group row with the key is refused by name; and the undo and
//! redo of an update and of a delete keep the table the file holds.
//! Provenance: our own pins over our own laws; the fixtures are `box.step`
//! and the public interface plate.

use std::path::Path;
use std::sync::Arc;

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::brep_faces;
use camcraft_app::commands::{CreateModelGroup, DeleteEntity, DuplicateModel, History, ImportModel, UpdateModel};
use camcraft_app::geometry::brep_faces::BrepFaces;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::project;
use camcraft_app::world::new_world;

const PART: &str = "part";

fn box_import(name: &str) -> ImportModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/box.step");
    ImportModel::new(&path).expect("box.step imports").renamed(name)
}

fn box_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, box_import(PART));
    (world, history)
}

fn saved(world: &World, tag: &str) -> Value {
    let path = std::env::temp_dir().join(format!("camcraft-6594-{tag}-{}.camproj", std::process::id()));
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);
    serde_json::from_str(&text).expect("json")
}

fn row<'a>(doc: &'a mut Value, name: &str) -> &'a mut Value {
    doc["entities"]
        .as_array_mut()
        .and_then(|rows| rows.iter_mut().find(|r| r["name"] == name))
        .expect("the row")
}

fn opened(doc: &Value) -> World {
    let world = new_world();
    project::open(&world, &serde_json::to_string(doc).expect("json")).expect("the project opens");
    world
}

/// Open `doc` and return the world with its load notes.
fn opened_noted(doc: &Value) -> (World, Vec<String>) {
    let world = new_world();
    let notes = project::open_noted(&world, &serde_json::to_string(doc).expect("json")).expect("the project opens");
    (world, notes)
}

/// The load notes that drop the table of `name`.
fn drop_notes(notes: &[String], name: &str) -> usize {
    notes.iter().filter(|n| n.contains(&format!("model '{name}'")) && n.contains("B-rep face table")).count()
}

fn table(world: &World, name: &str) -> Option<Arc<BrepFaces>> {
    brep_faces::of(world, &model::find_by_name(world, name)?)
}

fn facet_count(world: &World, name: &str) -> Option<usize> {
    let entity = model::find_by_name(world, name)?;
    model::facets_of(world, &entity).map(|f| f.len())
}

#[test]
fn the_table_saves_and_loads_equal() {
    let (world, _history) = box_world();
    let original = table(&world, PART).expect("the import landed a table");
    let mut doc = saved(&world, "equal");
    let key = row(&mut doc, PART).get("brep_faces").cloned().expect("the table is saved under its key");
    assert!(key["faces"].as_array().is_some_and(|f| f.len() == 6), "the box has six faces");
    let (fresh, notes) = opened_noted(&doc);
    assert_eq!(drop_notes(&notes, PART), 0, "a good table gives no note: {notes:?}");
    let loaded = table(&fresh, PART).expect("the table loads with the facets");
    assert_eq!(*loaded, *original, "the loaded table equals the saved table");
    assert_eq!(saved(&fresh, "equal-again")["entities"], doc["entities"], "a second save writes the same rows");
}

/// The public interface plate (cylinders; 117k facets, `mcp::model_brep`) is the model
/// the table is for: its table must pass the load check, not only the box.
#[test]
fn the_interface_plate_table_saves_and_loads_equal() {
    let world = new_world();
    let mut history = History::default();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    history.execute(&world, ImportModel::new(&path).expect("the plate imports").renamed(PART));
    let original = table(&world, PART).expect("the import landed a table");
    let doc = saved(&world, "plate");
    let (fresh, notes) = opened_noted(&doc);
    assert_eq!(drop_notes(&notes, PART), 0, "the plate's table passes the load check: {notes:?}");
    assert_eq!(*table(&fresh, PART).expect("the table loads"), *original, "the loaded table equals the saved table");
}

#[test]
fn a_key_that_does_not_read_is_dropped_and_the_file_opens() {
    let (world, _history) = box_world();
    let doc = saved(&world, "corrupt");
    let good = doc["entities"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["name"] == PART))
        .map(|r| r["brep_faces"].clone())
        .expect("key");
    let mut no_ranges = good.clone();
    no_ranges.as_object_mut().expect("object").remove("ranges");
    let mut bad_tag = good.clone();
    bad_tag["faces"][0]["surface"] = json!({ "type": "torus_of_doom" });
    let mut past_u32 = good.clone();
    past_u32["ranges"][0][2] = json!(5_000_000_000_u64);
    let cases = [
        ("a string", json!("brep")),
        ("a number", json!(7)),
        ("unknown shape", json!({ "faces": [] })),
        ("missing ranges", no_ranges),
        ("unknown surface type", bad_tag),
        ("face past u32", past_u32),
    ];
    for (case, bad) in cases {
        let mut d = doc.clone();
        row(&mut d, PART)["brep_faces"] = bad;
        let (fresh, notes) = opened_noted(&d);
        assert!(table(&fresh, PART).is_none(), "{case}: dropped, never trusted");
        assert_eq!(drop_notes(&notes, PART), 1, "{case}: one load note names the model: {notes:?}");
        assert_eq!(facet_count(&fresh, PART), Some(12), "{case}: the model loads as before");
    }
}

#[test]
fn a_table_that_does_not_tile_or_fit_the_facets_is_dropped_at_load() {
    let (world, _history) = box_world();
    let doc = saved(&world, "check");
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let key = |d: &Value| d["entities"].as_array().and_then(|r| r.iter().find(|r| r["name"] == PART)).map(|r| r["brep_faces"].clone()).expect("key");
    let good = key(&doc);
    let mut short = good.clone();
    short["ranges"].as_array_mut().expect("ranges").pop();
    cases.push(("ranges cut short", short));
    let mut gap = good.clone();
    gap["ranges"][0][1] = json!(0);
    cases.push(("an empty range", gap));
    let mut face_out = good.clone();
    face_out["ranges"][0][2] = json!(99);
    cases.push(("a range names a face not in the table", face_out));
    let mut edge_out = good.clone();
    edge_out["faces"][0]["edges"] = json!([9999]);
    cases.push(("a face names an edge not in the table", edge_out));
    // Move the plane of face 0 half a millimetre off its facets: tiles still, vertices do not fit.
    let mut off = good.clone();
    let face = good["faces"][0]["surface"].clone();
    assert_eq!(face["type"], "plane", "face 0 of the box is a plane");
    let origin = face["origin"].as_array().expect("origin").iter().map(|v| v.as_f64().expect("number") + 0.5).collect::<Vec<_>>();
    off["faces"][0]["surface"]["origin"] = json!(&origin);
    cases.push(("a plane half a millimetre off its facets", off));
    // A plane with no direction is refused, not skipped by the vertex check.
    let mut no_normal = good.clone();
    no_normal["faces"][0]["surface"]["normal"] = json!([0.0, 0.0, 0.0]);
    cases.push(("a plane with a zero normal", no_normal));
    let mut body_out = good.clone();
    body_out["bodies"][0]["facets"] = json!([0, 13]);
    cases.push(("a body span past the facets", body_out));
    // The lists the lookups trust (`binary_search`) must rise and agree both ways.
    let mut unsorted = good.clone();
    let mut edges = good["faces"][0]["edges"].as_array().expect("edges").clone();
    assert!(edges.len() > 1, "face 0 of the box has more than one edge");
    edges.reverse();
    unsorted["faces"][0]["edges"] = json!(edges);
    cases.push(("a face lists its edges out of order", unsorted));
    let mut one_way = good.clone();
    one_way["faces"][0]["edges"].as_array_mut().expect("edges").remove(0);
    cases.push(("an edge lists a face that does not list it", one_way));
    let mut tol = good.clone();
    tol["edges"][0]["tolerance"] = json!(-1.0);
    cases.push(("an edge with a negative tolerance", tol));
    // A file must not widen the vertex check by a chord of its own: a huge
    // chord on a plane half a millimetre off is still dropped.
    let mut wide = good.clone();
    wide["chord_mm"] = json!(1.0e9);
    wide["faces"][0]["surface"]["origin"] = json!(origin);
    cases.push(("a huge chord on a plane half a millimetre off", wide));
    let mut coarser = good.clone();
    coarser["chord_mm"] = json!(good["chord_mm"].as_f64().expect("chord") * 2.0);
    cases.push(("a chord coarser than the model was meshed at", coarser));
    for (case, bad) in cases {
        let mut d = doc.clone();
        row(&mut d, PART)["brep_faces"] = bad;
        let (fresh, notes) = opened_noted(&d);
        assert!(table(&fresh, PART).is_none(), "{case}: dropped at load");
        assert_eq!(drop_notes(&notes, PART), 1, "{case}: one load note names the model: {notes:?}");
        assert_eq!(facet_count(&fresh, PART), Some(12), "{case}: the model still opens");
    }
    // The untouched key still loads: the cases above fail for their own reason.
    assert!(table(&opened(&doc), PART).is_some());
}

#[test]
fn a_table_for_other_facets_is_dropped_at_load() {
    // The table of the box on a model of another size: the ranges tile 12
    // facets, but the vertices are not on the planes.
    let (world, _history) = box_world();
    let mut doc = saved(&world, "other");
    let key = row(&mut doc, PART)["brep_faces"].clone();
    let big = new_world();
    let mut history = History::default();
    history.execute(&big, ImportModel::from_mesh(PART, cube(Point3::ZERO, Point3::new(200.0, 300.0, 400.0))));
    let mut plain = saved(&big, "other-plain");
    assert!(row(&mut plain, PART).get("brep_faces").is_none(), "a plain mesh saves no key");
    row(&mut plain, PART)["brep_faces"] = key;
    let (fresh, notes) = opened_noted(&plain);
    assert_eq!(facet_count(&fresh, PART), Some(12));
    assert!(table(&fresh, PART).is_none(), "a table never speaks for facets it does not fit");
    assert_eq!(drop_notes(&notes, PART), 1, "{notes:?}");
}

#[test]
fn an_old_file_without_the_key_opens_unchanged() {
    let (world, _history) = box_world();
    let mut doc = saved(&world, "old");
    let had = row(&mut doc, PART).as_object_mut().expect("row").remove("brep_faces");
    assert!(had.is_some(), "the file had the key before it was removed");
    let (fresh, notes) = opened_noted(&doc);
    assert_eq!(facet_count(&fresh, PART), Some(12), "the model opens");
    assert!(table(&fresh, PART).is_none(), "and has no table");
    assert_eq!(drop_notes(&notes, PART), 0, "no key, no note: {notes:?}");
    assert!(row(&mut saved(&fresh, "old-again"), PART).get("brep_faces").is_none(), "no table, no key on the next save");
}

#[test]
fn a_model_without_a_table_saves_no_key() {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh(PART, cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))));
    assert!(row(&mut saved(&world, "plain"), PART).get("brep_faces").is_none());
}

/// An older build has no `brep_faces` field, so for it the key is an unknown
/// key of the entity row. We cannot run an older build here. The nearest
/// honest check: this build opens a file whose rows carry keys it does not
/// know (so `EntityDto` does not deny unknown keys), and a file with the key
/// removed - the older build's view of the same file - opens to the same
/// facets.
#[test]
fn an_older_reader_ignores_the_key() {
    let (world, _history) = box_world();
    let mut doc = saved(&world, "older");
    row(&mut doc, PART)["a_key_of_a_later_build"] = json!({ "any": ["shape"] });
    let unknown = opened(&doc);
    assert_eq!(facet_count(&unknown, PART), Some(12), "an unknown key on an entity row does not refuse the file");
    let mut older_view = doc.clone();
    let removed = row(&mut older_view, PART).as_object_mut().expect("row").remove("brep_faces");
    assert!(removed.is_some());
    let older = opened(&older_view);
    let (a, b) = (model::find_by_name(&unknown, PART).expect("part"), model::find_by_name(&older, PART).expect("part"));
    assert_eq!(model::facets_of(&unknown, &a).as_deref(), model::facets_of(&older, &b).as_deref(), "the key changes no facet");
}

#[test]
fn undo_and_redo_keep_the_table_a_file_holds() {
    let (world, _history) = box_world();
    let doc = saved(&world, "undo");
    let world = opened(&doc);
    let mut history = History::default();
    let first = table(&world, PART).expect("loaded table");
    let key = |w: &World, tag: &str| row(&mut saved(w, tag), PART).get("brep_faces").cloned();
    assert_eq!(key(&world, "undo-0"), row(&mut doc.clone(), PART).get("brep_faces").cloned());

    // A delete and its undo.
    history.execute(&world, DeleteEntity::new(&world, PART).expect("delete"));
    assert!(table(&world, PART).is_none());
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("back")), "the undo of a delete brings the loaded table back");
    assert!(key(&world, "undo-1").is_some(), "and it saves again");
    assert!(history.redo(&world));
    assert!(table(&world, PART).is_none());
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("back again")));

    // An update to a new table, its undo and its redo.
    let fresh = box_import(PART);
    let (mesh, new_table) = (fresh.mesh().clone(), fresh.brep_faces());
    history.execute(&world, UpdateModel::new(&world, PART, mesh).expect("update").with_brep_faces(new_table));
    let second = table(&world, PART).expect("the update lands its table");
    assert!(!Arc::ptr_eq(&first, &second));
    assert!(history.undo(&world));
    assert!(Arc::ptr_eq(&first, &table(&world, PART).expect("old")), "undo: the loaded table");
    assert_eq!(key(&world, "undo-2"), key(&opened(&doc), "undo-3"));
    assert!(history.redo(&world));
    assert!(Arc::ptr_eq(&second, &table(&world, PART).expect("new")), "redo: the new table");

    // A duplicate of a loaded model carries the table, and the copy saves it.
    history.execute(&world, DuplicateModel::new(&world, PART, Some("copy")).expect("duplicate"));
    assert!(table(&world, "copy").is_some());
    assert!(row(&mut saved(&world, "undo-4"), "copy").get("brep_faces").is_some(), "the copy saves the key");
}

#[test]
fn a_null_key_opens_like_no_key() {
    let (world, _history) = box_world();
    let mut doc = saved(&world, "null");
    row(&mut doc, PART)["brep_faces"] = Value::Null;
    let (fresh, notes) = opened_noted(&doc);
    assert_eq!(facet_count(&fresh, PART), Some(12), "the model opens");
    assert!(table(&fresh, PART).is_none(), "and has no table");
    assert_eq!(drop_notes(&notes, PART), 0, "null is no key, so no note: {notes:?}");
}

#[test]
fn a_model_group_row_with_the_key_is_refused_by_name() {
    let (world, mut history) = box_world();
    history.execute(&world, CreateModelGroup::new(&world, None, &[PART.to_string()]).expect("group"));
    let mut doc = saved(&world, "group");
    let key = row(&mut doc, PART)["brep_faces"].clone();
    let group = doc["entities"]
        .as_array()
        .and_then(|rows| rows.iter().find_map(|r| r["name"].as_str().filter(|n| n.starts_with("ModelGroup")).map(str::to_string)))
        .expect("the group row");
    // Without the key the file opens: the refusal below is the key's.
    let _ = opened(&doc);
    row(&mut doc, &group)["brep_faces"] = key;
    let err = project::open(&new_world(), &serde_json::to_string(&doc).expect("json")).expect_err("a group row carries no table");
    let text = err.to_string();
    assert!(text.contains(&group) && text.contains("is a model group"), "refused by name: {text}");
}

#[test]
fn a_model_of_unknown_fidelity_lands_no_table() {
    // Its chord is not known, so no chord can bound the vertex check.
    let (world, _history) = box_world();
    let mut doc = saved(&world, "unknown");
    row(&mut doc, PART)["fidelity_unknown"] = json!(true);
    let (fresh, notes) = opened_noted(&doc);
    assert_eq!(facet_count(&fresh, PART), Some(12), "the model opens");
    assert!(table(&fresh, PART).is_none(), "with no table");
    assert_eq!(drop_notes(&notes, PART), 1, "and one note says why: {notes:?}");
}

#[test]
fn a_chord_within_a_nanometre_of_the_models_lands_and_one_past_it_does_not() {
    // The box is meshed at the importer's chord cap, and its table states it.
    let (world, _history) = box_world();
    let doc = saved(&world, "slack");
    let chord = doc["entities"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["name"] == PART))
        .and_then(|r| r["brep_faces"]["chord_mm"].as_f64())
        .expect("chord");
    for (extra, lands) in [(0.5e-9, true), (2.0e-9, false)] {
        let mut d = doc.clone();
        row(&mut d, PART)["brep_faces"]["chord_mm"] = json!(chord + extra);
        let (fresh, notes) = opened_noted(&d);
        assert_eq!(table(&fresh, PART).is_some(), lands, "chord + {extra} mm: {notes:?}");
        assert_eq!(drop_notes(&notes, PART), usize::from(!lands), "chord + {extra} mm: {notes:?}");
    }
}
