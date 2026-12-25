//! #6374 (S6a): what must not get past a replaced thread. A callout in a file
//! that the original thread does not prove holds the post. A part with a
//! replaced thread is no fixture. A path of an edit that was undone is not the
//! path of the next edit. A bore does not go through another solid.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.

use camcraft_app::commands::{History, SetStock, TagFixture, UpdateModel};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::thread_callouts::{self, Original};
use camcraft_app::thread_callouts_cmd::EditThreadCallouts;
use camcraft_app::{model, posting};
use serde_json::{Value, json};

use super::thread_callouts::{PLATE, at, bits, facets, import, labels, open, part, record, replace, restore, row, saved};

#[test]
fn a_callout_that_the_original_thread_does_not_prove_holds_the_post() {
    let (world, mut h) = import(PLATE);
    let (before, m8) = (bits(&facets(&world)), at(&world, 26.0));
    replace(&world, &mut h, &[m8]);
    let doc = saved(&world);
    let opened = |edit: &dyn Fn(&mut Value)| {
        let mut d = doc.clone();
        edit(&mut row(&mut d)["modeled_threads"]["replaced"]["callouts"][0]);
        open(&d).expect("the project opens: the thread can be put back")
    };
    let (same, notes) = opened(&|_| ());
    assert!(notes.is_empty() && thread_callouts::problems(&same).is_empty(), "{notes:?}");
    // The bore of the file is the 6.8 mm of the callout in each case, or fits its thread.
    type Edit = (&'static str, fn(&mut Value));
    let edits: [Edit; 4] = [
        ("the other hand", |c| c["hand"] = json!("left")),
        ("another major diameter", |c| c["major_mm"] = json!(8.1)),
        ("another pitch", |c| c["pitch_mm"] = json!(1.2)),
        ("another find", |c| c["id"] = json!(9)),
    ];
    for (what, edit) in edits {
        let (world, notes) = opened(&edit);
        assert!(notes.iter().any(|n| n.contains("do not match") && n.contains("restore")), "{what}: {notes:?}");
        assert!(labels(&world).is_empty(), "{what}: no operation reads the callout");
        let held = posting::verification_report(&world).problems;
        assert!(held.iter().any(|p| p.contains("thread callouts do not match")), "{what}: {held:?}");
        // A second save and open does not make it good.
        let (again, _) = open(&saved(&world)).expect("opens");
        assert!(!thread_callouts::problems(&again).is_empty(), "{what}");
        let id = if what == "another find" { 9 } else { m8 };
        restore(&world, &mut History::default(), &[id]);
        assert_eq!(bits(&facets(&world)), before, "{what}: the modeled thread is back");
        assert!(thread_callouts::problems(&world).is_empty(), "{what}");
    }
}

/// The facets and the callout of the file agree on a bore that the tables do not give.
#[test]
fn a_bore_that_is_not_the_tap_drill_of_the_thread_holds_the_post() {
    let (world, mut h) = import(PLATE);
    let m8 = at(&world, 26.0);
    let original = Original::of(&world, &part(&world), record(&world)).expect("an original");
    let mut wide = original.callout(m8).expect("ready");
    wide.tap_drill_mm = 6.85;
    let built = original.build(&[wide]).expect("built").mesh.facets;
    replace(&world, &mut h, &[m8]);
    let mut doc = saved(&world);
    let row = row(&mut doc);
    row["modeled_threads"]["replaced"]["callouts"][0]["tap_drill_mm"] = json!(6.85);
    row["facets"] = built.iter().map(|t| json!([t.a, t.b, t.c].map(|p| [p.x, p.y, p.z]))).collect();
    let (world, notes) = open(&doc).expect("opens");
    assert!(notes.iter().any(|n| n.contains("do not match")), "{notes:?}");
    assert!(!thread_callouts::problems(&world).is_empty());
}

#[test]
fn a_part_with_a_replaced_thread_is_no_fixture() {
    let (world, mut h) = import(PLATE);
    let m6 = at(&world, 10.0);
    replace(&world, &mut h, &[m6]);
    let why = TagFixture::new(&world, "part", None).map(|_| ()).expect_err("refused").to_string();
    assert!(why.contains("'part' has replaced threads") && why.contains("restore them"), "{why}");
    // The same state in a file is refused too.
    let mut doc = saved(&world);
    row(&mut doc)["fixture"] = json!({});
    let why = open(&doc).map(|_| ()).expect_err("refused");
    assert!(why.contains("is a fixture with replaced threads"), "{why}");
    restore(&world, &mut h, &[m6]);
    h.execute(&world, TagFixture::new(&world, "part", None).expect("the modeled thread is back"));
    row(&mut doc)["modeled_threads"]["replaced"] = Value::Null;
    open(&doc).expect("a fixture without a replaced thread opens");
    let why = EditThreadCallouts::replace(&world, "part", &[m6]).expect_err("refused").to_string();
    assert!(why.contains("fixture keeps its modeled threads"), "{why}");
}

/// The save dialog keeps the name of a fixture. If the fixture is untagged and its thread is
/// replaced while the dialog is open, the library still refuses it.
#[test]
fn the_fixture_library_does_not_take_a_part_with_replaced_threads() {
    use camcraft_app::fixture_library::{DatumChoice, entry_from_model};
    let (world, mut h) = import(PLATE);
    let m6 = at(&world, 10.0);
    entry_from_model(&world, "part", DatumChoice::ModelOrigin, None).expect("a part without a replaced thread is saved");
    replace(&world, &mut h, &[m6]);
    let why = entry_from_model(&world, "part", DatumChoice::ModelOrigin, None).map(|_| ()).expect_err("refused");
    assert!(why.contains("'part' has replaced threads") && why.contains("restore them"), "{why}");
    restore(&world, &mut h, &[m6]);
    entry_from_model(&world, "part", DatumChoice::BottomCentre, None).expect("the modeled thread is back");
}

/// The path of the modeled threads is signed on the original. Replace, restore
/// and undo bring the revision number of the original to other facets.
#[test]
fn a_new_replacement_after_an_undo_has_its_own_signature() {
    let (world, mut h) = import(PLATE);
    let (e, m6, m8) = (part(&world), at(&world, 10.0), at(&world, 26.0));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "part".to_owned() }, Location::default()).expect("a stock"));
    let stock = model::named_entities(&world).into_iter().map(|(_, e)| e).find(|e| model::is_stock(&world, e)).expect("the stock");
    let sigs = || (model::geometry_signature(&world, &e), model::geometry_signature(&world, &stock));
    let original = sigs();
    replace(&world, &mut h, &[m8]);
    restore(&world, &mut h, &[m8]);
    assert_eq!(sigs(), original, "the original again, at a later revision");
    assert!(h.undo(&world));
    replace(&world, &mut h, &[m6]);
    let now = sigs();
    assert_ne!(now.0, original.0, "two bores stand: a path of the original is stale");
    assert_ne!(now.1, original.1, "the stock of the model too");
}

#[test]
fn a_bore_does_not_go_through_another_solid() {
    let (world, _) = import(PLATE);
    let one = Original::of(&world, &part(&world), record(&world)).expect("an original");
    let (n, m6, m8) = (one.facets.len(), at(&world, 10.0), at(&world, 26.0));
    let with = |lo: [f64; 3], hi: [f64; 3], ids: &[u32]| {
        let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
        let body = cube(p(lo), p(hi)).facets;
        let mut two = one.clone();
        two.solids = vec![0..n, n..n + body.len()];
        two.facets = one.facets.iter().chain(body.iter()).copied().collect::<Vec<_>>().into();
        let callouts: Vec<_> = ids.iter().map(|id| two.callout(*id).expect("ready")).collect();
        two.build(&callouts).map(|b| b.mesh.facets.len())
    };
    // A bar through the wall of the M8 bore, with both threads in the call: the M8 is named.
    let why = with([24.0, 11.0, 1.0], [30.0, 13.0, 4.0], &[m6, m8]).expect_err("refused");
    assert!(why.contains(&format!("modeled thread {m8} (M8x1.25) cannot be replaced")) && why.contains("cross another face"), "{why}");
    with([24.0, 11.0, 1.0], [30.0, 13.0, 4.0], &[m6]).expect("the bar is not in the M6");
    with([0.0, 0.0, -3.0], [50.0, 24.0, 0.0], &[m6, m8]).expect("a plate under the part is contact");
    with([25.0, 11.0, -1.0], [27.0, 13.0, 9.0], &[m8]).expect("a pin that the bore clears");
}

/// Any edit of a model, not a replaced thread only: the number of a revision is
/// used again after an undo, the signature is not.
#[test]
fn an_update_after_an_undo_never_reads_as_the_update_before_it() {
    let (world, mut h) = import(PLATE);
    let e = part(&world);
    let update = |h: &mut History, z: f64| {
        let mesh = Mesh::from_facets(cube(Point3::ZERO, Point3::new(52.0, 24.0, z)).facets.to_vec());
        h.execute(&world, UpdateModel::new(&world, "part", mesh).expect("an update"));
    };
    update(&mut h, 10.0);
    let undone = model::geometry_signature(&world, &e);
    assert!(h.undo(&world));
    update(&mut h, 30.0);
    assert_ne!(model::geometry_signature(&world, &e), undone);
}
