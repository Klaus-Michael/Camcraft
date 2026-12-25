//! The pose and arc read of the swept-ball guard (#2824, split out
//! of `rotary_flow_guard` for the 400-line law, #6461): the ball
//! center a move's tip and pose state, the worst drift of that
//! center while the controller blends one pose into the next, the
//! sagitta an arc move's chords can carry, the blended pose at a
//! fraction of a move, and the refusal's word for a move kind. Moved
//! verbatim - the proof reads them exactly as before. The refusal text
//! (#7169) lives here too: it states the clearance the proof demands
//! and each part of it, so a read between the ball radius and the
//! demand does not read as a contradiction.
//!
//! Provenance: the interpolated-axis bound is elementary vector
//! geometry; the sagitta law is the codebase's own (`Move::segments3`).
//! No vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

/// The ball center a move's tip and pose state (the pivot law, the
/// inverse of `retip::tip_of`).
pub(super) fn center(tip: Point3, pose: [f64; 3], r: f64) -> Point3 {
    Point3::new(
        tip.x + pose[0] * r,
        tip.y + pose[1] * r,
        tip.z + pose[2] * r,
    )
}

/// The worst sideways drift of the ball center when the controller
/// blends the unit pose `p0` into `p1`: `r * (1 - cos(theta / 2))`.
pub(super) fn axis_drift(p0: [f64; 3], p1: [f64; 3], r: f64) -> f64 {
    let c = (p0[0] * p1[0] + p0[1] * p1[1] + p0[2] * p1[2]).clamp(-1.0, 1.0);
    // cos(theta / 2) = sqrt((1 + cos theta) / 2)
    r * (1.0 - (0.5 * (1.0 + c)).sqrt())
}

/// The worst distance of the ball center from the straight segment
/// between its two read ends over the piece `[t0, t1]` of a move whose
/// pose blends `p0` into `p1` over the WHOLE move (#7343).
/// `axis_drift` of the piece's end poses is exact only for the whole
/// blend: on a piece, `|L(t0)| != |L(t1)|` and the normalized pose
/// runs ahead of the straight line between them, along the chord too.
/// The piece is charged `max(axis_drift, min(split, curvature))`, both
/// sound (decision 7343): `split` = drift `+ r sin(D/2) |rho0 - rho1|
/// / (2 min rho)` (the blend rewritten on the piece's own end poses),
/// `curvature` = `r h^2/8 (2/sqrt 3) |p1 - p0|^2 / min|L|^2` (the
/// interpolation error under `|N''| <= (2/sqrt 3)|L'|^2/|L|^2`).
/// Never below today's drift; NaN on non-finite input (fails closed).
/// The caller reads a degenerate blend (a pivot) itself.
pub(super) fn piece_drift(p0: [f64; 3], p1: [f64; 3], t0: f64, t1: f64, r: f64) -> f64 {
    let blend = |t: f64| [0, 1, 2].map(|i| p0[i] + (p1[i] - p0[i]) * t);
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (l0, l1) = (blend(t0), blend(t1));
    let (rho0, rho1) = (len(l0), len(l1));
    let (a, b) = (l0.map(|x| x / rho0), l1.map(|x| x / rho1));
    let drift = axis_drift(a, b, r);
    let c = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0);
    let split = drift + r * (0.5 * (1.0 - c)).sqrt() * (rho0 - rho1).abs() / (2.0 * rho0.min(rho1));
    let d = [0, 1, 2].map(|i| p1[i] - p0[i]);
    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    // |L|^2 is a convex quadratic in t: its least on the piece is at
    // the foot of the origin on the blend line, clamped to the piece.
    let foot = if dd > 0.0 { -(p0[0] * d[0] + p0[1] * d[1] + p0[2] * d[2]) / dd } else { t0 };
    let low = len(blend(foot.clamp(t0, t1)));
    let h = t1 - t0;
    let curvature = r * h * h / 8.0 * (2.0 / 3f64.sqrt()) * dd / (low * low);
    let bound = split.min(curvature);
    if drift.is_nan() || bound.is_nan() {
        return f64::NAN;
    }
    drift.max(bound)
}

/// The sagitta an arc move's `segments3` chords can carry, read from
/// the arc itself and from the chord count the tessellation ACTUALLY
/// made - the codebase's one sagitta law, the read `machining2d`'s
/// chain room and `cl::rotary` make before they split: a circle's
/// chords stand off by `2 r sin^2(step/4)` over the per-chord sweep
/// `step`; where the end radii differ (`arc_chords`' thread ramp) the
/// radius runs linear in the sweep and a chord stays within
/// `hypot(radius, 2|dr|/sweep) * step^2/8`. The count comes off
/// `segments3`'s own output, so the chord cap's coarsening is read
/// too: a tolerance small enough to bind `MAX_ARC_CHORDS` gets the
/// true - larger - deviation, never the budget it asked for. A
/// degenerate arc is one straight chord and carries none; a non-finite
/// arc read is NaN, which fails every clearance test closed and
/// refuses the move by name. `synced` (#7343): a move that turns its
/// pose is read at the SAME fraction on the arc and on the chord - the
/// ball center is compared with the proof segment's point at the
/// pose's own fraction - so a circle takes the interpolation form
/// `radius * step^2/8` too, never below its sagitta.
pub(super) fn arc_dev(m: &Move, chords: usize, synced: bool) -> f64 {
    let Some(arc) = m.arc else {
        return 0.0;
    };
    let (radius, sweep) = arc.radius_sweep(m.from, m.to);
    if !(radius.is_finite() && sweep.is_finite() && arc.center.x.is_finite() && arc.center.y.is_finite()) {
        return f64::NAN;
    }
    if sweep <= 0.0 {
        return 0.0; // degenerate: one straight chord, the proof is exact
    }
    let (cu, cv) = arc.plane.center_uv(arc.center);
    let end_radius = |at: Point3| {
        let (u, v, _) = arc.plane.uvw(at);
        ((u - cu).powi(2) + (v - cv).powi(2)).sqrt()
    };
    let change = (end_radius(m.to) - end_radius(m.from)).abs();
    let step = sweep / chords.max(1) as f64;
    if change > 0.0 || synced {
        radius.hypot(2.0 * change / sweep) * step * step / 8.0
    } else {
        2.0 * radius * (step / 4.0).sin().powi(2)
    }
}

/// The unit pose the controller holds at fraction `t` of a move's
/// pose blend: the linear blend of `p0` into `p1`, normalized (the
/// module header's own blend law). `None` when the blend degenerates -
/// a half-turn pivot, whose ball center swings a whole radius; the
/// caller demands that radius.
pub(super) fn pose_at(p0: [f64; 3], p1: [f64; 3], t: f64) -> Option<[f64; 3]> {
    let l = [
        p0[0] + (p1[0] - p0[0]) * t,
        p0[1] + (p1[1] - p0[1]) * t,
        p0[2] + (p1[2] - p0[2]) * t,
    ];
    let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
    (n.is_finite() && n > 1e-12).then_some([l[0] / n, l[1] / n, l[2] / n])
}

/// What a move does, in the refusal's words.
fn what(k: MoveKind) -> &'static str {
    match k {
        MoveKind::Rapid => "rapid",
        MoveKind::Plunge => "plunge",
        _ => "feed move",
    }
}

/// The parts of the clearance that the proof demands of one chord:
/// the ball radius `r`, the interpolated-axis drift, the arc's chord
/// deviation, and a half-turn pivot's whole radius.
#[derive(Clone, Copy)]
pub(super) struct Demand {
    pub r: f64,
    pub drift: f64,
    pub dev: f64,
    pub pivot: bool,
}

/// The refusal of move `n` (1-based) whose sweep stands `got` off the
/// part, under the demand `need` (#7169). It states the demand and
/// each part that is present, so a read past the ball radius but
/// under the demand reads as the refusal it is. A part that cannot be
/// read (non-finite) is named as such.
pub(super) fn refusal(kind: &str, n: usize, k: MoveKind, got: f64, need: f64, d: Demand) -> String {
    let mut parts = format!("ball {:.3}", d.r);
    if d.drift > 0.0 || !d.drift.is_finite() {
        parts += &format!(", axis turn +{:.4}", d.drift);
    }
    if d.dev > 0.0 || !d.dev.is_finite() {
        parts += &format!(", arc chord +{:.4}", d.dev);
    }
    if d.pivot {
        parts += &format!(", half-turn pivot +{:.3}", d.r);
    }
    let demand = if need.is_finite() {
        format!("the proof demands {need:.4} mm")
    } else {
        "the proof cannot read the clearance it demands".to_string()
    };
    format!(
        "{kind}: move {n} (a {}) sweeps the ball {:.4} mm off the part; {demand} ({parts}) - no \
         clear path is proved to this station; pick guides on exposed ground, raise the \
         clearance, or use a smaller ball",
        what(k),
        got.max(0.0),
    )
}
