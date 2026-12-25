//! #6374 (S6a): a modeled thread is replaced with a bore at its tap-drill
//! size, and put back. The geometry always comes from the model before the
//! first replacement; a thread that is not certain is refused by name; the
//! project file keeps the way back.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`,
//! our own 5 mm plate with three through holes: M6x1 (x 10), M8x1.25 (x 26)
//! and a plain 6.8 mm hole (x 42).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use camcraft_app::commands::{DeleteEntity, DuplicateModel, History, ImportModel, RepairModel, SetStock, UpdateModel};
use camcraft_app::drilling::recognize;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::modeled_threads::{self, Read, ThreadRecord};
use camcraft_app::stock::StockShape;
use camcraft_app::thread_callouts::{self, Original};
use camcraft_app::thread_callouts_cmd::EditThreadCallouts;
use camcraft_app::world::new_world;
use camcraft_app::{brep_faces, model, posting, project, step_source};
use flecs_ecs::prelude::{Entity, World};
use serde_json::{Value, json};

pub(super) const PLATE: &str = "thread_plate.step";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate").join(name)
}

pub(super) fn import(name: &str) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let cmd = if name == "interface_plate_y.step" {
        super::detect_threads::plate_import("part")
    } else {
        ImportModel::new(&fixture(name)).expect("the plate reads").renamed("part")
    };
    h.execute(&world, cmd);
    (world, h)
}

pub(super) fn part(world: &World) -> Entity {
    model::find_by_name(world, "part").expect("the model")
}

pub(super) fn facets(world: &World) -> Arc<[Triangle]> {
    model::facets_of(world, &part(world)).expect("facets")
}

pub(super) fn record(world: &World) -> Arc<ThreadRecord> {
    match modeled_threads::read(world, &part(world)) {
        Read::Record { record, ranges_valid: true, .. } => record,
        other => panic!("a current record: {other:?}"),
    }
}

/// The id of the thread whose axis stands at `x`.
pub(super) fn at(world: &World, x: f64) -> u32 {
    record(world).threads.iter().find(|t| (t.found.axis_origin[0] - x).abs() < 0.01).expect("a thread there").id
}

pub(super) fn replace(world: &World, h: &mut History, ids: &[u32]) {
    EditThreadCallouts::replace(world, "part", ids).expect("replaced").run(h, world);
}

pub(super) fn restore(world: &World, h: &mut History, ids: &[u32]) {
    EditThreadCallouts::restore(world, "part", ids).expect("restored").run(h, world);
}

pub(super) fn bits(f: &[Triangle]) -> Vec<[u64; 9]> {
    f.iter().map(|t| [t.a.x, t.a.y, t.a.z, t.b.x, t.b.y, t.b.z, t.c.x, t.c.y, t.c.z].map(f64::to_bits)).collect()
}

/// The radius of the hole that the recogniser reads at `x`.
pub(super) fn bore_at(f: &[Triangle], x: f64) -> f64 {
    let holes = recognize(f);
    holes.iter().find(|h| (h.xy.x - x).abs() < 0.01).unwrap_or_else(|| panic!("no hole at {x}: {holes:?}")).radius
}

pub(super) fn labels(world: &World) -> Vec<String> {
    thread_callouts::of(world, &part(world)).map(|r| r.callouts.iter().map(|c| c.label()).collect()).unwrap_or_default()
}

#[test]
fn the_plate_holds_two_certain_threads() {
    let (world, _) = import(PLATE);
    let rec = record(&world);
    let mut got: Vec<(i64, &str, &str)> = rec.threads.iter().map(|t| (t.found.axis_origin[0].round() as i64, t.label.as_str(), t.state())).collect();
    got.sort_unstable();
    assert_eq!(got, [(10, "M6x1", "ready"), (26, "M8x1.25", "ready")]);
}

#[test]
fn a_replaced_thread_is_a_bore_at_the_tap_drill_size_and_one_undo_step() {
    let (world, mut h) = import(PLATE);
    let (before, rev, text) = (facets(&world), model::rev_of(&world, &part(&world)), step_source::of(&world, &part(&world)));
    let ids = [at(&world, 10.0), at(&world, 26.0)];
    let sig = model::geometry_signature(&world, &part(&world));
    replace(&world, &mut h, &ids);
    // A path made before the replacement is signed on the old facets: it must read as stale.
    assert_ne!(model::geometry_signature(&world, &part(&world)), sig, "the stamp of every operation on the model moves");
    let after = facets(&world);
    assert!((bore_at(&after, 10.0) - 2.5).abs() < 1e-6, "M6x1 is drilled 5.0: {}", bore_at(&after, 10.0));
    assert!((bore_at(&after, 26.0) - 3.4).abs() < 1e-6, "M8x1.25 is drilled 6.8: {}", bore_at(&after, 26.0));
    assert!((bore_at(&after, 42.0) - 3.4).abs() < 0.01, "the plain hole stays");
    assert_eq!(labels(&world), ["M6x1", "M8x1.25"]);
    assert_eq!(step_source::of(&world, &part(&world)), text, "the STEP text stays");
    assert!(brep_faces::of(&world, &part(&world)).is_none(), "the face table described the thread");
    assert!(thread_callouts::problems(&world).is_empty());
    let built = bits(&after);
    assert!(h.undo(&world), "one undo step");
    assert_eq!((bits(&facets(&world)), model::rev_of(&world, &part(&world))), (bits(&before), rev));
    assert!(labels(&world).is_empty() && brep_faces::of(&world, &part(&world)).is_some());
    assert_eq!(model::geometry_signature(&world, &part(&world)), sig, "undo gives the old stamp back");
    assert!(h.redo(&world));
    assert_eq!(bits(&facets(&world)), built);
}

#[test]
fn the_thread_that_stays_keeps_its_own_facets() {
    let (world, mut h) = import(PLATE);
    let m8 = at(&world, 26.0);
    replace(&world, &mut h, &[m8]);
    let (rec, after, m6) = (record(&world), facets(&world), at(&world, 10.0));
    let find = &rec.threads.iter().find(|t| t.id == m6).expect("the M6").found;
    assert!(!find.thread_facets.is_empty());
    for i in find.thread_facets.iter().cloned().flatten() {
        let t = after[i];
        for p in [t.a, t.b, t.c] {
            let r = (p.x - 10.0).hypot(p.y - 12.0);
            assert!(r > find.minor_mm / 2.0 - 0.02 && r < find.major_mm / 2.0 + 0.02, "facet {i} is on the thread: {r}");
        }
    }
}

#[test]
fn a_restore_builds_from_the_original_whatever_the_order() {
    let (world, mut h) = import(PLATE);
    let before = bits(&facets(&world));
    let (m6, m8) = (at(&world, 10.0), at(&world, 26.0));
    replace(&world, &mut h, &[m8]);
    let only_m8 = bits(&facets(&world));
    replace(&world, &mut h, &[m6]);
    restore(&world, &mut h, &[m6]);
    assert_eq!(bits(&facets(&world)), only_m8, "both threads share their end faces");
    assert_eq!(labels(&world), ["M8x1.25"]);
    restore(&world, &mut h, &[m8]);
    assert_eq!(bits(&facets(&world)), before, "nothing replaced is the model of the import");
    assert!(labels(&world).is_empty() && brep_faces::of(&world, &part(&world)).is_some());
    assert!(h.undo(&world));
    assert_eq!(bits(&facets(&world)), only_m8);
}

fn refused(world: &World, ids: &[u32]) -> String {
    let (before, record) = (facets(world), record(world));
    let why = EditThreadCallouts::replace(world, "part", ids).expect_err("refused").to_string();
    assert!(Arc::ptr_eq(&before, &facets(world)) && Arc::ptr_eq(&record, &self::record(world)), "a refusal changes nothing");
    why
}

#[test]
fn a_thread_that_is_not_certain_is_refused_by_name_and_takes_the_others_with_it() {
    let (world, left) = with_find(|f| f.hand = Some(camcraft_geometry::thread_scan::ScanHand::Left));
    let (mut h, m6) = (History::default(), at(&world, 10.0));
    let why = refused(&world, &[m6, left]);
    assert!(why.contains("M8x1.25 LH") && why.contains("left-hand"), "{why}");
    assert!(refused(&world, &[]).contains("no thread is named"));
    assert!(refused(&world, &[m6, m6]).contains("named twice"));
    assert!(refused(&world, &[77]).contains("no modeled thread 77"));
    replace(&world, &mut h, &[m6]);
    assert!(refused(&world, &[m6]).contains("replaced already"));
    let why = EditThreadCallouts::restore(&world, "part", &[left]).expect_err("not replaced").to_string();
    assert!(why.contains("is not replaced"), "{why}");
}

#[test]
fn a_thread_that_another_hole_cuts_is_refused_by_name() {
    let (world, _) = import("interface_plate_y.step");
    let why = refused(&world, &[0]);
    assert!(why.contains("M8x1.25") && why.contains("cut by another feature"), "{why}");
}

/// The plate with its M8 find changed by `edit`.
fn with_find(edit: impl Fn(&mut camcraft_geometry::thread_scan::FoundThread)) -> (World, u32) {
    let world = new_world();
    let cmd = ImportModel::new(&fixture(PLATE)).expect("the plate reads").renamed("part");
    let mut rec = (*cmd.threads().expect("a scan")).clone();
    let i = rec.threads.iter().position(|t| (t.found.axis_origin[0] - 26.0).abs() < 0.01).expect("the M8");
    let mut found = rec.threads[i].found.clone();
    edit(&mut found);
    rec.threads[i] = modeled_threads::ModeledThread::new(rec.threads[i].id, found);
    let id = rec.threads[i].id;
    let cmd = cmd.with_threads(Some(Arc::new(rec)));
    History::default().execute(&world, cmd);
    (world, id)
}

#[test]
fn a_wrong_pitch_a_partial_thread_and_an_unread_profile_are_refused() {
    let (world, id) = with_find(|f| f.pitch_mm = Some(1.1));
    assert!(refused(&world, &[id]).contains("fits no standard size"));
    let (world, id) = with_find(|f| f.unverified = vec!["partial thread".to_owned()]);
    assert!(refused(&world, &[id]).contains("partial thread"));
    let (world, id) = with_find(|f| f.through = false);
    assert!(refused(&world, &[id]).contains("blind"));
    let (world, id) = with_find(|f| f.root_width_mm = None);
    assert!(refused(&world, &[id]).contains("run detect_threads"));
    // The readouts state the same cause before the command is tried: one rule for both.
    let rec = record(&world);
    let unread = rec.threads.iter().find(|t| t.id == id).expect("the find");
    assert!(thread_callouts::replace_blocker(unread, true, None, false).is_some_and(|why| why.contains("run detect_threads")));
    // A find that claims another size than its facets hold: the checks of the plug refuse it.
    let (world, id) = with_find(|f| {
        (f.major_mm, f.minor_mm, f.pitch_mm) = (6.0, 4.917, Some(1.0));
    });
    assert!(refused(&world, &[id]).contains("cannot be replaced"));
    // A find that misses some of its facets leaves the hole open.
    let (world, id) = with_find(|f| {
        f.thread_facets.pop();
    });
    assert!(refused(&world, &[id]).contains("cannot be replaced"));
}

#[test]
fn a_repair_waits_for_the_restore_and_a_changed_model_is_refused() {
    let (world, mut h) = import(PLATE);
    let m6 = at(&world, 10.0);
    replace(&world, &mut h, &[m6]);
    let why = RepairModel::new(&world, "part", 0.001, 10).expect_err("refused").to_string();
    assert!(why.contains("restore them before a repair"), "{why}");
    // A new scan would state finds that these facets do not hold.
    let why = camcraft_app::detect_threads_cmd::DetectThreads::new(&world, "part", record(&world)).expect_err("refused").to_string();
    assert!(why.contains("restore them before a new scan"), "{why}");
    let (world, mut h) = import(PLATE);
    let mut f = facets(&world).to_vec();
    f.pop();
    h.execute(&world, UpdateModel::new(&world, "part", Mesh::from_facets(f)).expect("update").keeping_fidelity());
    let why = EditThreadCallouts::replace(&world, "part", &[m6]).expect_err("refused").to_string();
    assert!(why.contains("changed since its threads were detected"), "{why}");
}

#[test]
fn an_update_from_a_file_drops_the_callouts_and_undo_brings_them_back() {
    let (world, mut h) = import(PLATE);
    let m8 = at(&world, 26.0);
    replace(&world, &mut h, &[m8]);
    let next = ImportModel::new(&fixture(PLATE)).expect("the plate reads");
    let update = UpdateModel::new(&world, "part", next.mesh().clone()).expect("update").with_step_source(next.step_source().map(str::to_owned)).with_threads(next.threads());
    assert!(update.summary().contains("1 thread callout(s) removed"), "{}", update.summary());
    h.execute(&world, update);
    assert!(labels(&world).is_empty() && thread_callouts::problems(&world).is_empty());
    assert!(h.undo(&world));
    assert_eq!(labels(&world), ["M8x1.25"]);
}

#[test]
fn a_copy_a_delete_and_a_stock_of_the_model_follow() {
    let (world, mut h) = import(PLATE);
    let m8 = at(&world, 26.0);
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "part".to_owned() }, camcraft_app::schema::Location::default()).expect("a stock"));
    replace(&world, &mut h, &[m8]);
    let stock = model::named_entities(&world).into_iter().map(|(_, e)| e).find(|e| model::is_stock(&world, e)).expect("the stock");
    assert_eq!(bits(&model::facets_of(&world, &stock).expect("facets")), bits(&facets(&world)), "the stock holds the bore");
    let copy = DuplicateModel::new(&world, "part", None).expect("a copy");
    h.execute(&world, copy);
    let copied: Vec<String> = model::named_entities(&world).into_iter().filter(|(n, e)| n != "part" && model::is_model(&world, e)).map(|(n, _)| n).collect();
    let twin = model::find_by_name(&world, &copied[0]).expect("the copy");
    assert_eq!(thread_callouts::of(&world, &twin).map(|r| r.callouts.len()), Some(1));
    h.execute(&world, DeleteEntity::new(&world, &copied[0]).expect("a delete"));
    assert!(h.undo(&world));
    let twin = model::find_by_name(&world, &copied[0]).expect("the copy is back");
    assert_eq!(thread_callouts::of(&world, &twin).map(|r| r.callouts.len()), Some(1));
}

pub(super) fn saved(world: &World) -> Value {
    serde_json::from_str(&project::save_text(world).expect("saves")).expect("json")
}

pub(super) fn open(doc: &Value) -> Result<(World, Vec<String>), String> {
    let world = new_world();
    let notes = project::open_noted(&world, &doc.to_string()).map_err(|e| e.to_string())?;
    Ok((world, notes))
}

#[test]
fn the_project_file_keeps_the_bore_and_the_way_back() {
    let (world, mut h) = import(PLATE);
    let (before, m8) = (bits(&facets(&world)), at(&world, 26.0));
    assert_eq!(saved(&world)["version"], json!(project::PROJECT_VERSION), "no replaced thread, no step");
    replace(&world, &mut h, &[m8]);
    let doc = saved(&world);
    assert_eq!(doc["version"], json!(project::THREAD_CALLOUT_PROJECT_VERSION), "an older build refuses the file");
    let (again, _) = open(&doc).expect("opens");
    assert_eq!(bits(&facets(&again)), bits(&facets(&world)));
    assert_eq!(labels(&again), ["M8x1.25"]);
    assert_eq!(saved(&again), doc, "a second save says the same");
    restore(&again, &mut History::default(), &[m8]);
    assert_eq!(bits(&facets(&again)), before, "the modeled thread is back after a reopen");
    assert!(brep_faces::of(&again, &part(&again)).is_some());
}

pub(super) fn row(doc: &mut Value) -> &mut Value {
    doc["entities"].as_array_mut().expect("rows").iter_mut().find(|e| e["name"] == json!("part")).expect("the model row")
}

#[test]
fn a_file_whose_callouts_do_not_read_is_refused() {
    let (world, mut h) = import(PLATE);
    let m8 = at(&world, 26.0);
    replace(&world, &mut h, &[m8]);
    let doc = saved(&world);
    let refused = |edit: &dyn Fn(&mut Value)| {
        let mut bad = doc.clone();
        edit(&mut row(&mut bad)["modeled_threads"]["replaced"]);
        open(&bad).err().unwrap_or_else(|| panic!("the file must be refused"))
    };
    refused(&|r| r["later"] = json!(true));
    refused(&|r| r["callouts"][0]["set_by_user"] = json!(true));
    refused(&|r| r["callouts"] = json!([]));
    refused(&|r| r["callouts"][0]["hand"] = json!("up"));
    refused(&|r| r["facets"] = json!([]));
    refused(&|r| r["threads"]["len"] = json!(r["threads"]["len"].as_u64().expect("a length") + 1));
    refused(&|r| (r["chord_mm"], r["brep_faces"]) = (json!(0.0), Value::Null)); // no face table checks the chord
    refused(&|r| r["threads"]["replaced"] = r.clone());
    let why = refused(&|r| r["callouts"][0]["pitch_mm"] = json!(1.0));
    assert!(why.contains("outside the minor diameters of its thread"), "a callout never names a thread that its bore does not fit: {why}");
}

#[test]
fn callouts_that_do_not_match_the_facets_hold_the_post_until_a_restore() {
    let (world, mut h) = import(PLATE);
    let (before, m6, m8) = (bits(&facets(&world)), at(&world, 10.0), at(&world, 26.0));
    replace(&world, &mut h, &[m6, m8]);
    let mut doc = saved(&world);
    // One facet less is another model, though each facet that is left agrees.
    let mut shorter = doc.clone();
    row(&mut shorter)["facets"].as_array_mut().expect("facets").pop();
    let (other, notes) = open(&shorter).expect("opens");
    assert!(notes.iter().any(|n| n.contains("do not match its facets")) && labels(&other).is_empty(), "{notes:?}");
    let x = &mut row(&mut doc)["facets"][0][0][0];
    *x = json!(x.as_f64().expect("a number") + 0.5);
    let (world, notes) = open(&doc).expect("opens");
    assert!(notes.iter().any(|n| n.contains("do not match its facets")), "{notes:?}");
    assert!(labels(&world).is_empty(), "a callout that the facets do not prove is not read");
    let held = posting::verification_report(&world).problems;
    assert!(held.iter().any(|p| p.contains("thread callouts do not match")), "{held:?}");
    let why = EditThreadCallouts::restore(&world, "part", &[m8]).expect_err("refused").to_string();
    assert!(why.contains("restore all of them"), "{why}");
    restore(&world, &mut History::default(), &[m6, m8]);
    assert_eq!(bits(&facets(&world)), before);
    assert!(thread_callouts::problems(&world).is_empty());
}

#[test]
fn each_solid_of_a_model_keeps_its_own_facets() {
    let (world, _) = import(PLATE);
    let one = Original::of(&world, &part(&world), record(&world)).expect("an original");
    let (n, m8) = (one.facets.len(), at(&world, 26.0));
    let mut two = one.clone();
    let shift = |t: &Triangle| {
        let p = |q: camcraft_app::geometry::Point3| camcraft_app::geometry::Point3::new(q.x + 100.0, q.y, q.z);
        Triangle::new(p(t.a), p(t.b), p(t.c))
    };
    two.facets = one.facets.iter().copied().chain(one.facets.iter().map(shift)).collect::<Vec<_>>().into();
    two.solids = vec![0..n, n..2 * n];
    let mut rec = (*one.record).clone();
    let mut second = rec.threads.clone();
    for t in &mut second {
        t.id += 10;
        t.found.axis_origin[0] += 100.0;
        for r in t.found.thread_facets.iter_mut().chain(&mut t.found.end_facets) {
            *r = r.start + n..r.end + n;
        }
    }
    rec.threads.extend(second);
    two.record = Arc::new(rec);
    let callouts = [two.callout(m8).expect("ready"), two.callout(m8 + 10).expect("ready")];
    let built = two.build(&callouts).expect("built");
    let ranges = built.mesh.solid_ranges().to_vec();
    assert_eq!(ranges.len(), 2);
    assert!(built.mesh.facets[ranges[0].clone()].iter().all(|t| t.a.x < 90.0));
    assert!(built.mesh.facets[ranges[1].clone()].iter().all(|t| t.a.x > 90.0));
    assert!((bore_at(&built.mesh.facets, 126.0) - 3.4).abs() < 1e-6);
}

#[test]
fn a_record_of_a_scan_that_did_not_end_replaces_nothing() {
    let world = new_world();
    let cmd = ImportModel::new(&fixture(PLATE)).expect("the plate reads").renamed("part");
    let mut rec = (*cmd.threads().expect("a scan")).clone();
    let id = rec.threads.iter().find(|t| (t.found.axis_origin[0] - 26.0).abs() < 0.01).expect("the M8").id;
    rec.state = camcraft_geometry::thread_scan::ScanState::NotChecked("the budget ended".to_owned());
    let cmd = cmd.with_threads(Some(Arc::new(rec)));
    History::default().execute(&world, cmd);
    let why = refused(&world, &[id]);
    assert!(why.contains("threads not checked") && why.contains("the budget ended"), "{why}");
}
