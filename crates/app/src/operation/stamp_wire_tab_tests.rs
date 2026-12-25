//! A path generated before a narrow wire tab was refused reads out of date.
//! Round-trips a project whose cache carries the stamp of the old law, with a
//! tab of 0.20 / 0.25 / 0.30 mm on the 0.25 mm wire, and pins that no other
//! wire operation moves its digest.
//! Provenance: our own staleness design and synthetic wire fixture (#290 D10).

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
use crate::geo2d::Point2;
use crate::geometry::{Mesh, Point3, Triangle};
use crate::operation::{Height, WireContourOp, WireSide, WireTabs};
use crate::path_picks::{PathPick, PathPicks};
use crate::stock::StockShape;

const FIXTURE: &str = include_str!("../../tests/edm/wire-iso-fixture.mch");

thread_local! {
    static SKIP_WIRE_TAB_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(in crate::operation::stamp) fn skip_salt() -> bool {
    SKIP_WIRE_TAB_SALT.with(std::cell::Cell::get)
}

/// The stamp of `op` as it was before the salt existed.
fn old_stamp(world: &World, op: &Operation) -> GenStamp {
    SKIP_WIRE_TAB_SALT.with(|c| c.set(true));
    let stamp = super::super::op_stamp(world, op, "P").expect("old stamp");
    SKIP_WIRE_TAB_SALT.with(|c| c.set(false));
    stamp
}

fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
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

fn tabs(width: f64) -> WireTabs {
    WireTabs { count: Some(1), width: Some(width), at: vec![[0.0, -10.0]], cutoff_condition: "C120".into() }
}

fn punch(tabs: Option<WireTabs>) -> WireContourOp {
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(-31.5, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        capture: true,
        tabs,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: crate::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: true,
    }
}

/// The wire machine, a 0.25 mm wire, the block in a 60 x 40 x 12 stock, and
/// the punch "P" with a 0.30 mm tab, generated.
fn world() -> (World, History) {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(crate::machine::parse_mch(&machine()).expect("mch"))).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", crate::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Default::default()).expect("stock"));
    h.execute(&world, CreateOperation::new(&world, "P", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(punch(Some(tabs(0.30))))).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "P").expect("generates"));
    (world, h)
}

fn digest(world: &World, op: WireContourOp, salted: bool) -> GenStamp {
    let e = crate::model::find_by_name(world, "P").expect("op");
    let mut operation = crate::model::operation_of(world, &e).expect("operation");
    operation.params = OpParams::WireContour(op);
    operation.stamp = None;
    if salted {
        super::super::op_stamp(world, &operation, "P").expect("stamp")
    } else {
        old_stamp(world, &operation)
    }
}

/// A saved path that carries the old stamp, for a tab of `width` mm: the
/// cache is the one generated with 0.30 mm (a narrower tab does not generate
/// any more), the stated width is `width`.
fn reopened(width: f64) -> World {
    let (world, _) = world();
    let e = crate::model::find_by_name(&world, "P").expect("op");
    let mut op = crate::model::operation_of(&world, &e).expect("operation");
    op.params = OpParams::WireContour(punch(Some(tabs(width))));
    op.stamp = Some(old_stamp(&world, &op));
    e.entity_view(&world).set(op);
    let dir = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("project folder");
    let file = dir.path().join("old.camproj");
    crate::project::save(&world, &file).expect("save");
    let back = crate::world::new_world();
    crate::project::load(&back, &file).expect("reopen");
    back
}

#[test]
fn a_saved_path_with_a_tab_under_the_wire_is_stale_and_does_not_post() {
    let back = reopened(0.20);
    let e = crate::model::find_by_name(&back, "P").expect("op");
    assert_eq!(status_of(&back, &e), OpStatus::Stale, "0.20 mm tab on the 0.25 mm wire");
    let out = std::env::temp_dir().join(format!("camcraft-wire-tab-stale-{}.nc", std::process::id()));
    let cps = crate::posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let err = crate::posting::post_script(&back, &out, cps).map(|_| ()).expect_err("a stale path must not post");
    let _ = std::fs::remove_file(&out);
    assert!(err.to_string().contains("inputs moved since generation"), "{err}");
}

#[test]
fn a_saved_path_with_a_tab_as_wide_as_the_wire_or_wider_stays_up_to_date_and_posts() {
    for width in [0.25, 0.30, 1.0] {
        let back = reopened(width);
        let e = crate::model::find_by_name(&back, "P").expect("op");
        assert_eq!(status_of(&back, &e), OpStatus::Ok, "{width} mm tab on the 0.25 mm wire");
        let out = std::env::temp_dir().join(format!("camcraft-wire-tab-salt-{width}-{}.nc", std::process::id()));
        let cps = crate::posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
        let posted = crate::posting::post_script(&back, &out, cps);
        let _ = std::fs::remove_file(&out);
        assert!(posted.is_ok(), "{width} mm tab posts: {:?}", posted.err());
    }
}

/// Only a cut with tabs on and a width under the wire moves its digest.
#[test]
fn every_other_wire_operation_keeps_its_digest() {
    let (world, _) = world();
    let same = |op: WireContourOp| digest(&world, op.clone(), true) == digest(&world, op, false);
    assert!(!same(punch(Some(tabs(0.20)))), "a tab under the wire");
    assert!(!same(punch(Some(tabs(0.249)))), "a tab just under the wire");
    for width in [0.25, 0.30, 1.0] {
        assert!(same(punch(Some(tabs(width)))), "{width} mm tab");
    }
    assert!(same(punch(None)), "no tabs");
    assert!(same(WireContourOp { tabs: Some(WireTabs { width: None, ..tabs(0.2) }), ..punch(None) }), "a tab width that is not stated");
    let mut open = punch(None);
    open.side = WireSide::Left;
    assert!(same(open), "an open run");
}
