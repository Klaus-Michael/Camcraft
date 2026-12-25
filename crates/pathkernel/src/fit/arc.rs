//! Implements the arc of the fit stage and its exact bound (#4895 step a7, design `docs/design/path-kernel-k0-rev3.md` 4.6; `docs/decisions/4895-a7-fit-round-runs.md`): the circle through three points of a run and the sagitta bound of each chord of the run (plane geometry of the circle; RS-274 / ISO 6983 circular interpolation, Z linear in the sweep).
//!
//! The bound is exact, not sampled: for each chord of the run, the sagitta
//! `r (1 - cos(d / 2))` of its sweep `d`, plus the worse radial error of
//! its two ends, plus the worse depth error of its two ends (the depth runs
//! linear in the sweep). It is the bound of the converter's entry check
//! (`crates/motion/src/kernel_emit/entry_arcs.rs`, check 1, decision
//! `docs/decisions/4895-a7-converter-entry-arcs.md`), for one chord of at
//! most a half turn.

use super::{FIT_TOL, MAX_ARC_SWEEP, MAX_FIT_COORD};
use crate::{Point2, finite};
use std::f64::consts::TAU;

/// The slack (rad) of the sweep cap: a half turn proved from points that sit
/// on the circle to the last bit still counts as a half turn.
const SWEEP_SLACK: f64 = 1e-9;

/// One circular arc of a fit: from its first point to its last, about its
/// centre, counter-clockwise (G3) for a positive sweep, its depth linear in
/// the sweep. The ends are the points of the run, so two arcs of one fit meet
/// at the same point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitArc {
    from: Point2,
    to: Point2,
    centre: Point2,
    radius: f64,
    start: f64,
    sweep: f64,
    z0: f64,
    z1: f64,
}

impl FitArc {
    /// The first point.
    #[must_use]
    pub fn from(&self) -> Point2 {
        self.from
    }
    /// The last point.
    #[must_use]
    pub fn to(&self) -> Point2 {
        self.to
    }
    #[must_use]
    pub fn centre(&self) -> Point2 {
        self.centre
    }
    #[must_use]
    pub fn radius(&self) -> f64 {
        self.radius
    }
    /// The angle (rad, from +X) of the first point about the centre.
    #[must_use]
    pub fn start_angle(&self) -> f64 {
        self.start
    }
    /// The signed sweep (rad): positive is counter-clockwise (G3). Its size
    /// is above 0 and at most [`MAX_ARC_SWEEP`].
    #[must_use]
    pub fn sweep(&self) -> f64 {
        self.sweep
    }
    /// True for a counter-clockwise arc (G3).
    #[must_use]
    pub fn ccw(&self) -> bool {
        self.sweep > 0.0
    }
    #[must_use]
    pub fn start_depth(&self) -> f64 {
        self.z0
    }
    #[must_use]
    pub fn end_depth(&self) -> f64 {
        self.z1
    }
    /// The point and the depth at the fraction `t` (0 to 1) of the sweep.
    #[must_use]
    pub fn point(&self, t: f64) -> (Point2, f64) {
        let t = t.clamp(0.0, 1.0);
        let a = self.start + self.sweep * t;
        (Point2::new(self.centre.x + self.radius * a.cos(), self.centre.y + self.radius * a.sin()), self.z0 + (self.z1 - self.z0) * t)
    }
    /// The unit direction of motion at the fraction `t` of the sweep.
    pub(super) fn tangent(&self, t: f64) -> Point2 {
        let a = self.start + self.sweep * t.clamp(0.0, 1.0);
        let s = self.sweep.signum();
        Point2::new(-s * a.sin(), s * a.cos())
    }
}

/// The result of one run: an arc within the tolerance, a run on no circle
/// (its points are in one line, or the centre is out of range), or a run
/// that a circle holds only with a larger error or sweep.
pub(super) enum Try {
    Fits(FitArc),
    Straight,
    Off,
}

/// The centre of the circle through `a`, `b` and `c`; none when the three are
/// in one line or the centre is not finite or out of range.
fn centre3(a: Point2, b: Point2, c: Point2) -> Option<Point2> {
    let (bx, by, cx, cy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
    let d = 2.0 * (bx * cy - by * cx);
    if d == 0.0 || !d.is_finite() {
        return None;
    }
    let (b2, c2) = (bx * bx + by * by, cx * cx + cy * cy);
    let (ux, uy) = ((cy * b2 - by * c2) / d, (bx * c2 - cx * b2) / d);
    let o = Point2::new(a.x + ux, a.y + uy);
    (finite(&[o.x, o.y]) && o.x.abs() <= MAX_FIT_COORD && o.y.abs() <= MAX_FIT_COORD).then_some(o)
}

/// The forward angle (0 to 2 pi) from `a` to `b` in the sense `ccw`.
fn forward(a: f64, b: f64, ccw: bool) -> f64 {
    let d = if ccw { b - a } else { a - b };
    d.rem_euclid(TAU)
}

/// The arc through the run `run` (three points or more): the circle through
/// its first, middle and last points, if the run goes forward on it (in the
/// sense of the three points) by more than 0 and at most [`MAX_ARC_SWEEP`],
/// and the bound of each chord is at most [`FIT_TOL`].
pub(super) fn try_run(run: &[(Point2, f64)]) -> Try {
    let n = run.len();
    if n < 3 {
        return Try::Off;
    }
    let (a, m, b) = (run[0].0, run[n / 2].0, run[n - 1].0);
    let Some(c) = centre3(a, m, b) else { return Try::Straight };
    let ccw = (m.x - a.x) * (b.y - m.y) - (m.y - a.y) * (b.x - m.x) > 0.0;
    let r = (a.x - c.x).hypot(a.y - c.y);
    let ang = |p: Point2| (p.y - c.y).atan2(p.x - c.x);
    let start = ang(a);
    // The sweep at each point, from the first. A chord that goes back on the
    // circle adds almost a full turn, so the cap below refuses it.
    let mut th = Vec::with_capacity(n);
    th.push(0.0);
    for w in run.windows(2) {
        th.push(th[th.len() - 1] + forward(ang(w[0].0), ang(w[1].0), ccw));
    }
    let total = th[n - 1];
    if !(total > 0.0 && total <= MAX_ARC_SWEEP + SWEEP_SLACK) {
        return Try::Off;
    }
    let (z0, z1) = (run[0].1, run[n - 1].1);
    let err = |k: usize| {
        let (p, z) = run[k];
        ((p.x - c.x).hypot(p.y - c.y) - r).abs() + (z - (z0 + (z1 - z0) * th[k] / total)).abs()
    };
    let mut worst: f64 = 0.0;
    for k in 1..n {
        let d = th[k] - th[k - 1];
        worst = worst.max(r * (1.0 - (0.5 * d).cos()) + err(k - 1).max(err(k)));
    }
    if worst.is_nan() || worst > FIT_TOL {
        return Try::Off;
    }
    let sweep = if ccw { total } else { -total };
    Try::Fits(FitArc { from: a, to: b, centre: c, radius: r, start, sweep, z0, z1 })
}
