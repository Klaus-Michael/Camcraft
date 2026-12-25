//! The pose along a move whose pose CHANGES (M13.7's last owed item):
//! a coordinated 5-axis block leans from the pose held coming in to
//! the one it states while its tip travels, and the material the tool
//! sweeps at the poses between is as real as at either end. The solid
//! law (b2, [`super::solid`]) and the posed-contact law (f2,
//! [`super::contact`]) read a move at its end pose; this module hands
//! them the intermediate poses, by the controller's own rule, which is
//! [`super::posed_steel`]'s: the pose is modal (a move stating nothing
//! keeps the one held), the letters lerp between the two poses
//! ([`crate::cl::pose`]), the tip rides its straight line (an arc its
//! chords), and each piece is cut into intervals no longer than
//! [`STEP`] of travel at the stack's far end - tip travel plus reach
//! times the pose's turn - capped at [`MAX_STEPS`], never unbounded.
//!
//! Only a move whose two poses differ is this module's for the part
//! laws: a constant-pose or upright move yields no interval through
//! [`change`], so its law keeps its verdict and its cost
//! byte-identical. The fixture sweep ([`super::posed_steel`]) walks
//! EVERY posed move through [`intervals`] (a constant pose is the
//! same walk with no turn), and reads each interval's [`Interval::swing`]:
//! the farthest any pose INSIDE the interval strays from `am`, proven
//! from the letter rate rather than sampled at the ends - A and C turn
//! the axis at most one radian per radian and B at most |cos A| (#4262),
//! so the axis travels no more than the letters' weighted sweep
//! (M13.8's continuous pose).
//!
//! Provenance: the modal pose law is RS-274's; bounded sampling of a
//! swept pose is textbook (Ericson, "Real-Time Collision Detection",
//! public material). Our own design; no vendor source consulted.

use crate::cl::{angles_to_axis, axis_to_angles, normalize_axis, Move, Toolpath};
use crate::geometry::Point3;

/// Interval travel cap at the stack's far end, mm (posed_steel's).
const STEP: f64 = 0.5;
/// Intervals per piece cap (posed_steel's).
const MAX_STEPS: usize = 4096;
/// Two poses closer than this (radians) are one pose: no change.
const SAME_POSE: f64 = 1e-9;

/// One interval of a posed move: the tip from `p0` to `p1` (`pm`
/// their midpoint) under the pose `am` held at the midpoint, the
/// poses `a0`/`a1` held at its ends, and `swing` the proven bound
/// (radians) on the angle between `am` and ANY pose the interval
/// holds - never under the end poses' own angles.
#[derive(Clone, Copy, Debug)]
pub(super) struct Interval {
    pub p0: Point3,
    pub p1: Point3,
    pub pm: Point3,
    pub am: [f64; 3],
    pub a0: [f64; 3],
    pub a1: [f64; 3],
    pub swing: f64,
}

/// A move's pose as stated: an axis, or `None` for the upright.
pub(super) type Pose = Option<[f64; 3]>;

/// The (from, to) pose of every move by the modal rule: the first
/// move starts on its own stated pose; every move starts on the pose
/// held coming in and ends on the one it states, or keeps the held
/// one when it states nothing. `None` is the upright.
pub(super) fn poses(path: &Toolpath) -> Vec<(Pose, Pose)> {
    let mut held: Option<[f64; 3]> = path.moves.first().and_then(|m| m.axis);
    path.moves
        .iter()
        .map(|m| {
            let from = held;
            let to = m.axis.or(held);
            held = to;
            (from, to)
        })
        .collect()
}

/// The unit poses of a move whose pose changes, `None` when it does
/// not (both the same axis, or both upright): that move is not this
/// module's.
pub(super) fn change(from: Pose, to: Pose) -> Option<([f64; 3], [f64; 3])> {
    let up = [0.0, 0.0, 1.0];
    let a = from.map_or(Some(up), normalize_axis).unwrap_or(up);
    let b = to.map_or(Some(up), normalize_axis).unwrap_or(up);
    (angle(a, b) > SAME_POSE).then_some((a, b))
}

/// The intervals of a posed move `m` from pose `a` to pose `b` (the
/// same pose twice: a constant-pose walk, no turn), `reach` the stack's
/// far end above the tip (mm) and `chord_tol` the arc chord budget.
/// Empty when the move is nowhere (non-finite) - a caller that must
/// fail closed reads the move's endpoints itself.
pub(super) fn intervals(m: &Move, a: [f64; 3], b: [f64; 3], reach: f64, chord_tol: f64) -> Vec<Interval> {
    walk(m, a, b, reach, chord_tol, true, false)
}

/// [`intervals`] on the [`short_letters`]: only for a move whose turn
/// the machine posts about X the short way (the caller proves it).
pub(super) fn intervals_short_way(m: &Move, a: [f64; 3], b: [f64; 3], reach: f64, chord_tol: f64) -> Vec<Interval> {
    walk(m, a, b, reach, chord_tol, true, true)
}

/// [`intervals`] cut by the pose's turn alone - [`STEP`] of travel at
/// the stack's far end from the TURN, none from the tip's own run: for
/// a law that sweeps the tip segment exactly (the fixture mesh law,
/// #339 slice 3) and needs the intervals only to bound the swing. A
/// constant pose is one interval per chord piece.
pub(super) fn turn_intervals(m: &Move, a: [f64; 3], b: [f64; 3], reach: f64, chord_tol: f64) -> Vec<Interval> {
    walk(m, a, b, reach, chord_tol, false, false)
}

fn walk(m: &Move, a: [f64; 3], b: [f64; 3], reach: f64, chord_tol: f64, by_travel: bool, short: bool) -> Vec<Interval> {
    if !(m.from.is_finite() && m.to.is_finite()) {
        return Vec::new();
    }
    let (la, lb) = if short { short_letters(a, b) } else { (axis_to_angles(a), axis_to_angles(b)) };
    // The letters' whole sweep in radians: the axis turns at most this
    // much over the move, whatever path it traces on the sphere. The
    // axis is Rz(C) (cos A sin B, -sin A, cos A cos B): A and C turn it
    // at most one radian per radian, B only |cos A| (#4262) - at the
    // pole A = +-90 a B 0 <-> 180 flip is one pose written two ways.
    let rate = ((lb[0] - la[0]).abs() + max_abs_cos(la[0], lb[0]) * (lb[1] - la[1]).abs() + (lb[2] - la[2]).abs()).to_radians();
    let tol = if chord_tol.is_finite() && chord_tol > 0.0 { chord_tol } else { 0.01 };
    let reach = if reach.is_finite() { reach.max(0.0) } else { 0.0 };
    let pieces = m.segments3(tol);
    let total: f64 = pieces.iter().map(|(p, q)| dist(*p, *q)).sum();
    let mut done = 0.0f64;
    let mut out = Vec::new();
    for (pa, pb) in &pieces {
        let len = dist(*pa, *pb);
        let frac = |s: f64| if total > 0.0 { (done + len * s) / total } else { s };
        let turn = angle(pose(la, lb, frac(0.0)), pose(la, lb, frac(1.0)));
        let span = if by_travel { len + reach * turn } else { reach * turn };
        let n = if span.is_finite() { ((span / STEP).ceil() as usize).clamp(1, MAX_STEPS) } else { 1 };
        for j in 0..n {
            let (t0, t1) = (j as f64 / n as f64, (j + 1) as f64 / n as f64);
            let tm = 0.5 * (t0 + t1);
            let (a0, a1, am) = (pose(la, lb, frac(t0)), pose(la, lb, frac(t1)), pose(la, lb, frac(tm)));
            // From the midpoint to either end the letters sweep half the
            // interval's share of the move; a non-finite share fails
            // closed (the capsule law reads NaN as a hit).
            let bound = 0.5 * rate * (frac(t1) - frac(t0)).abs();
            let swing = angle(am, a0).max(angle(am, a1)).max(bound);
            let swing = if bound.is_finite() { swing } else { f64::NAN };
            out.push(Interval {
                p0: lerp(*pa, *pb, t0),
                p1: lerp(*pa, *pb, t1),
                pm: lerp(*pa, *pb, tm),
                am,
                a0,
                a1,
                swing,
            });
        }
        done += len;
    }
    out
}

/// The canonical letters of the unit poses `a` and `b` with `b`'s B
/// taken by whole turns to the value nearest `a`'s when they are more
/// than 180 apart: the same poses, the short way round (#8085). B is
/// `atan2(ax, az)`, so a pose under the axis reads B -180 or B 180 by
/// the sign of a zero x alone; the canonical lerp from one to the other
/// runs through B 0, the tool end over end. That is the true motion
/// where a post writes B as it comes, so only a caller whose machine
/// posts the turn about X the short way asks for these letters. A and
/// C need no rule: the canonical A is an asin in [-90, 90] and C is
/// always 0. Letters exactly 180 apart (a half turn, B 0 to B 180) keep
/// the canonical side: neither way is shorter, and either lerp passes
/// B +-90, out of the A plane.
pub(super) fn short_letters(a: [f64; 3], b: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let (la, mut lb) = (axis_to_angles(a), axis_to_angles(b));
    let d = lb[1] - la[1];
    if d.abs() > 180.0 {
        lb[1] -= 360.0 * (d / 360.0).round();
    }
    (la, lb)
}

/// The axis the letters hold `s` of the way from `a` to `b` (each
/// letter on its own straight line); upright when no vector holds them.
pub(super) fn pose(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
    let l = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s];
    angles_to_axis(l).unwrap_or([0.0, 0.0, 1.0])
}

/// The letters' whole sweep between poses `a` and `b`, radians (the
/// bound `walk` uses): the axis turns at most this much over the move,
/// whatever path the letters trace on the sphere.
pub(super) fn letter_rate(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (la, lb) = (axis_to_angles(a), axis_to_angles(b));
    ((lb[0] - la[0]).abs() + max_abs_cos(la[0], lb[0]) * (lb[1] - la[1]).abs() + (lb[2] - la[2]).abs()).to_radians()
}

/// The largest |cos| over the letter span `a0..a1` (degrees; A lerps
/// on a straight line): 1 where the span holds a multiple of 180, else
/// at an end (|cos| has no other maximum). Non-finite reads as 1.
fn max_abs_cos(a0: f64, a1: f64) -> f64 {
    let (lo, hi) = (a0.min(a1), a0.max(a1));
    if !(lo.is_finite() && hi.is_finite()) || (lo / 180.0).ceil() <= hi / 180.0 {
        return 1.0;
    }
    lo.to_radians().cos().abs().max(hi.to_radians().cos().abs()).min(1.0)
}

/// The angle between two unit axes, radians.
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    let t = d.acos();
    if t.is_finite() { t } else { std::f64::consts::PI }
}

fn lerp(a: Point3, b: Point3, s: f64) -> Point3 {
    Point3::new(a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s)
}

fn dist(a: Point3, b: Point3) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;

    /// The letters' lerp between the two poses, at `s` of the move.
    fn along(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
        pose(axis_to_angles(a), axis_to_angles(b), s)
    }

    /// [`along`] on the short-way letters.
    fn along_short(a: [f64; 3], b: [f64; 3], s: f64) -> [f64; 3] {
        let (la, lb) = short_letters(a, b);
        pose(la, lb, s)
    }

    /// Every pose INSIDE an interval - not only its ends - stays within
    /// `swing` of the midpoint pose, on a lean that turns A and B at
    /// once (the sphere path is no geodesic there, so the end poses
    /// alone would prove nothing).
    #[test]
    fn the_swing_bound_holds_between_the_samples() {
        let a = angles_to_axis([-70.0, 20.0, 0.0]).unwrap();
        let b = angles_to_axis([65.0, -80.0, 0.0]).unwrap();
        let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 0.0, 0.0), Some(100.0));
        let ivs = intervals(&m, a, b, 60.0, 0.01);
        assert!(ivs.len() > 100, "{} intervals", ivs.len());
        let n = ivs.len() as f64;
        for (j, iv) in ivs.iter().enumerate() {
            assert!(iv.swing.is_finite() && iv.swing >= angle(iv.am, iv.a0).max(angle(iv.am, iv.a1)));
            for k in 0..=16 {
                let s = (j as f64 + k as f64 / 16.0) / n;
                let inside = along(a, b, s);
                assert!(angle(iv.am, inside) <= iv.swing + 1e-12, "interval {j}, sample {k}");
            }
        }
    }

    /// #4262: B weighted by |cos A| still bounds every pose between the
    /// samples near the pole, where B turns the axis least; and a B
    /// 180 -> 0 flip AT the pole swings nothing (one pose, two spellings).
    #[test]
    fn the_cos_a_weighted_bound_holds_near_the_pole() {
        let cases = [
            ([-89.0, 0.0, 0.0], [-80.0, 180.0, 0.0]),
            ([85.0, -170.0, 0.0], [88.0, 30.0, 0.0]),
            ([-86.25, 180.0, 0.0], [-86.25, 0.0, 0.0]),
            ([95.0, 10.0, 5.0], [80.0, 175.0, -5.0]),
        ];
        type Walk = fn(&Move, [f64; 3], [f64; 3], f64, f64) -> Vec<Interval>;
        type Along = fn([f64; 3], [f64; 3], f64) -> [f64; 3];
        let walks: [(Walk, Along); 2] = [(intervals, along), (intervals_short_way, along_short)];
        for ((la, lb), (walk, at)) in cases.into_iter().flat_map(|c| walks.map(|w| (c, w))) {
            let (a, b) = (angles_to_axis(la).unwrap(), angles_to_axis(lb).unwrap());
            let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(0.3, 0.0, 0.0), Some(100.0));
            let ivs = walk(&m, a, b, 300.0, 0.01);
            let n = ivs.len() as f64;
            for (j, iv) in ivs.iter().enumerate() {
                for k in 0..=64 {
                    let s = (j as f64 + k as f64 / 64.0) / n;
                    let inside = at(a, b, s);
                    assert!(angle(iv.am, inside) <= iv.swing + 1e-12, "{la:?}->{lb:?} interval {j}, sample {k}");
                }
            }
        }
        let m = Move::new(MoveKind::Feed, Point3::new(0.0, 10.0, 0.0), Point3::new(0.1, 10.0, 0.0), Some(100.0));
        let ivs = intervals(&m, [0.0, 1.0, -1e-9], [0.0, 1.0, 1e-9], 320.0, 0.01);
        assert!(ivs.iter().all(|iv| iv.swing < 1e-8), "{:?}", ivs.iter().map(|iv| iv.swing).collect::<Vec<_>>());
    }

    /// #8085: a pose under the axis whose x is -0 reads B -180, the same
    /// pose with +0 reads B 180. The short-way walk turns the 0.1 deg
    /// between them; the default walk keeps the canonical letters, the
    /// long way through B 0 that a post writing B as it comes makes.
    #[test]
    fn a_b_seam_under_the_axis_walks_the_short_way_only_when_asked() {
        let under = |deg: f64, x: f64| [x, deg.to_radians().sin(), -deg.to_radians().cos()];
        let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(0.2, 0.0, 0.0), Some(100.0));
        // B -180 to 180, the reverse, and a dust x (the plane's 1e-6
        // admits it) that puts the two Bs 359.9999999 apart, not 360.
        for (xa, xb) in [(-0.0, 0.0), (0.0, -0.0), (-1e-9, 1e-9), (1e-9, -1e-9)] {
            let (a, b) = (under(12.0, xa), under(12.1, xb));
            assert!((axis_to_angles(a)[1] - axis_to_angles(b)[1]).abs() > 359.0, "a seam: {xa} {xb}");
            let ivs = intervals_short_way(&m, a, b, 160.0, 0.01);
            let turn = angle(a, b);
            assert!(!ivs.is_empty());
            for iv in &ivs {
                assert!(iv.swing <= turn + 1e-9, "{xa} {xb}: swing {} over a {turn} rad turn", iv.swing);
                assert!(angle(iv.am, a).max(angle(iv.am, b)) <= turn + 1e-9, "mid pose {:?}", iv.am);
            }
            let long = intervals(&m, a, b, 160.0, 0.01);
            assert!(long.iter().any(|iv| iv.swing > 1.0), "{xa} {xb}: the default walk lost the long way");
        }
    }

    /// A half turn (B 0 to B 180, both in the A plane) has no shorter
    /// way: the letters keep the canonical side, and the lerp passes
    /// B 90, out of the A plane, as the canonical walk does.
    #[test]
    fn a_half_turn_keeps_the_canonical_letters() {
        let (a, b) = ([0.0, 0.6, 0.8], [0.0, 0.6, -0.8]);
        let (la, lb) = short_letters(a, b);
        assert_eq!((la, lb), (axis_to_angles(a), axis_to_angles(b)));
        assert_eq!((la[1], lb[1]), (0.0, 180.0));
        assert!(pose(la, lb, 0.5)[0] > 0.5, "the half-way pose leans along +X");
    }

    /// A constant pose walks the move with no turn: one interval per
    /// STEP of tip travel, every pose the stated one, swing zero.
    #[test]
    fn a_constant_pose_walks_without_turning() {
        let a = angles_to_axis([30.0, 0.0, 0.0]).unwrap();
        let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), Some(100.0));
        let ivs = intervals(&m, a, a, 100.0, 0.01);
        assert_eq!(ivs.len(), 20);
        assert!(ivs.iter().all(|iv| iv.swing == 0.0 && iv.am == a && iv.a0 == a && iv.a1 == a));
    }

    /// A move that is nowhere yields nothing: the caller fails closed.
    #[test]
    fn a_non_finite_move_yields_no_interval() {
        let a = [0.0, 0.0, 1.0];
        let m = Move::new(MoveKind::Feed, Point3::new(f64::NAN, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), None);
        assert!(intervals(&m, a, a, 10.0, 0.01).is_empty());
    }
}
