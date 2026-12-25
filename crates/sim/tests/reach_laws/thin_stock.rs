//! Issue #5681: law (d4) reads the real stock where its sliced prism
//! footprint misses it - LiamJDL's skirt of #5681, a 1 mm slab 60 x 60
//! at Z 20.6..21.6 round a 30 x 30 column, which no footprint slice
//! holds. A feed plunge of a tool that is not centre-cutting into the
//! uncut skirt, and a rapid down into it, are convicted and hold the
//! post. The same plunge of a centre-cutting tool, a rapid that stops
//! over the skirt, a plunge where an earlier cut cleared it, and a
//! context that names no thin stock stay clean. A mesh turned inside
//! out still convicts, and the graze bound is pinned.
//!
//! Provenance: our own fixture, specced from the probe on #5681; no
//! vendor material.
//!
//! Gate map: covers camcraft_sim::verify (thin_stock, engine, types).

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube};
use camcraft_sim::verify::{Mode, ThinStock, ToolGeom, VerifyContext, Warning, verify};

fn rect(h: f64) -> Region {
    let l = Loop::new(vec![Point2::new(-h, -h), Point2::new(h, -h), Point2::new(h, h), Point2::new(-h, h)]);
    match l.and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("rect: {e:?}"),
    }
}

fn at(kind: MoveKind, a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
    Move {
        rotary: None,
        kind,
        from: Point3::new(a.0, a.1, a.2),
        to: Point3::new(b.0, b.1, b.2),
        feed: if kind == MoveKind::Rapid { None } else { Some(300.0) },
        arc: None,
        axis: None,
    }
}

/// The column and its skirt, as one stock mesh.
fn skirted() -> Vec<Triangle> {
    let mut f = cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 26.0)).facets.to_vec();
    f.extend(cube(Point3::new(-30.0, -30.0, 20.6), Point3::new(30.0, 30.0, 21.6)).facets.iter().cloned());
    f
}

/// The (d4) convictions of `moves` with a flat D10 tool over the skirted
/// stock, its footprint the column alone; `named` says whether the
/// context names the thin stock.
fn judged(moves: Vec<Move>, center_cutting: bool, named: bool) -> Vec<Warning> {
    judged_on(moves, center_cutting, named, skirted())
}

/// [`judged`] over the stock mesh `facets`.
fn judged_on(moves: Vec<Move>, center_cutting: bool, named: bool, facets: Vec<Triangle>) -> Vec<Warning> {
    let p = Toolpath { moves, cycles: Vec::new(), notes: Vec::new(), comps: Vec::new(), threads: Vec::new(), probes: Vec::new(), breaks: Vec::new(), plasma: None, skipped: 0, lost: Vec::new() };
    let (region, footprint) = (rect(40.0), rect(15.0));
    let missed = match rect(30.0).difference(&footprint) {
        Ok(r) => r,
        Err(e) => panic!("missed: {e:?}"),
    };
    let tool = ToolGeom { radius: 5.0, nose_radius: 0.0, flute_len: 30.0, shank_radius: 5.0, shank_len: 20.0, holder_radius: 5.0, holder_len: 1.0 };
    let cx = VerifyContext {
        region: &region,
        stock: Some(&footprint),
        tool: &tool,
        mode: Mode::Area,
        stock_top_z: 26.0,
        clearance_z: 46.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        thin_stock: named.then_some(ThinStock { facets: &facets, missed: &missed, center_cutting }),
        ..Default::default()
    };
    verify(&p, &cx).into_iter().filter(|w| matches!(w, Warning::RapidInStock { .. } | Warning::CenterCutPlunge { .. })).collect()
}

/// The probe's move 1716: the rapid to the plunge height, then the plunge
/// at (15, -20.005) from Z 25 to Z 20.3, the whole disc over the skirt.
fn probe_plunge() -> Vec<Move> {
    vec![
        at(MoveKind::Rapid, (15.0, -20.005, 46.0), (15.0, -20.005, 25.0)),
        at(MoveKind::Plunge, (15.0, -20.005, 25.0), (15.0, -20.005, 20.3)),
    ]
}

#[test]
fn a_face_mill_plunge_into_an_uncut_skirt_holds_the_post() {
    let w = judged(probe_plunge(), false, true);
    assert_eq!(w, vec![Warning::CenterCutPlunge { at: 1 }]);
    assert!(w.iter().all(Warning::blocks_post));
}

#[test]
fn a_rapid_down_into_the_skirt_is_a_rapid_in_stock() {
    let w = judged(vec![at(MoveKind::Rapid, (25.0, 0.0, 46.0), (25.0, 0.0, 20.3))], true, true);
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }]);
}

/// A centre-cutting tool may plunge into the skirt; a rapid that stops
/// over it, and a context that names no thin stock, judge nothing.
#[test]
fn a_centre_cutting_plunge_and_an_unnamed_skirt_stay_clean() {
    assert!(judged(probe_plunge(), true, true).is_empty());
    assert!(judged(probe_plunge(), false, false).is_empty());
}

/// An earlier feed at the plunge's own depth cleared the disc: the plunge
/// goes down into air.
#[test]
fn a_plunge_where_an_earlier_cut_cleared_the_skirt_is_clean() {
    let mut m = vec![
        at(MoveKind::Rapid, (40.0, -20.005, 46.0), (40.0, -20.005, 20.3)),
        at(MoveKind::Feed, (40.0, -20.005, 20.3), (10.0, -20.005, 20.3)),
        at(MoveKind::Rapid, (10.0, -20.005, 20.3), (10.0, -20.005, 46.0)),
    ];
    m.extend(probe_plunge());
    assert!(judged(m, false, true).is_empty());
}

/// A stock mesh turned inside out (every facet reversed, a common bad
/// import) still reads its metal: the plunge is convicted, never passed.
#[test]
fn an_inside_out_stock_mesh_still_convicts_the_plunge() {
    let inverted: Vec<Triangle> = skirted().into_iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    assert_eq!(judged_on(probe_plunge(), false, true, inverted), vec![Warning::CenterCutPlunge { at: 1 }]);
}

/// The graze bound (0.01 mm): a tip 0.005 mm into the skirt's top is
/// clean, one 0.010 mm into it is convicted.
#[test]
fn a_plunge_that_grazes_the_skirt_top_is_clean_and_a_deeper_one_is_not() {
    let to = |z: f64| {
        vec![
            at(MoveKind::Rapid, (15.0, -20.005, 46.0), (15.0, -20.005, 25.0)),
            at(MoveKind::Plunge, (15.0, -20.005, 25.0), (15.0, -20.005, z)),
        ]
    };
    assert!(judged(to(21.6 - 0.005), false, true).is_empty());
    assert_eq!(judged(to(21.6 - 0.010), false, true), vec![Warning::CenterCutPlunge { at: 1 }]);
}
