//! #6374 (S3): the modeled threads of a STEP model ride the commands that
//! land facets. The import lands the record; delete and undo bring it back
//! as it sat; a duplicate copies it; an update from a file takes the record
//! of the new import (or drops the old one) and undo restores it; an update
//! that reshapes the same facets (a repair) keeps it with its facet ranges
//! void. Each find is matched to the thread tables, and the state word and
//! the cause follow plan 6.5. The record rides the project file, and a record
//! that is not valid is dropped at load, so the model reads as threads not
//! checked, never as no threads.
//! Provenance: our own pins over hand-made finds of an M8x1.25 thread.

use std::sync::Arc;

use camcraft_app::commands::{DeleteEntity, DuplicateModel, History, ImportModel, UpdateModel};
use camcraft_app::mcp::answer_live;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::modeled_threads::{ModeledThread, Read, ThreadRecord, raw, read};
use camcraft_app::project;
use camcraft_app::world::new_world;
use camcraft_app::{model, step_source};
use camcraft_geometry::thread_scan::{FoundThread, ScanHand, ScanState, ThreadScan};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

fn mesh() -> camcraft_app::geometry::Mesh {
    cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))
}

/// An M8x1.25 thread of 12 turns, through, cleanly measured.
fn thread() -> FoundThread {
    FoundThread {
        solid: 0,
        axis_origin: [5.0, 5.0, 0.0],
        axis_dir: [0.0, 0.0, 1.0],
        major_mm: 8.17,
        minor_mm: 6.78,
        bottom: 0.0,
        top: 15.0,
        through: true,
        ends: ["open".to_owned(), "open".to_owned()],
        pitch_mm: Some(1.25),
        starts: 1,
        hand: Some(ScanHand::Right),
        flank_deg: Some(60.0),
        turns: Some(12.0),
        root_width_mm: Some(0.16),
        crest_width_mm: Some(0.3),
        causes: Vec::new(),
        not_replaceable: None,
        unverified: Vec::new(),
        thread_facets: std::iter::once(0..4).collect(),
        end_facets: std::iter::once(4..6).collect(),
    }
}

fn record(finds: Vec<FoundThread>) -> Arc<ThreadRecord> {
    Arc::new(ThreadRecord::of_scan(&ThreadScan { state: ScanState::Complete, assumed_mm: None, finds }))
}

fn land(world: &World, history: &mut History, rec: Option<Arc<ThreadRecord>>) {
    let cmd = ImportModel::from_mesh("part", mesh())
        .with_step_source(Some("ISO-10303-21;".to_owned()))
        .with_threads(rec);
    history.execute(world, cmd);
}

fn entity(world: &World, name: &str) -> flecs_ecs::prelude::Entity {
    model::find_by_name(world, name).expect("the model")
}

/// The record and whether its facet ranges are true, or a word for the other reads.
fn seen(world: &World, name: &str) -> (&'static str, Option<(Arc<ThreadRecord>, bool)>) {
    match read(world, &entity(world, name)) {
        Read::NotStep => ("not_step", None),
        Read::Missing => ("missing", None),
        Read::Record { record, ranges_valid, .. } => ("record", Some((record, ranges_valid))),
    }
}

#[test]
fn an_import_lands_the_record_current_and_a_model_without_step_text_is_not_step() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread()])));
    let (word, rec) = seen(&world, "part");
    assert_eq!(word, "record");
    let (rec, valid) = rec.expect("a record");
    assert!(valid, "landed with its own facets");
    assert_eq!(rec.threads.len(), 1);
    assert_eq!(rec.threads[0].label, "M8x1.25");
    assert_eq!(rec.threads[0].state(), "ready");
    assert!(rec.threads[0].cause.is_empty());

    // STEP text and no record: threads not checked.
    let cmd = ImportModel::from_mesh("bare", mesh()).with_step_source(Some("ISO-10303-21;".to_owned()));
    h.execute(&world, cmd);
    assert_eq!(seen(&world, "bare").0, "missing");
    // No STEP text: nothing to scan.
    h.execute(&world, ImportModel::from_mesh("stl", mesh()));
    assert_eq!(seen(&world, "stl").0, "not_step");
}

#[test]
fn each_find_is_matched_to_the_tables_and_named_by_its_state() {
    let with = |edit: &dyn Fn(&mut FoundThread)| {
        let mut f = thread();
        edit(&mut f);
        ModeledThread::new(0, f)
    };
    let ok = with(&|_| {});
    assert_eq!((ok.label.as_str(), ok.state(), ok.cause.as_str()), ("M8x1.25", "ready", ""));

    let left = with(&|f| f.hand = Some(ScanHand::Left));
    assert_eq!((left.state(), left.cause.as_str()), ("left_hand", "left-hand thread"));
    assert!(left.label.ends_with("LH"), "{}", left.label);

    // Three turns of M5x0.8 read as M5x0.8 and No.10-32 UNF (plan 6.4).
    let two = with(&|f| {
        (f.pitch_mm, f.major_mm, f.minor_mm, f.turns) = (Some(0.8), 5.0, 4.134, Some(3.0));
    });
    assert_eq!(two.state(), "not_recognized");
    assert_eq!(two.label, "ambiguous: M5x0.8 or No.10-32 UNF");
    assert_eq!(two.cause, "not recognized: two or more standard sizes fit");

    let none = with(&|f| f.pitch_mm = Some(1.10));
    assert_eq!((none.state(), none.label.as_str()), ("not_recognized", "\u{d8}8.17 x 1.10, right-hand"));
    assert_eq!(none.cause, "not recognized: fits no standard size");

    let unverified = with(&|f| f.unverified = vec!["tapered thread".to_owned(), "partial thread".to_owned()]);
    assert_eq!((unverified.state(), unverified.cause.as_str()), ("not_verified", "not verified: tapered thread, partial thread"));

    // A class B2 reason beats the others.
    let cut = with(&|f| {
        f.not_replaceable = Some("cut by another feature".to_owned());
        f.unverified = vec!["partial thread".to_owned()];
        f.hand = Some(ScanHand::Left);
    });
    assert_eq!((cut.state(), cut.cause.as_str()), ("not_replaceable", "cut by another feature"));

    // No helix: no size to match, and no bore can be built.
    let bare = with(&|f| {
        (f.pitch_mm, f.hand, f.turns, f.flank_deg) = (None, None, None, None);
        f.not_replaceable = Some("thread profile not measured".to_owned());
    });
    assert_eq!((bare.state(), bare.label.as_str()), ("not_replaceable", "\u{d8}8.17, helix not measured"));
}

#[test]
fn a_delete_and_its_undo_bring_the_record_back_as_it_sat() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread(), thread()])));
    let before = raw(&world, &entity(&world, "part")).expect("a record");
    h.execute(&world, DeleteEntity::new(&world, "part").expect("delete"));
    assert!(model::find_by_name(&world, "part").is_none());
    assert!(h.undo(&world));
    let after = raw(&world, &entity(&world, "part")).expect("the record is back");
    assert_eq!((after.rev, after.len), (before.rev, before.len));
    assert_eq!(after.record, before.record);
    assert!(step_source::of(&world, &entity(&world, "part")).is_some());
    assert!(matches!(seen(&world, "part"), ("record", Some((_, true)))));
}

#[test]
fn a_duplicate_copies_the_record_and_a_stale_record_stays_stale_on_the_copy() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread()])));
    h.execute(&world, DuplicateModel::new(&world, "part", Some("copy")).expect("duplicate"));
    let (word, rec) = seen(&world, "copy");
    assert_eq!(word, "record");
    let (copied, valid) = rec.expect("a record");
    assert!(valid, "the copy has the same facets");
    assert_eq!(copied.threads.len(), 1);

    // A repair makes the source stale; its copy is stale too.
    h.execute(&world, UpdateModel::new(&world, "part", mesh()).expect("repair").keeping_fidelity());
    assert!(matches!(seen(&world, "part"), ("record", Some((_, false)))));
    h.execute(&world, DuplicateModel::new(&world, "part", Some("stale")).expect("duplicate"));
    assert!(matches!(seen(&world, "stale"), ("record", Some((_, false)))), "the ranges were void already");
    assert_eq!(seen(&world, "stale").1.expect("record").0.threads.len(), 1, "its zones stay");
}

#[test]
fn an_update_takes_the_record_of_the_new_import_and_undo_restores_the_old_one() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread()])));
    let two = record(vec![thread(), thread()]);
    let update = |rec: Option<Arc<ThreadRecord>>| {
        UpdateModel::new(&world, "part", mesh()).expect("update").with_step_source(Some("ISO-10303-21;".to_owned())).with_threads(rec)
    };
    h.execute(&world, update(Some(Arc::clone(&two))));
    let (rec, valid) = seen(&world, "part").1.expect("a record");
    assert!(valid && rec.threads.len() == 2, "the new import's record, true for its facets");
    assert!(h.undo(&world));
    let (rec, valid) = seen(&world, "part").1.expect("the old record");
    assert!(valid && rec.threads.len() == 1, "undo restores the old record and its stamp");
    assert!(h.redo(&world));
    assert_eq!(seen(&world, "part").1.expect("record").0.threads.len(), 2);

    // An update that states no record drops the old one: threads not checked.
    let mut h2 = History::default();
    h2.execute(&world, update(None));
    assert_eq!(seen(&world, "part").0, "missing");
    assert!(h2.undo(&world));
    assert_eq!(seen(&world, "part").1.expect("record").0.threads.len(), 2);
}

#[test]
fn an_update_that_keeps_the_fidelity_keeps_the_record_with_void_ranges_and_undo_makes_them_true_again() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread()])));
    h.execute(&world, UpdateModel::new(&world, "part", mesh()).expect("repair").keeping_fidelity());
    let (rec, valid) = seen(&world, "part").1.expect("the record stays");
    assert!(!valid, "other facets landed: the ranges are void");
    assert_eq!(rec.threads.len(), 1, "the zone stands");
    assert!(h.undo(&world));
    assert!(matches!(seen(&world, "part"), ("record", Some((_, true)))));
}

/// One live `list_threads` call against `world`; the answer must be a tool success.
fn listed(world: &World, history: &mut History) -> Value {
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_threads", "arguments": { "model": "part" } } });
    let reply: Value = serde_json::from_str(&answer_live(world, history, None, &line.to_string()).reply.expect("a reply")).expect("json");
    assert_eq!(reply["result"]["isError"], json!(false), "{reply}");
    reply["result"]["structuredContent"].clone()
}

#[test]
fn list_threads_says_a_thread_is_replaceable_only_while_its_ranges_are_true() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread()])));
    let l = listed(&world, &mut h);
    assert_eq!((l["checked"].as_str(), l["ranges_valid"].as_bool()), (Some("complete"), Some(true)), "{l}");
    let row = &l["threads"][0];
    assert_eq!((row["state"].as_str(), row["replaceable"].as_bool(), row["cause"].as_str()), (Some("ready"), Some(true), Some("")), "{row}");
    assert_eq!(row["fit"]["thread"]["name"], json!("M8x1.25"), "{row}");

    // Other facets landed (a repair): the zone stands, no thread is replaceable.
    h.execute(&world, UpdateModel::new(&world, "part", mesh()).expect("repair").keeping_fidelity());
    let l = listed(&world, &mut h);
    assert_eq!(l["ranges_valid"], json!(false), "{l}");
    let row = &l["threads"][0];
    assert_eq!((row["state"].as_str(), row["replaceable"].as_bool()), (Some("not_replaceable"), Some(false)), "{row}");
    assert_eq!(row["cause"], json!("model changed since detection"), "{row}");
    assert_eq!(row["label"], json!("M8x1.25"), "the zone and the match stand: {row}");
}

/// The project file of `world` as JSON.
fn saved(world: &World, tag: &str) -> Value {
    let path = std::env::temp_dir().join(format!("camcraft-6374-{tag}-{}.camproj", std::process::id()));
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);
    serde_json::from_str(&text).expect("json")
}

fn opened(doc: &Value) -> World {
    let world = new_world();
    project::open(&world, &doc.to_string()).expect("the project opens");
    world
}

fn part_row(doc: &mut Value) -> &mut Value {
    doc["entities"].as_array_mut().and_then(|rows| rows.iter_mut().find(|r| r["name"] == "part")).expect("the part's row")
}

#[test]
fn the_record_rides_the_project_file_stale_or_not_and_keeps_the_assumed_unit() {
    let world = new_world();
    let mut h = History::default();
    let scan = ThreadScan { state: ScanState::NotChecked("a sheet".to_owned()), assumed_mm: Some(25.4), finds: vec![thread(), thread()] };
    land(&world, &mut h, Some(Arc::new(ThreadRecord::of_scan(&scan))));
    let before = raw(&world, &entity(&world, "part")).expect("a record");
    let mut doc = saved(&world, "rides");
    let key = part_row(&mut doc)["modeled_threads"].clone();
    assert_eq!(key["threads"].as_array().map(Vec::len), Some(2), "{key}");
    assert_eq!((key["rev"].as_u64(), key["len"].as_u64()), (Some(before.rev), Some(12)), "{key}");
    assert_eq!((key["not_checked"].as_str(), key["assumed_mm"].as_f64()), (Some("a sheet"), Some(25.4)), "{key}");

    let fresh = opened(&doc);
    let back = raw(&fresh, &entity(&fresh, "part")).expect("the record came back");
    assert_eq!((back.rev, back.len), (before.rev, before.len));
    assert_eq!(back.record, before.record, "the same measurement, matched again");
    assert!(matches!(seen(&fresh, "part"), ("record", Some((_, true)))));

    // A stale record is saved as it sits and is still stale after the load.
    h.execute(&world, UpdateModel::new(&world, "part", mesh()).expect("repair").keeping_fidelity());
    let stale = opened(&saved(&world, "stale"));
    assert!(matches!(seen(&stale, "part"), ("record", Some((_, false)))));
    assert_eq!(seen(&stale, "part").1.expect("record").0.threads.len(), 2, "the zones stand");

    // A model with no record saves no key.
    let bare = new_world();
    let mut hb = History::default();
    land(&bare, &mut hb, None);
    assert!(part_row(&mut saved(&bare, "bare")).get("modeled_threads").is_none());
}

#[test]
fn a_record_that_is_not_valid_is_dropped_at_load_and_the_model_reads_as_not_checked() {
    let world = new_world();
    let mut h = History::default();
    land(&world, &mut h, Some(record(vec![thread(), thread()])));
    let doc = saved(&world, "tamper");
    type Edit = Box<dyn Fn(&mut Value)>;
    let long = |n: usize, v: Value| Value::Array(vec![v; n]);
    let cases: Vec<(&str, Edit)> = vec![
        ("number", Box::new(|m: &mut Value| m["threads"][0]["major_mm"] = json!("wide"))),
        ("axis", Box::new(|m: &mut Value| m["threads"][0]["axis_dir"] = json!([0.0, 0.0, 0.0]))),
        ("range", Box::new(|m: &mut Value| m["threads"][1]["thread_facets"] = json!([[0, 4_000_000_000_u64]]))),
        ("empty range", Box::new(|m: &mut Value| m["threads"][1]["end_facets"] = json!([[3, 3]]))),
        ("overlapping ranges", Box::new(|m: &mut Value| m["threads"][1]["end_facets"] = json!([[0, 2], [1, 3]]))),
        ("facet count overflow", Box::new(|m: &mut Value| {
            m["len"] = json!(usize::MAX);
            m["threads"][0]["thread_facets"] = json!([[0, usize::MAX], [0, usize::MAX]]);
        })),
        ("hand", Box::new(|m: &mut Value| m["threads"][0]["hand"] = json!("sideways"))),
        ("extra", Box::new(|m: &mut Value| m["future_key"] = json!(1))),
        ("extra find key", Box::new(|m: &mut Value| m["threads"][0]["future_key"] = json!(1))),
        ("unit", Box::new(|m: &mut Value| m["assumed_mm"] = json!(-1.0))),
        ("pitch", Box::new(|m: &mut Value| m["threads"][0]["pitch_mm"] = json!(-1.25))),
        ("starts", Box::new(|m: &mut Value| m["threads"][0]["starts"] = json!(65))),
        ("order", Box::new(|m: &mut Value| m["threads"][0]["major_mm"] = json!(3.0))),
        ("huge", Box::new(|m: &mut Value| m["threads"][0]["major_mm"] = json!(1.0e300))),
        ("extent", Box::new(|m: &mut Value| m["threads"][0]["top"] = json!(-5.0))),
        ("depth overflow", Box::new(|m: &mut Value| {
            m["threads"][0]["bottom"] = json!(-1.0e308);
            m["threads"][0]["top"] = json!(1.0e308);
        })),
        ("minor", Box::new(|m: &mut Value| m["threads"][0]["minor_mm"] = json!(0.0))),
        ("text", Box::new(|m: &mut Value| m["threads"][0]["causes"] = json!(["x".repeat(2000)]))),
        ("reason", Box::new(|m: &mut Value| m["not_checked"] = json!("y".repeat(20_000)))),
        ("many", Box::new(move |m: &mut Value| m["threads"] = long(4097, m["threads"][0].clone()))),
        ("causes", Box::new(move |m: &mut Value| m["threads"][0]["causes"] = long(4097, json!("z")))),
        ("unverified", Box::new(move |m: &mut Value| m["threads"][0]["unverified"] = long(4097, json!("z")))),
        ("ranges", Box::new(|m: &mut Value| {
            let ranges: Vec<_> = (0..4097).map(|i| [2 * i, 2 * i + 1]).collect();
            m["len"] = json!(2 * ranges.len());
            m["threads"][0]["end_facets"] = json!(ranges);
        })),
        ("not an object", Box::new(|m: &mut Value| *m = json!([1, 2, null, null, []]))),
        ("no list", Box::new(|m: &mut Value| drop(m.as_object_mut().map(|o| o.remove("threads"))))),
    ];
    for (tag, edit) in &cases {
        let mut d = doc.clone();
        edit(&mut part_row(&mut d)["modeled_threads"]);
        let w = opened(&d);
        assert_eq!(seen(&w, "part").0, "missing", "{tag}: a record that is not valid is dropped");
    }
    // The model reads as threads not checked over MCP, never as no threads.
    let mut d = doc.clone();
    part_row(&mut d)["modeled_threads"]["threads"][0]["axis_dir"] = json!([0.0, 0.0, 0.0]);
    let w = opened(&d);
    let mut hw = History::default();
    let l = listed(&w, &mut hw);
    assert_eq!(l["checked"], json!("not_checked"), "{l}");
    assert!(l["reason"].as_str().is_some_and(|r| r.starts_with("threads not checked")), "{l}");
    assert_eq!(l["threads"], json!([]), "{l}");
}

#[path = "detect_threads.rs"]
mod detect_threads; // #6374 S4: detect_threads and the not-checked word
#[path = "thread_callouts.rs"]
mod thread_callouts; // #6374 S6a: a modeled thread becomes a tap-drill bore
#[path = "thread_callout_ops.rs"]
mod thread_callout_ops; // #6374 S6a: the tap and the thread mill on that bore
#[path = "thread_callout_mill.rs"]
mod thread_callout_mill; // #6374 S6d: the thread mill on that bore, to the posted program
#[path = "thread_callout_state.rs"]
mod thread_callout_state; // #6374 S6a: a callout that the original does not prove, a fixture, an undo
#[path = "thread_callout_reach.rs"]
mod thread_callout_reach; // #6374 S6b: the copies and the true depth of a cut
#[path = "thread_callout_plain.rs"]
mod thread_callout_plain; // #6374 S6: the bore is a plain hole to each hole operation
