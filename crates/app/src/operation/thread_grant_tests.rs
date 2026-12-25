//! #6125: the solid law's thread grant of a Thread under a counterbore,
//! as the kept-path re-judge reads it (`grant_of`): the bore is granted
//! from the step floor, and a step that cannot be read grants nothing.

use super::*;
use crate::drilling::Hole;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::operation::Height;

/// M8 x 1.25's minor radius.
const R: f64 = 3.3235;

/// A revolved hole's walls about the origin along `profile` ((r, z) pairs
/// from the mouth down).
fn walls(profile: &[(f64, f64)]) -> Vec<Triangle> {
    let n = 96;
    let at = |r: f64, k: usize, z: f64| {
        let a = std::f64::consts::TAU * (k % n) as f64 / n as f64;
        Point3::new(r * a.cos(), r * a.sin(), z)
    };
    let mut f = Vec::new();
    for w in profile.windows(2) {
        let ((r0, z0), (r1, z1)) = (w[0], w[1]);
        for k in 0..n {
            f.push(Triangle::new(at(r1, k + 1, z1), at(r1, k, z1), at(r0, k, z0)));
            f.push(Triangle::new(at(r1, k + 1, z1), at(r0, k, z0), at(r0, k + 1, z0)));
        }
    }
    f
}

fn tool() -> Tool {
    crate::tools::catalog().into_iter().find(|(n, _)| *n == "TM-0600-P125").map(|(_, t)| t).expect("catalog thread mill")
}

/// The M8 Thread on the stepped record (mouth z 20, threaded to z 8).
fn params() -> OpParams {
    OpParams::Thread {
        break_through: None,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(20.0),
        bottom_z: None,
        infeed: 0.25,
        feed: 300.0,
        plunge_feed: 150.0,
        climb: true,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: R, entry_z: 20.0, floor_z: 8.0, through: false, stepped: true }],
        pitch: None,
        hand: crate::cl::ThreadHand::Right,
        external: false,
        passes: crate::machining2d::ThreadPasses::default(),
        insert: None,
        picks: Default::default(),
    }
}

fn hl() -> ResolvedHeights {
    ResolvedHeights { clearance: 30.0, top: Some(20.0), bottom: None, face_top: None, retract: None }
}

#[test]
fn the_grant_starts_at_the_step_floor() {
    let f = walls(&[(6.5, 20.0), (6.5, 15.0), (R, 15.0), (R, 4.0)]);
    let grant = grant_of(&f, &tool(), &params(), &hl());
    assert_eq!(grant.len(), 1, "one bore granted");
    assert!((grant[0].top - 15.0).abs() < 1e-9, "granted from the step floor, not the mouth: {}", grant[0].top);
}

#[test]
fn a_step_that_cannot_be_read_grants_nothing() {
    // The wider ring lies below the mouth: the narrow bore does not reach
    // the thread's floor, the step is refused, and no bore is granted -
    // not the record's own span from its mouth.
    let f = walls(&[(R, 20.0), (R, 12.0), (5.0, 12.0), (5.0, 4.0)]);
    assert_eq!(grant_of(&f, &tool(), &params(), &hl()), Vec::new());
}
