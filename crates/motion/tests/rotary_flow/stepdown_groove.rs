//! #7470: the depth bound of Rotary Flow's radial stepdown where the
//! upper levels could not reach the floor. A body of revolution (R 10)
//! with a ring groove 3 mm wide down to R 6, in an R 11 blank, cut with
//! a d2.5 ball at a 1 mm stepdown and no stock to leave. A level that
//! were only an offset of the part would bridge the groove until the
//! last one, which would then slot its whole depth in one pass. Each
//! level is held one stepdown inside the one above, so it may not.
//!
//! Gate map (#7470): covers camcraft_motion::multiaxis (rotary_flow_ladder,
//! rotary_ladder) on this crate's own fixtures.
//!
//! Provenance: our own fixture (the pre-review's groove); nothing from
//! vendor binaries.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::{rotary_flow_ladder, rotary_flow_levels, AxisControl, Ladder};

use crate::fixture::*;

pub(crate) const R: f64 = 1.25;
const STEP: f64 = 1.0;
pub(crate) const BLANK_R: f64 = 11.0;
const FLOOR_R: f64 = 6.0;

/// A body of revolution about world Z from its (R, v) profile.
pub(crate) fn revolve(profile: &[(f64, f64)], nth: usize) -> Vec<Triangle> {
    let mut f = Vec::new();
    for i in 0..nth {
        let (th, thn) = (TAU * i as f64 / nth as f64, TAU * (i + 1) as f64 / nth as f64);
        for w in profile.windows(2) {
            let ((r0, v0), (r1, v1)) = (w[0], w[1]);
            let (a, b, c, d) = (gp(r0, th, v0), gp(r0, thn, v0), gp(r1, thn, v1), gp(r1, th, v1));
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        }
    }
    f
}

/// R 10, with the groove 3 mm wide (|v| < 1.5) down to R 6.
pub(crate) fn grooved() -> Vec<Triangle> {
    let prof = [
        (10.0, -6.0), (10.0, -5.0), (10.0, -4.0), (10.0, -3.0), (10.0, -2.0), (10.0, -1.5),
        (8.0, -1.5), (FLOOR_R, -1.5), (FLOOR_R, -0.75), (FLOOR_R, 0.0), (FLOOR_R, 0.75), (FLOOR_R, 1.5), (8.0, 1.5),
        (10.0, 1.5), (10.0, 2.0), (10.0, 3.0), (10.0, 4.0), (10.0, 5.0), (10.0, 6.0),
    ];
    revolve(&prof, 96)
}

fn rho(q: Point3) -> f64 {
    q.x.hypot(q.y)
}

/// The lowest point of the ball over the groove's middle (|v| < 0.3),
/// over the level's feed moves; infinite where it never comes there.
fn bottom_over_groove(p: &Toolpath) -> f64 {
    p.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .filter_map(|m| center_of(m, R))
        .filter(|q| q.z.abs() < 0.3)
        .map(|q| rho(q) - R)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn no_level_cuts_deeper_than_the_stepdown_in_a_groove() {
    let (part, blank) = (grooved(), prism(96, BLANK_R, -8.0, 8.0));
    let chains = vec![ring(96, 10.0, -4.0), ring(96, 10.0, 4.0)];
    let t = ball(2.0 * R);
    let q = params(&t, Some(0.25));
    let quiet = AxisControl { lead_deg: 0.0, lag_deg: 0.0, max_tilt_deg: Some(60.0) };
    let l = Ladder { stepdown: STEP, max_passes: None };
    let lv = rotary_flow_levels(&chains, &part, Some(&blank), &stated_axis(), &q, &quiet, 0.0, &l)
        .expect("the groove ladder plans");
    assert_eq!(lv.cut.len(), 5, "5 mm of stock over the groove floor: {:?}", lv.notes);
    // The stock over the groove before the first level: the blank.
    let mut left = BLANK_R;
    for (floor, p) in &lv.cut {
        let bottom = bottom_over_groove(p);
        assert!(bottom.is_finite(), "level {floor:?} never cuts over the groove: {:?}", lv.notes);
        assert!(left - bottom <= STEP + 0.05, "level {floor:?} cuts {:.3} mm radially at a {STEP} mm stepdown", left - bottom);
        left = left.min(bottom);
    }
    assert!((left - FLOOR_R).abs() < 0.05, "the last level reaches the groove floor: {left:.4}");
    let path = rotary_flow_ladder(&chains, &part, Some(&blank), &stated_axis(), &q, &quiet, 0.0, &l)
        .expect("the groove program proves");
    assert!(path.is_chained() && path.all_finite());
}
