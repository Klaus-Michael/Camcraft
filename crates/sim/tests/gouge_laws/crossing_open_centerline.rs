//! #5811: the crossing law (a) must stand down for an operation whose
//! source is open drawn centre-line chains. Two centre-line runs that
//! cross - a plus-shaped slot, a grid of oil grooves, a slot with a
//! branch - are the drawing's own substance, not a path defect: the same
//! reading the Envelope, Revolve, Radial and Carve stand-downs already
//! carry. The stock check still judges the cut against the part, and
//! nothing is cut that the drawing does not ask for.
//!
//! Baseline (no signal for the open source): the law holds the post with
//! "feed moves X and Y cross in XY at shared depth". This test pins the
//! wanted reading - the crossing runs are not a hold.
//!
//! Gate map (#5811): covers camcraft_sim::verify (crossing).
//!
//! Provenance: our own fixture, specced from the issue's plus drawing
//! (two open polylines crossing at the origin, each 10 mm past the stock
//! at both ends); no vendor material.

use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::Point3;
use camcraft_sim::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// The shared cut depth of both centre-line runs (a planar pair).
const Z: f64 = -3.0;

/// The issue's tool: a flat end mill D6, 3 flutes.
fn tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 3.0,
        shank_len: 25.0,
        holder_radius: 15.0,
        holder_len: 40.0,
    }
}

/// The part's footprint, read as the verify region: a box well past the
/// plus, so the runs over-run it into the air as the drawing does.
fn region() -> Region {
    let pts = vec![
        Point2::new(-50.0, -40.0),
        Point2::new(50.0, -40.0),
        Point2::new(50.0, 40.0),
        Point2::new(-50.0, 40.0),
    ];
    Region::new(vec![Loop::new(pts).expect("rect")]).expect("region")
}

/// The issue's plus: two open centre-line runs crossing at the origin.
/// Run 1 lies on y 0 from x -40 to x 40; run 2 lies on x 0 from y -30 to
/// y 30. Each is entered from the air (a plunge) and cut at the shared
/// depth `Z`. The two Feed runs cross at the origin at that depth.
fn plus_path() -> Toolpath {
    let moves = vec![
        Move::new(MoveKind::Plunge, Point3::new(-40.0, 0.0, 10.0), Point3::new(-40.0, 0.0, Z), Some(300.0)),
        Move::new(MoveKind::Feed, Point3::new(-40.0, 0.0, Z), Point3::new(40.0, 0.0, Z), Some(800.0)),
        Move::new(MoveKind::Plunge, Point3::new(0.0, -30.0, 10.0), Point3::new(0.0, -30.0, Z), Some(300.0)),
        Move::new(MoveKind::Feed, Point3::new(0.0, -30.0, Z), Point3::new(0.0, 30.0, Z), Some(800.0)),
    ];
    Toolpath { moves, ..Toolpath::default() }
}

fn judge_with(t: &Toolpath, open_centerline: bool) -> Vec<Warning> {
    let region = region();
    let geom = tool();
    verify(
        t,
        &VerifyContext {
            region: &region,
            stock: None,
            model: None,
            tool: &geom,
            cutter: None,
            mode: Mode::Boundary,
            stock_top_z: 0.0,
            clearance_z: 30.0,
            stock_to_leave: 0.0,
            gouge_tol: 0.01,
            z_tol: 1e-6,
            finish_tol: None,
            fixtures: &[],
            spindle: None,
            open_centerline,
            ..Default::default()
        },
    )
}

#[test]
fn two_crossing_centreline_runs_are_not_a_hold() {
    // #5811: the op's source is open drawn centre-line chains, so the app
    // sets `open_centerline`; the crossing law stands down and the post is
    // not held.
    let warns = judge_with(&plus_path(), true);
    let held: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::Crossing { .. })).collect();
    assert!(held.is_empty(), "the crossing law must stand down for open centre-line runs (#5811), held by {warns:?}");
}

#[test]
fn the_same_crossing_under_a_plain_boundary_still_reports() {
    // The stand-down is narrow: with no open-centre-line signal (a closed
    // profile, or any op that does not set the field) law (a) stays in
    // force and the crossing still holds the post.
    let warns = judge_with(&plus_path(), false);
    let held: Vec<_> = warns.iter().filter(|w| matches!(w, Warning::Crossing { .. })).collect();
    assert!(!held.is_empty(), "law (a) must still report a crossing when the source is not open centre-line (#5811), got {warns:?}");
}