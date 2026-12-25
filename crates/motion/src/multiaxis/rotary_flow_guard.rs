//! The swept-ball guard of the Rotary Flow kernel (#2824, review of
//! PR #3630): safe stations do not prove a safe cut. Each emitted move
//! carries the ball center along a segment, and the guard proves that
//! segment clear of every facet by the EXACT segment-to-triangle
//! distance - the point, edge and face reduction of Ericson, "Real-Time
//! Collision Detection" 5.1 (the sim's `dist_seg_tri` law, written for
//! this crate, which does not depend on the sim).
//!
//! A posed move also turns its tool axis. The controller interpolates
//! the tip and the axis; the ball center then leaves the straight
//! segment by at most `r * (1 - cos(theta / 2))`, where `theta` is the
//! angle between the two poses (the normalized blend of two unit
//! vectors has the length `cos` of half the angle at its worst). The
//! guard adds that bound to the clearance that it demands, so the
//! proof covers the interpolated sweep too (a chord of a longer blend: `piece_drift`, #7343).
//!
//! The lateral shift (#6037) changes neither law. The centres are
//! rebuilt from the emitted tip and pose (`tip + r·pose`), wherever
//! the frame placed them, and the drift bound reads only the angle
//! between the two poses and `r` - it never assumes that the centre
//! stands on the radial through the axis.
//!
//! Provenance: closest-point queries between convex primitives from
//! Ericson (2005), chapter 5; the interpolated-axis bound is elementary
//! vector geometry. No vendor material consulted.

use crate::cl::Toolpath;
use crate::finishing3d::seg_tri;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::rotary_flow_guard_sweep::{
    Demand, arc_dev, axis_drift, center, piece_drift, pose_at, refusal,
};
use super::rotary_flow_pass::TOUCH;

/// The pose a move without one stands under (`retip::tip_of`'s own
/// fallback: world up).
const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// The smallest distance from the segment `a -> b` to the facets whose
/// boxes come within `reach` of the segment's own box (a facet farther
/// away is at least `reach` off, so it cannot lower an answer below
/// `reach`). Infinite in empty air. Non-finite input reads 0: it fails
/// every clearance test closed.
pub(super) fn seg_clearance(
    a: Point3,
    b: Point3,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    reach: f64,
) -> f64 {
    if !(a.is_finite() && b.is_finite() && reach.is_finite()) {
        return 0.0;
    }
    let (x0, x1) = (a.x.min(b.x) - reach, a.x.max(b.x) + reach);
    let (y0, y1) = (a.y.min(b.y) - reach, a.y.max(b.y) + reach);
    let (z0, z1) = (a.z.min(b.z) - reach, a.z.max(b.z) + reach);
    let mut best = f64::INFINITY;
    for (f, bx) in facets.iter().zip(boxes) {
        if x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5] {
            continue;
        }
        best = best.min(seg_tri(a, b, f));
    }
    best
}

/// The proof over the whole program: every move's ball sweep keeps
/// the ball radius `r` (less the oracle's float allowance) off every
/// facet, with the interpolated-axis drift added. A straight move is
/// one segment; an arc move is its own chord flattening at `tol` (the
/// codebase's one sagitta law, `Move::segments3`), each chord proved
/// like a straight move - with the arc's own deviation added: between
/// its exact joints the arc leaves its chords by up to the chord
/// budget, so the demanded clearance carries that sagitta and the box
/// pre-filter reaches that far past each chord (a facet the chords
/// pass but the bulge meets is read, never skipped). The first move
/// that cannot be proved refuses the program by name, at its own spot
/// - never posted. `kind` names the planning kind in the refusal.
///
/// The refusal states the demanded clearance and its parts (#7169).
pub(super) fn prove_path(kind: &str, path: &Toolpath, facets: &[Triangle], boxes: &[[f64; 6]], r: f64, tol: f64) -> Result<(), GenError> {
    prove_within(kind, path, facets, boxes, r, tol, 0.0)
}

/// [`prove_path`] allowing each move `slack` mm under the ball: a plan
/// held only within its tolerance (Rotary Parallel's raster, #7472).
pub(super) fn prove_within(
    kind: &str,
    path: &Toolpath,
    facets: &[Triangle],
    boxes: &[[f64; 6]],
    r: f64,
    tol: f64,
    slack: f64,
) -> Result<(), GenError> {
    let mut prev: Option<[f64; 3]> = None;
    for (i, m) in path.moves.iter().enumerate() {
        let p1 = m.axis.or(prev).unwrap_or(UP);
        let p0 = prev.unwrap_or(p1);
        // An arc move's chords are exact at their joints, and between
        // them the arc leaves each chord by up to its true sagitta -
        // read from the chord count `segments3` actually made, so a
        // chord cap that binds makes the demanded deviation grow. The
        // pose is the controller's own blend: every chord carries the
        // poses interpolated at its own two fractions [j/n, (j+1)/n],
        // and its demand the drift between them - the whole move's end
        // poses stamped on every sub-chord proved nothing about the
        // chords in between. A turning blend's chord: `piece_drift`.
        let segs = m.segments3(tol);
        let n = segs.len().max(1) as f64;
        let turns = segs.len() > 1 && p0 != p1;
        let dev = arc_dev(m, segs.len(), turns);
        for (j, (a, b)) in segs.iter().enumerate() {
            let (t0, t1) = (j as f64 / n, (j as f64 + 1.0) / n);
            let (pa, pb) = (pose_at(p0, p1, t0), pose_at(p0, p1, t1));
            // A half-turn blend pivots the ball center through the
            // tip: a whole radius of swing no chord bound covers.
            let pivot = pa.is_none() || pb.is_none();
            let (pa, pb) = (pa.unwrap_or(p1), pb.unwrap_or(p1));
            let drift = if turns && !pivot { piece_drift(p0, p1, t0, t1, r) } else { axis_drift(pa, pb, r) };
            let mut need = r - TOUCH - slack + drift + dev;
            if pivot {
                need += r;
            }
            let (c0, c1) = (center(*a, pa, r), center(*b, pb, r));
            let got = seg_clearance(c0, c1, facets, boxes, need + 1e-6);
            if got.is_nan() || need.is_nan() || got < need {
                let parts = Demand { r, drift, dev, pivot };
                let msg = refusal(kind, i + 1, m.kind, got, need, parts);
                return Err(GenError::invalid_at(msg, c1));
            }
        }
        prev = Some(p1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::MoveKind;

    fn p3(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    #[test]
    fn seg_tri_reads_endpoints_edges_and_piercing() {
        let t = Triangle::new(p3(0.0, 0.0, 0.0), p3(4.0, 0.0, 0.0), p3(0.0, 4.0, 0.0));
        // Pierces the face.
        assert_eq!(seg_tri(p3(1.0, 1.0, -1.0), p3(1.0, 1.0, 1.0), &t), 0.0);
        // Above the face: the endpoint is nearest.
        assert!((seg_tri(p3(1.0, 1.0, 2.0), p3(1.0, 1.0, 3.0), &t) - 2.0).abs() < 1e-12);
        // Both endpoints far, the middle passes 0.5 over an edge: only
        // the edge pair witnesses it.
        let d = seg_tri(p3(2.0, -3.0, 0.5), p3(2.0, 3.0, 0.5), &t);
        assert!((d - 0.5).abs() < 1e-12, "{d}");
    }

    #[test]
    fn axis_drift_is_zero_for_a_held_pose_and_grows_with_the_turn() {
        assert!(axis_drift(UP, UP, 1.0).abs() < 1e-15);
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let d = axis_drift(UP, [s, 0.0, s], 1.0);
        let want = 1.0 - (std::f64::consts::PI / 8.0).cos();
        assert!((d - want).abs() < 1e-12, "{d} vs {want}");
    }

    #[test]
    fn an_arc_bulging_toward_a_facet_past_its_chords_is_refused() {
        use crate::cl::Move;
        use crate::geo2d::Point2;
        // A 1 mm ball rides a semicircular arc (r 1 about (1, 0)), pose
        // up, so the ball center traces the arc one radius above it.
        // At chord budget 0.05 the arc flattens to five chords whose
        // sagitta is 0.0489 and whose apex lands exactly mid-chord -
        // the arc leaves its chords by the full sagitta right there.
        // The facet stands 1.02 off every chord (the pre-fix proof's
        // own read, reconstructed below: past its reach, so it never
        // even measured the facet) but only 0.971 off the arc's apex -
        // inside the ball's clearance. The proof must read the arc's
        // own deviation, not its chords' lines, and refuse the move.
        let arc = Move::new(MoveKind::Feed, p3(2.0, 0.0, 0.0), p3(0.0, 0.0, 0.0), Some(100.0))
            .with_arc(Point2::new(1.0, 0.0), true);
        let path = Toolpath {
            moves: vec![arc],
            ..Toolpath::default()
        };
        let r = 1.0;
        let tol = 0.05;
        let need_old = r - TOUCH;
        let facet = Triangle::new(
            p3(-2.0, 1.971, -2.0),
            p3(6.0, 1.971, -2.0),
            p3(2.0, 1.971, 6.0),
        );
        let facets = vec![facet];
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        // The true sweep violates: the arc's apex stands 0.971 off the
        // facet, inside the ball radius.
        let true_min = (0..512)
            .map(|k| {
                let th = std::f64::consts::PI * k as f64 / 511.0;
                let q = p3(1.0 + th.cos(), th.sin(), 1.0);
                seg_tri(q, q, &facet)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            true_min < need_old,
            "the arc's apex stands {true_min:.4} off the facet, clear of the {r} mm ball"
        );
        // The chords alone clear it - what the pre-fix proof saw. The
        // facet is past the chords' own reach, so its read is infinite.
        let chord_min = arc
            .segments3(tol)
            .iter()
            .map(|&(a, b)| {
                let (c0, c1) = (center(a, UP, r), center(b, UP, r));
                seg_clearance(c0, c1, &facets, &boxes, need_old + 1e-6)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            chord_min >= need_old,
            "the chords stand {chord_min:.4} off the facet - the pre-fix proof passes them"
        );
        // The proof over the arc itself refuses, by name.
        let err = prove_path("Rotary Flow", &path, &facets, &boxes, r, tol)
            .expect_err("an arc that bulges past its chords' clearance is refused");
        assert!(
            err.to_string().contains("feed move"),
            "the refusal names the move: {err}"
        );
    }

    #[test]
    fn a_chord_capped_arc_demands_its_true_sagitta_not_its_budget() {
        use crate::cl::Move;
        use crate::geo2d::Point2;
        // The cap law: a tolerance small enough to bind MAX_ARC_CHORDS
        // (1024) gets coarser chords, and their sagitta is far over the
        // budget. The 0.9 rad arc of a 100 m radius at 0.00225 asks
        // ~4200 chords and gets 1024: the true sagitta is
        // 100000*(1-cos(0.9/2048)) = 0.009656 mm, 4.3x the claimed
        // budget. The facet stands between the two demands: the
        // budgeted proof passes it (its read never even reaches that
        // far), the true-sagitta proof refuses - and the refusal is
        // honest, the arc's apex really does stand inside the ball's
        // clearance. The apex is set a chord MIDPOINT (start angle
        // 511.5 chords in), so the facet faces a chord's interior, not
        // a joint the two proofs share.
        let step = 0.9 / 1024.0;
        let a0 = std::f64::consts::FRAC_PI_2 - 511.5 * step;
        let a1 = a0 + 0.9;
        let arc = Move::new(
            MoveKind::Feed,
            p3(100_000.0 * a0.cos(), 100_000.0 * a0.sin(), 0.0),
            p3(100_000.0 * a1.cos(), 100_000.0 * a1.sin(), 0.0),
            None,
        )
        .with_arc(Point2::new(0.0, 0.0), true);
        let path = Toolpath {
            moves: vec![arc],
            ..Toolpath::default()
        };
        let r = 1.0;
        let tol = 0.00225;
        let segs = path.moves[0].segments3(tol);
        assert_eq!(
            segs.len(),
            1024,
            "the cap must bind for this pin: {} chords",
            segs.len()
        );
        let sagitta = 100_000.0 * (1.0 - (0.9f64 / 2048.0).cos());
        assert!(
            sagitta > tol,
            "the capped sagitta {sagitta:.6} must exceed the {tol} budget"
        );
        let need_old = r - TOUCH + tol; // the budgeted proof's demand
        let need_new = r - TOUCH + sagitta; // the true-sagitta proof's demand
        // A facet plane just past the arc's apex, between the two
        // demands: chord clearance 0.996 + 0.009656 >= need_old, but
        // under need_new, and the apex itself stands 0.996 off it -
        // inside the ball radius.
        let y_f = 100_000.0 + 0.996;
        let facet = Triangle::new(
            p3(-200.0, y_f, -2.0),
            p3(200.0, y_f, -2.0),
            p3(0.0, y_f, 8.0),
        );
        let facets = vec![facet];
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        // The chord lines stand over the budgeted demand: the old proof
        // passed this facet.
        let chord_min = segs
            .iter()
            .map(|&(a, b)| {
                let (c0, c1) = (center(a, UP, r), center(b, UP, r));
                seg_clearance(c0, c1, &facets, &boxes, need_old + 1e-6)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            chord_min >= need_old,
            "the chords stand {chord_min:.4} off the facet - the budgeted proof passes them"
        );
        // The true sweep violates: the apex stands 0.996 off the facet
        // (sampled fine around the apex - a coarse sweep stands past
        // the facet's own reach and reads nothing).
        let true_min = (-256..256)
            .map(|k| {
                let th = std::f64::consts::FRAC_PI_2 + 0.01 * k as f64 / 256.0;
                let q = p3(100_000.0 * th.cos(), 100_000.0 * th.sin(), 1.0);
                seg_clearance(q, q, &facets, &boxes, need_new + 1e-6)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            true_min < r - TOUCH,
            "the arc's apex stands {true_min:.4} off the facet, inside the ball"
        );
        // The true-sagitta proof refuses, by name.
        let err = prove_path("Rotary Flow", &path, &facets, &boxes, r, tol)
            .expect_err("a chord-capped arc's true sagitta must be demanded");
        assert!(
            err.to_string().contains("feed move"),
            "the refusal names the move: {err}"
        );
    }

    #[test]
    fn a_rotating_pose_arc_is_proved_chord_by_chord_not_stamped() {
        use crate::cl::Move;
        use crate::geo2d::Point2;
        // The pose law: a move that turns its axis carries the poses
        // interpolated at every chord's own fractions. The old proof
        // stamped the whole move's end pose on every sub-chord's end:
        // on this 1 mm semicircle (pose up into pose +X, entered from
        // a first move that holds the up pose) that flung each chord's
        // end 0.757 mm out of the true path - and refused a wall the
        // real sweep clears by a wide margin. The pin proves the safe
        // move, and shows the stamped read would have refused it.
        let approach = Move::new(MoveKind::Plunge, p3(2.0, 0.0, 2.0), p3(2.0, 0.0, 0.0), None)
            .attach_axis(Some(UP));
        let arc = Move::new(MoveKind::Feed, p3(2.0, 0.0, 0.0), p3(0.0, 0.0, 0.0), Some(100.0))
            .with_arc(Point2::new(1.0, 0.0), true)
            .attach_axis(Some([1.0, 0.0, 0.0]));
        let path = Toolpath {
            moves: vec![approach, arc],
            ..Toolpath::default()
        };
        let r = 1.0;
        let tol = 0.05; // five chords, sagitta 0.0489 under the budget
        // A wall the stamped path reaches into (its chord 0 ends at
        // x 2.809) but the true path clears (its farthest center x is
        // 1 + max(cos(th) + pose_x(t)) ~ 2.07).
        let facet = Triangle::new(p3(3.2, -2.0, -2.0), p3(3.2, 6.0, -2.0), p3(3.2, 0.0, 8.0));
        let facets = vec![facet];
        let boxes = super::super::rotary_flow_pass::boxes_of(&facets);
        // The stamped read: chord 0's end carries the end pose, and its
        // center stands 0.391 off the wall - inside the stamped proof's
        // own demand (ball radius, whole-move drift, budget sagitta).
        let need_old = r - TOUCH + axis_drift(UP, [1.0, 0.0, 0.0], r)
            + 2.0 * r * (std::f64::consts::PI / 20.0).sin().powi(2);
        let chord0_end = p3((36.0f64.to_radians()).cos() + 1.0, 36.0f64.to_radians().sin(), 0.0);
        let stamped_clear = seg_clearance(
            center(p3(2.0, 0.0, 0.0), UP, r),
            center(chord0_end, [1.0, 0.0, 0.0], r),
            &facets,
            &boxes,
            need_old + 1e-6,
        );
        assert!(
            stamped_clear < need_old,
            "the stamped read measures {stamped_clear:.4} - it would have refused"
        );
        // The true interpolated sweep: sample the controller's blend.
        let true_min = (0..512)
            .map(|k| {
                let t = k as f64 / 511.0;
                let th = std::f64::consts::PI * t;
                let tip = p3(1.0 + th.cos(), th.sin(), 0.0);
                let pose = pose_at(UP, [1.0, 0.0, 0.0], t).expect("the blend is defined");
                let c = center(tip, pose, r);
                seg_clearance(c, c, &facets, &boxes, r)
            })
            .fold(f64::INFINITY, f64::min);
        assert!(
            true_min >= r - TOUCH,
            "the true sweep stands {true_min:.4} off the wall - inside the ball's clearance"
        );
        // The chord-by-chord proof passes the move.
        prove_path("Rotary Flow", &path, &facets, &boxes, r, tol)
            .expect("a posed arc's chords carry their own interpolated poses");
    }
}
