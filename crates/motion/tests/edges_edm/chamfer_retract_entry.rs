//! #7442: the first entry of a 2D Chamfer rapids to the retract plane and
//! feeds only from there, as a 2D Contour does. Without a retract plane the
//! ride feeds from clearance, as before.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (chamfer,
//! chamfer_open).
//! Provenance: the rapid-to-R-plane then feed convention of public G-code
//! manuals; the heights are the issue's own synthetic case.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{ChamferParams, chamfer, chamfer_open_runs};

const TOP: f64 = 20.0;
const CLEARANCE: f64 = 45.0;

fn params(retract_z: Option<f64>, minimum_cone_radius: f64) -> ChamferParams {
    ChamferParams {
        width: 1.0,
        angle_deg: 45.0,
        minimum_cone_radius,
        clearance_z: CLEARANCE,
        retract_z,
        top_z: TOP,
        feed: 500.0,
        plunge_feed: 200.0,
        climb: true,
        inside: false,
    }
}

fn square(x0: f64, x1: f64) -> Loop {
    Loop::new(vec![
        Point2::new(x0, -20.0),
        Point2::new(x1, -20.0),
        Point2::new(x1, 20.0),
        Point2::new(x0, 20.0),
    ])
    .expect("a square")
}

fn block() -> Region {
    Region::new(vec![square(-20.0, 20.0)]).expect("a block")
}

/// The closed ride, the open ride and the open ride with a tip offset.
fn rides(retract_z: Option<f64>) -> [(&'static str, Toolpath); 4] {
    let run = [vec![Point2::new(-20.0, 20.0), Point2::new(20.0, 20.0)]];
    let open = |r| chamfer_open_runs(&run, &params(retract_z, r), &|_| Ok(Some(block()))).expect("an open ride");
    let two = Region::new(vec![square(-20.0, 20.0), square(60.0, 90.0)]).expect("two blocks");
    [
        ("closed", chamfer(&block(), &params(retract_z, 0.0)).expect("a closed ride")),
        ("two loops", chamfer(&two, &params(retract_z, 0.0)).expect("two closed rides")),
        ("open", open(0.0)),
        ("open, tip offset", open(0.5)),
    ]
}

/// The Z that each plunge starts from, in path order.
fn plunge_tops(path: &Toolpath) -> Vec<f64> {
    path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.from.z).collect()
}

#[test]
fn every_chamfer_entry_rapids_to_the_retract_plane_before_it_feeds_down() {
    // 22 is the issue's plane; 30 stands more than the plunge height over
    // the top, and the typed plane still holds; 20 is the top itself.
    for retract in [22.0, 30.0, TOP] {
        for (case, path) in rides(Some(retract)) {
            let tops = plunge_tops(&path);
            assert!(!tops.is_empty(), "{case}: the ride plunges");
            assert!(tops.iter().all(|z| *z == retract), "{case}, retract {retract}: the feed down starts at {tops:?}");
            assert!(
                path.moves.iter().all(|m| m.kind != MoveKind::Rapid || m.to.z >= retract),
                "{case}: no rapid goes under the retract plane"
            );
            // The traverse from the path's start stays on clearance: only a
            // vertical rapid over the entry goes down.
            assert!(
                path.moves.iter().all(|m| m.kind != MoveKind::Rapid || m.to.z >= m.from.z || (m.to.x == m.from.x && m.to.y == m.from.y)),
                "{case}: a rapid that goes down is vertical"
            );
            assert!(path.is_chained() && path.all_finite(), "{case}");
            assert_eq!(path.moves.last().map(|m| m.to.z), Some(CLEARANCE), "{case}: the ride ends at clearance");
        }
    }
}

#[test]
fn a_retract_plane_over_clearance_still_enters_from_clearance() {
    for (case, path) in rides(Some(CLEARANCE + 5.0)) {
        assert!(plunge_tops(&path).iter().all(|z| *z == CLEARANCE), "{case}");
    }
}

#[test]
fn a_chamfer_without_a_retract_plane_feeds_from_clearance_as_before() {
    for (case, path) in rides(None) {
        let tops = plunge_tops(&path);
        assert!(!tops.is_empty() && tops.iter().all(|z| *z == CLEARANCE), "{case}: {tops:?}");
    }
}
