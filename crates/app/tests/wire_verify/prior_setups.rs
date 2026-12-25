//! #8360: the cuts of an earlier setup that still stand in the plate of a
//! later one ("its own stock" in the same hold keeps them) are refused by
//! name, never read as uncut plate. Provenance: our own fixtures.

use super::*;
use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateSetup, SetSetupStockSource};
use camcraft_app::model;
use camcraft_app::operation::wire_verify::wire_verdict;
use camcraft_app::setup_stock::{effective, same_hold, StockSource};

const GAP: f64 = 0.5;

fn plate(h: &mut History, w: &World) {
    let at = Location { pos: Point3::new(0.0, 10.0, 0.0), ..Location::default() };
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 120.0, dy: 100.0, dz: 12.0 }, at).expect("stock"));
}

fn setup(h: &mut History, w: &World, name: &str, from: Option<&str>) {
    h.execute(w, CreateSetup::new(w, Some(name), from).expect("setup"));
    plate(h, w);
}

/// Two punches 0.5 mm apart; the tab of the second faces the first.
fn models(h: &mut History, w: &World) {
    let p = |y: f64| camcraft_app::geometry::cube(Point3::new(-20.0, y, 0.0), Point3::new(20.0, y + 20.0, 12.0));
    h.execute(w, ImportModel::from_mesh("punch1", p(-10.0)));
    h.execute(w, ImportModel::from_mesh("punch2", p(10.0 + GAP)));
}

fn punch(h: &mut History, w: &World, name: &str, model: &str, y: f64, tab_y: f64) {
    let op = wire_op(WireSide::Punch, Some([-23.0, y]), Some([0.0, tab_y]));
    h.execute(w, CreateOperation::new(w, name, "EDM-W025", SrcRef::Entity(model.into()), op).expect("op"));
    h.execute(w, GenerateOperation::new(w, name).expect("generates"));
}

fn punch1(h: &mut History, w: &World) {
    punch(h, w, "Punch1", "punch1", 0.0, -10.0);
}

fn punch2(h: &mut History, w: &World) {
    punch(h, w, "Punch2", "punch2", 20.0 + GAP, 10.0 + GAP);
}

/// The verdict of Punch2 and the post both refuse, and name the earlier
/// operation and its setup.
fn refuses_by_name(w: &World, earlier: &str) {
    let e = model::find_by_name(w, "Punch2").expect("p2");
    let err = wire_verdict(w, &e).expect("wire").expect_err("earlier cuts still stand in this plate");
    assert!(err.contains(earlier) && err.contains("setup 'Setup1'"), "{err}");
    let gate = posting::verification_gate(w);
    assert!(gate.iter().any(|p| p.starts_with("Punch2:") && p.contains(earlier)), "{gate:?}");
}

fn suppress(w: &World, name: &str) {
    let e = model::find_by_name(w, name).expect("op");
    let mut op = model::operation_of(w, &e).expect("operation");
    op.suppressed = true;
    e.entity_view(w).set(op);
}

/// The same hold keeps the plate: Punch1 in Setup1 leaves Punch2 of Setup2
/// loose. Before the fix Punch2 read as held, and one program held both.
#[test]
fn an_earlier_punch_in_a_setup_of_the_same_hold_refuses_by_name() {
    let (mut h, w) = wire_iso_world();
    models(&mut h, &w);
    setup(&mut h, &w, "Setup1", None);
    punch1(&mut h, &w);
    setup(&mut h, &w, "Setup2", Some("Setup1"));
    punch2(&mut h, &w);
    assert!(same_hold(&w, "Setup1", "Setup2"));
    assert_eq!(effective(&w, "Setup2"), Some(StockSource::Own));
    refuses_by_name(&w, "Punch1");
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let out = std::env::temp_dir().join(format!("camcraft-8360-same-hold-{}.nc", std::process::id()));
    let err = posting::post_script(&w, &out, cps).expect_err("a loose punch must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.contains("Punch2") && err.contains("Punch1"), "{err}");

    // Control: a suppressed Punch1 cuts nothing.
    suppress(&w, "Punch1");
    assert!(posting::verification_gate(&w).is_empty(), "{:?}", posting::verification_gate(&w));
}

/// The walk goes past the setup before: Setup1 cuts, Setup2 is empty.
#[test]
fn an_empty_setup_between_does_not_hide_the_earlier_cut() {
    // All three in one hold.
    let (mut h, w) = wire_iso_world();
    models(&mut h, &w);
    setup(&mut h, &w, "Setup1", None);
    punch1(&mut h, &w);
    setup(&mut h, &w, "Setup2", Some("Setup1"));
    setup(&mut h, &w, "Setup3", Some("Setup2"));
    punch2(&mut h, &w);
    refuses_by_name(&w, "Punch1");

    // Setup2 holds the part differently, but nothing enters it: the program
    // goes from Setup1 to Setup3, and these two share the hold.
    let moved = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Location::default() };
    h.execute(&w, AlignPartToSetup::new(&w, "Setup2", Some(moved)).expect("align"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup3", StockSource::Own).expect("own"));
    assert!(!same_hold(&w, "Setup2", "Setup3") && same_hold(&w, "Setup1", "Setup3"));
    refuses_by_name(&w, "Punch1");
}

/// Two empty setups between Setup1 and Setup4 (even when an empty setup
/// resets or carries a different hold) are never entered and cannot hide
/// Setup1's cuts from Setup4.
#[test]
fn two_empty_setups_between_do_not_hide_the_earlier_cut() {
    let (mut h, w) = wire_iso_world();
    models(&mut h, &w);
    setup(&mut h, &w, "Setup1", None);
    punch1(&mut h, &w);
    let moved = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Location::default() };
    setup(&mut h, &w, "Setup2", Some("Setup1"));
    h.execute(&w, AlignPartToSetup::new(&w, "Setup2", Some(moved)).expect("align2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("own2"));
    setup(&mut h, &w, "Setup3", Some("Setup2"));
    h.execute(&w, AlignPartToSetup::new(&w, "Setup3", None).expect("align3"));
    setup(&mut h, &w, "Setup4", Some("Setup3"));
    punch2(&mut h, &w);
    assert!(!same_hold(&w, "Setup1", "Setup2"));
    assert!(same_hold(&w, "Setup1", "Setup3"));
    assert!(same_hold(&w, "Setup3", "Setup4"));
    assert_eq!(effective(&w, "Setup4"), Some(StockSource::Own));
    refuses_by_name(&w, "Punch1");
}

/// "Its own stock" in a different hold is a new block: no earlier cut
/// stands in it, so the punch is judged against the whole plate.
#[test]
fn a_new_block_in_a_different_hold_is_judged_uncut() {
    let (mut h, w) = wire_iso_world();
    models(&mut h, &w);
    setup(&mut h, &w, "Setup1", None);
    punch1(&mut h, &w);
    setup(&mut h, &w, "Setup2", Some("Setup1"));
    let moved = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Location::default() };
    h.execute(&w, AlignPartToSetup::new(&w, "Setup2", Some(moved)).expect("align"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::Own).expect("own"));
    // The part moves +5 in X with the hold; start and tab follow it.
    let op = wire_op(WireSide::Punch, Some([-18.0, 20.0 + GAP]), Some([5.0, 10.0 + GAP]));
    h.execute(&w, CreateOperation::new(&w, "Punch2", "EDM-W025", SrcRef::Entity("punch2".into()), op).expect("op"));
    h.execute(&w, GenerateOperation::new(&w, "Punch2").expect("generates"));
    let e = model::find_by_name(&w, "Punch2").expect("p2");
    let v = wire_verdict(&w, &e).expect("wire").expect("a new block is judged");
    assert!(v.held && v.findings.is_empty(), "{:?}", v.findings);
}

/// An earlier milling operation in a setup of the same hold also cuts the
/// plate outside the wire laws.
#[test]
fn an_earlier_milling_operation_in_the_same_hold_refuses_by_name() {
    let w = new_world();
    let mut h = History::default();
    let em = camcraft_app::tools::catalog().remove(0);
    h.execute(&w, AddTool::new(&w, em.0, em.1).expect("mill tool"));
    h.execute(&w, AddTool::new(&w, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    models(&mut h, &w);
    setup(&mut h, &w, "Setup1", None);
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None,
        stepover: 3.0, clearance_z: Height::fixed(25.0), cut_z: Height::fixed(11.5), top_z: None, stepdown: None,
        feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    h.execute(&w, CreateOperation::new(&w, "Face1", em.0, SrcRef::Stock, face).expect("face"));
    h.execute(&w, LoadMachine::new(&w, "wire-iso.mch".into(), Some(parse_mch(WIRE_ISO).expect("parses"))).expect("mount wire"));
    setup(&mut h, &w, "Setup2", Some("Setup1"));
    punch2(&mut h, &w);
    let e = model::find_by_name(&w, "Punch2").expect("p2");
    let err = wire_verdict(&w, &e).expect("wire").expect_err("the milled plate is not judged");
    assert!(err.contains("Face1") && err.contains("setup 'Setup1'"), "{err}");
}
