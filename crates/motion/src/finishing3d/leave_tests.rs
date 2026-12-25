//! #8072: the planning frame of a 3D Finish that leaves stock - the grown
//! ball, the real ball's spacing, the lift - and 0 as the identity.
//! Provenance: our own tests.

use super::super::{geodesic, parallel, scallop_stepover, FinishPattern, GapLink};
use super::*;
use crate::cl::{ArcPlane, Move, MoveKind};
use crate::geo2d::Point2;
use crate::geometry::Triangle;
use crate::path_picks::PathPick;

fn fp() -> Finish3DParams {
    Finish3DParams {
        pattern: FinishPattern::Parallel,
        stepover: None,
        tool_diameter: 6.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 20.0,
        retract_z: Some(15.0),
        top_z: 10.0,
        bottom_z: 1.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: Some(12.0),
        gap_link: GapLink::Jump,
        waterlines: true,
    }
}

fn leave(s: f64) -> Leave {
    Leave::of(s).expect("an allowance")
}

#[test]
fn a_value_that_is_no_allowance_is_refused_by_name() {
    for bad in [-0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1.0e308] {
        let why = leave_refusal(bad).unwrap_or_else(|| panic!("{bad} is refused"));
        assert!(why.contains("stock to leave"), "{why}");
        assert!(Leave::of(bad).is_err());
    }
    assert!(leave_refusal(0.0).is_none() && leave_refusal(0.3).is_none());
}

#[test]
fn the_plan_is_the_concentric_ball_at_the_real_balls_spacing() {
    let p = leave(0.6).plan(&fp()).expect("plan");
    assert_eq!(p.tool_diameter, 7.2);
    assert_eq!((p.clearance_z, p.retract_z, p.top_z, p.bottom_z), (19.4, Some(14.4), 9.4, 0.4));
    assert_eq!(p.pencil_reference, Some(13.2));
    // The cusp is the real ball's: r * tol is kept, so is the spacing.
    let (real, plan) = (scallop_stepover(3.0, 0.05), scallop_stepover(p.tool_diameter * 0.5, p.tolerance));
    assert!((real - plan).abs() < 1e-12, "{real} {plan}");
    assert!(p.tolerance < fp().tolerance);
}

#[test]
fn a_spacing_at_the_real_balls_diameter_is_refused_though_the_grown_ball_is_wider() {
    let wide = Finish3DParams { stepover: Some(6.5), ..fp() };
    assert!(leave(3.0).plan(&wide).is_err());
}

#[test]
fn the_lift_raises_each_tip_and_the_centres_of_vertical_arcs() {
    let p = |x: f64, z: f64| Point3::new(x, 0.0, z);
    let xz = Move::new(MoveKind::Feed, p(0.0, 1.0), p(1.0, 2.0), Some(100.0)).with_arc_in(Point2::new(0.0, 2.0), true, ArcPlane::Xz);
    let xy = Move::new(MoveKind::Feed, p(1.0, 2.0), p(3.0, 2.0), Some(100.0)).with_arc(Point2::new(2.0, 0.5), true);
    let out = leave(0.25).lift(Toolpath::new(vec![xz, xy]));
    assert_eq!((out.moves[0].from.z, out.moves[0].to.z, out.moves[1].to.z), (1.25, 2.25, 2.25));
    let centre = |i: usize| out.moves[i].arc.map(|a| (a.center.x, a.center.y));
    assert_eq!(centre(0), Some((0.0, 2.25)));
    assert_eq!(centre(1), Some((2.0, 0.5)));
    assert!(out.notes.iter().any(|n| n.contains("0.250 mm stock to leave")), "{:?}", out.notes);
}

#[test]
fn picks_ends_and_refusals_change_frame_with_the_path() {
    let l = leave(0.25);
    let pick = PathPick { xy: Point2::new(1.0, 2.0), z: Some(3.0) };
    let seam = l.lowered_seam(RasterSeam { start: Some(pick), exit: None });
    assert_eq!(seam.start.and_then(|p| p.z), Some(2.75));
    let q = Point3::new(1.0, 2.0, 3.0);
    let ends = l.lift_ends(RasterEnds { start: q, exit: q });
    assert_eq!((ends.start.z, ends.exit.z), (3.25, 3.25));
    let GenError::At { msg, at } = l.named(GenError::invalid_at("no room", q)) else { panic!("the spot stays") };
    assert!(msg.contains("0.250 mm stock to leave"), "{msg}");
    assert_eq!(at.z, 3.25);
}

#[test]
fn zero_is_the_identity_bit_for_bit() {
    let l = leave(0.0);
    assert_eq!(l.plan(&fp()).expect("plan"), fp());
    let q = |x: f64, y: f64| Point3::new(x, y, 5.0);
    let plate = [Triangle::new(q(0.0, 0.0), q(20.0, 0.0), q(20.0, 20.0)), Triangle::new(q(0.0, 0.0), q(20.0, 20.0), q(0.0, 20.0))];
    let path = parallel(&plate, &fp()).expect("path");
    assert!(!path.moves.is_empty());
    let same = l.lift(path.clone());
    assert_eq!((same.moves, same.notes), (path.moves, path.notes));
    assert_eq!(l.lowered(f64::INFINITY), f64::INFINITY);
}

/// An open sheet, 20 x 20 mm: a soft hill and a hollow, level at its edges.
fn sheet() -> Vec<Triangle> {
    let p = |i: i32, j: i32| {
        let (x, y, k) = (f64::from(i), f64::from(j), std::f64::consts::PI / 20.0);
        Point3::new(x, y, 5.0 + 2.0 * (x * k).sin().powi(2) * (y * 2.0 * k).sin().powi(3))
    };
    (0..20).flat_map(|i| (0..20).map(move |j| (i, j)))
        .flat_map(|(i, j)| [Triangle::new(p(i, j), p(i + 1, j), p(i + 1, j + 1)), Triangle::new(p(i, j), p(i + 1, j + 1), p(i, j + 1))])
        .collect()
}

/// The two planners that the app's closed part cannot run, measured by
/// exact distance.
#[test]
fn geodesic_and_the_ramped_raster_keep_the_allowance() {
    let (facets, s, r) = (sheet(), 0.4, 3.0);
    let real = Finish3DParams { tolerance: 0.04, top_z: 7.0, pencil_reference: None, waterlines: false, ..fp() };
    let plan = leave(s).plan(&real).expect("plan");
    let ramped = Finish3DParams { ramp: true, entry_ramp: true, ..plan };
    let runs = [
        ("geodesic", geodesic(&facets, &plan)),
        ("ramp", parallel(&facets, &ramped)),
    ];
    for (name, run) in runs {
        let path = leave(s).lift(run.unwrap_or_else(|e| panic!("{name}: {e}")));
        let mut near = f64::INFINITY;
        for m in path.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
            for (a, b) in m.segments3(0.002) {
                let up = |q: Point3| Point3::new(q.x, q.y, q.z + r);
                near = facets.iter().map(|t| crate::stock_sim::dist_seg_tri(up(a), up(b), t) - r).fold(near, f64::min);
            }
        }
        assert!((s - real.tolerance..=s + real.tolerance).contains(&near), "{name}: the thinnest stock is {near}, not {s}");
    }
}
