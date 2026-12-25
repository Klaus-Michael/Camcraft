//! #4895 step b3: the fixtures and the independent measures of the laws `hairpin_turns` and `hairpin_refusals`. The closed form of g in control 4 is computed here from the two circles (design 4.2, the three forms), not from the stage; the diamond pocket is convex, so S sees each point and g = |p - S|.

use super::boundary_field::{S4, STEP, TOL, control4, p, pocket, poly};
use super::branch_order::order_of;
use super::distance_field::{RHO0, run};
use camcraft_pathkernel::distance::DistanceField;
use camcraft_pathkernel::hairpin::{Arc2, HairpinInput, HairpinPlan, MoveKind, Stroke, hairpin};
use camcraft_pathkernel::order::BranchOrder;
use camcraft_pathkernel::{KernelRegion, Note, Point2, Verdict};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

pub(super) const PIN: (f64, f64) = (0.0, 5.0);
pub(super) const R_PIN: f64 = 19.2;
pub(super) const R_OUT: f64 = 45.8;
/// The sampling of the laws (design 4.3: "at 0.05 mm sampling").
pub(super) const SAMPLE: f64 = 0.05;

pub(super) fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The closed form of control 4 (design 4.2): `|p - S|` where S sees p, else `T + 19.2 w + L`.
pub(super) fn closed_4(q: Point2) -> f64 {
    let (s, c) = (p(S4.0, S4.1), p(PIN.0, PIN.1));
    let len = dist(q, s);
    let (d, e) = (dist(s, c), dist(q, c).max(R_PIN));
    let (a1, a2) = ((R_PIN / d).acos(), (R_PIN / e).acos());
    let turn = ((q.y - c.y).atan2(q.x - c.x) - (s.y - c.y).atan2(s.x - c.x)).rem_euclid(TAU);
    let dphi = turn.min(TAU - turn);
    if dphi <= a1 + a2 {
        return len;
    }
    let (tan_s, tan_q) = ((d * d - R_PIN * R_PIN).sqrt(), (e * e - R_PIN * R_PIN).sqrt());
    tan_s + R_PIN * (dphi - a1 - a2) + tan_q
}

/// The distance of `q` to the clearing boundary of control 4 (the two circles).
pub(super) fn wall_dist(q: Point2) -> f64 {
    (R_OUT - q.x.hypot(q.y)).min(dist(q, p(PIN.0, PIN.1)) - R_PIN)
}

/// The points of the arc at most `SAMPLE` apart, both ends included.
pub(super) fn points(a: &Arc2) -> Vec<Point2> {
    let n = ((a.len() / SAMPLE).ceil() as usize).max(1);
    (0..=n).map(|i| a.point(i as f64 / n as f64)).collect()
}

/// The heading (rad) of the arc at the share `t`.
pub(super) fn heading(a: &Arc2, t: f64) -> f64 {
    a.start() + t * a.sweep() + a.sweep().signum() * FRAC_PI_2
}

/// The gap (mm) and the break (deg) between the end of `a` and the start of `b`.
pub(super) fn joint(a: &Arc2, b: &Arc2) -> (f64, f64) {
    let gap = dist(a.point(1.0), b.point(0.0));
    let d = (heading(a, 1.0) - heading(b, 0.0)).rem_euclid(TAU);
    (gap, d.min(TAU - d).to_degrees())
}

pub(super) fn input() -> HairpinInput {
    HairpinInput::new(STEP, TOL).unwrap()
}

/// One planned fixture: the region, the field, the order and the verdict of the stage.
pub(super) struct Fixture {
    pub(super) region: KernelRegion,
    pub(super) field: DistanceField,
    pub(super) order: BranchOrder,
    pub(super) plan: HairpinPlan,
    pub(super) notes: Vec<Note>,
}

/// The length (mm) of the front of the stroke `s` that its cut does not reach, and the length of that front.
pub(super) fn uncut(field: &DistanceField, s: &Stroke) -> (f64, f64) {
    let total: f64 = field.fronts()[s.front()].branches()[s.branch()].pieces().iter().map(|p| p.radius() * p.sweep().abs()).sum();
    let cut: f64 = s.moves().iter().filter(|m| m.kind() == MoveKind::Cut).map(|m| m.arc().len()).sum();
    (total - cut, total)
}

pub(super) fn plan_of(region: KernelRegion, field: DistanceField) -> Fixture {
    let order = order_of(&field);
    let v = hairpin(&region, &field, &order, &input()).unwrap();
    let Verdict::Done { out, notes, .. } = v else { panic!("the hairpin plan is a done verdict") };
    Fixture { region, field, order, plan: out, notes }
}

/// Control 4, planned one time for the tests of the hairpin laws.
pub(super) fn control_4() -> &'static Fixture {
    static F: OnceLock<Fixture> = OnceLock::new();
    F.get_or_init(|| {
        let r = control4();
        let f = run(&r, p(S4.0, S4.1), STEP, RHO0);
        plan_of(r, f)
    })
}

/// The corners of the diamond pocket (a square turned 45 deg) of the radius `r`.
pub(super) fn diamond_region(r: f64) -> KernelRegion {
    pocket(poly(&[(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)]), vec![])
}

/// A diamond pocket R25 planned from its centre with the first front 12: four strokes of its 17 need a shorter turn-back (the test finds them).
pub(super) fn diamond() -> &'static Fixture {
    static F: OnceLock<Fixture> = OnceLock::new();
    F.get_or_init(|| {
        let r = diamond_region(25.0);
        let f = run(&r, p(0.0, 0.0), STEP, 12.0);
        plan_of(r, f)
    })
}
