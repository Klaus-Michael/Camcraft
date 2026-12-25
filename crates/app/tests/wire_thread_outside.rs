//! A wire cut that starts outside the stock is threaded in the air, not at
//! a start hole: the manual stop (M00) of the four wire posts that write
//! operator words says so and names the point. A start inside the stock
//! keeps the start-hole words. Only the operator text changes: no
//! coordinate and no code of the program.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//!
//! Gate map: covers app::posting_wire (the threading flag) and the
//! threading words of the generic ISO, Sodick (Mark 21 and LN2W) and
//! Brother wire posts.
//! Provenance: our own tests over our own synthetic fixture.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide, WireTabs};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::post::{self, cnc};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");

/// The four wire posts that write operator words at the manual stop.
const POSTS: [&str; 4] = ["Generic ISO Wire EDM", "Sodick Wire EDM (Mark 21)", "Sodick Wire EDM (LN2W)", "Brother HS Wire EDM"];

/// The fixture machine without automatic threading, with a cut-off condition.
fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    v["edm"]["awt"] = serde_json::json!(false);
    v.to_string()
}

/// The 40 x 20 x 12 block (X -20..20, Y -10..10).
fn block() -> Mesh {
    let pts = [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    let (a, b, c, d) = (pts[0], pts[1], pts[2], pts[3]);
    for [u, v, w] in [[a, b, c], [a, c, d]] {
        f.push(Triangle::new(p(u, 12.0), p(v, 12.0), p(w, 12.0)));
        f.push(Triangle::new(p(u, 0.0), p(w, 0.0), p(v, 0.0)));
    }
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

fn op(start_x: f64, tabs: Option<WireTabs>) -> WireContourOp {
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(start_x, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        capture: tabs.is_none(),
        tabs,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: true,
    }
}

/// The stream of a punch of the block, started at `start_x` Y0, in a
/// 60 x 40 x 12 stock (X -30..30), cut with a 0.25 mm wire.
fn stream(start_x: f64, tabs: Option<WireTabs>) -> Vec<cnc::Record> {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(parse_mch(&machine()).expect("mch"))).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op(start_x, tabs))).expect("Punch1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    posting::stream_records(&world).expect("streams")
}

fn flagged(records: &[cnc::Record]) -> usize {
    records.iter().filter(|r| matches!(r, cnc::Record::Param { name, .. } if name == "WireThreadOutside")).count()
}

fn program(post_name: &str, records: &[cnc::Record]) -> String {
    let m = post::machine::mirror(&parse_mch(&machine()).expect("mch"));
    let cps = posting::builtin_post_text(post_name).expect("registered");
    post::engine::run(cps, &m, &cnc::serialize(records)).unwrap_or_else(|e| panic!("{post_name}: {e:?}")).program
}

/// The same stream without the flag: what main posted before.
fn without_flag(records: &[cnc::Record]) -> Vec<cnc::Record> {
    records.iter().filter(|r| !matches!(r, cnc::Record::Param { name, .. } if name == "WireThreadOutside")).cloned().collect()
}

/// A start 1.5 mm outside the stock: the stop names the point and not a
/// start hole, in all four posts. Against the program without the flag,
/// the only lines that differ are the threading notes: no coordinate and
/// no code moves.
#[test]
fn a_start_outside_the_stock_is_threaded_there() {
    let records = stream(-31.5, None);
    assert_eq!(flagged(&records), 1);
    let before = without_flag(&records);
    for name in POSTS {
        let text = program(name, &records);
        assert!(!text.contains("AT THE START HOLE"), "{name}: no start hole here:\n{text}");
        assert!(text.contains("THREAD THE WIRE OUTSIDE THE STOCK AT X-31.5"), "{name}: the place is said:\n{text}");
        let old = program(name, &before);
        assert!(old.contains("AT THE START HOLE"), "{name}: main's words:\n{old}");
        let (a, b): (Vec<&str>, Vec<&str>) = (text.lines().collect(), old.lines().collect());
        assert_eq!(a.len(), b.len(), "{name}: the same number of lines");
        let changed: Vec<_> = a.iter().zip(&b).filter(|(x, y)| x != y).collect();
        assert_eq!(changed.len(), 1, "{name}: one line differs: {changed:?}");
        assert!(changed[0].0.contains("THREAD THE WIRE OUTSIDE THE STOCK AT") && changed[0].1.contains("THREAD THE WIRE AT THE START HOLE"), "{name}: {changed:?}");
    }
}

/// A start inside the stock keeps the start-hole words and carries no flag.
#[test]
fn a_start_inside_the_stock_keeps_the_start_hole_words() {
    let records = stream(-23.0, None);
    assert_eq!(flagged(&records), 0);
    for name in POSTS {
        let text = program(name, &records);
        assert!(text.contains("THREAD THE WIRE AT THE START HOLE"), "{name}:\n{text}");
        assert!(!text.contains("OUTSIDE THE STOCK AT"), "{name}:\n{text}");
    }
}

/// The wire is outside only when the whole wire is: its radius (0.125 mm)
/// plus 0.020 mm clear of the stock's edge at X-30. A start 0.10 mm or
/// 0.14 mm from the edge has the wire touching or within the clearance;
/// 0.15 mm is clear.
#[test]
fn the_wire_must_stand_clear_of_the_edge_with_its_radius_and_a_clearance() {
    for (x, outside) in [(-30.0, false), (-30.10, false), (-30.14, false), (-30.15, true), (-31.5, true), (-29.0, false)] {
        let records = stream(x, None);
        assert_eq!(flagged(&records) == 1, outside, "start X{x}");
        let text = program("Generic ISO Wire EDM", &records);
        assert_eq!(text.contains("OUTSIDE THE STOCK AT"), outside, "start X{x}:\n{text}");
    }
}

/// A tabbed punch posts as two sections, and the wire is threaded again at
/// the same outside start for each: both stops name the point, and neither
/// asks for a start hole.
#[test]
fn both_sections_of_a_tabbed_punch_are_threaded_outside() {
    let tabs = WireTabs { count: Some(1), width: Some(2.0), at: vec![[0.0, -10.0]], cutoff_condition: "C120".into() };
    let records = stream(-31.5, Some(tabs));
    assert_eq!(flagged(&records), 2, "one flag for each section");
    let text = program("Generic ISO Wire EDM", &records);
    assert_eq!(text.matches("THREAD THE WIRE OUTSIDE THE STOCK AT X-31.5 Y0.").count(), 2, "{text}");
    assert!(!text.contains("AT THE START HOLE"), "{text}");
}
