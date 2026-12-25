//! The gouge read of a flat or bull-nose cutter on a LEANING move (#7520):
//! law (f) measures an upright straight cut with the solid sweep of the
//! real cutter; a multi-axis path holds poses that lean, and a tilted
//! flat tool stands on its RIM and its CORNER, which a ball's sphere
//! never shows. Each leaning move is cut into intervals along its tip
//! line; each interval takes the pose at its middle and sweeps the
//! cutter's real atoms through it, the poses walked by the controller's
//! rule (the letters lerp). The pose of an interval stands no more than
//! `reach * swing` off the pose it stands for; that is taken off the
//! allowance, and the interval count keeps it under half of it. The rest
//! of the allowance is read as a TRUE depth (#8168): on the cutter's core
//! ([`super::posed_erode`]), not radially, because a radial reading of a
//! sloped bull-nose corner grows by the slope and the swing does not. The
//! dip of a sharp rim into the part is read beside it (#8197,
//! [`super::posed_dip`]): the core reads it short. A move that
//! needs more intervals than [`MAX_STEPS`], or that is not straight and
//! finite, is not judged, and the caller says so by name (the post stays
//! held): never a pass.
//!
//! Provenance: swept-volume sampling of a rotating tool is textbook
//! (Ericson, "Real-Time Collision Detection", public material); our own
//! composition of `midpose` poses and the solid sweep; the core is the
//! erosion of a convex section by a disc (textbook morphology). No vendor
//! source.

use super::midpose::{self, Pose};
use super::posed_dip;
use super::posed_erode;
use super::probe::{Atom, Frame};
use super::solid_index::SolidIndex;
use super::warning::EnvelopeUnjudgedWhy;

use crate::cl::{axis_to_angles, normalize_axis, Move};
use crate::geometry::Point3;

/// The most intervals one leaning move may be cut into.
const MAX_STEPS: usize = 4096;
/// The longest tip travel of one interval, mm.
const STEP: f64 = 2.0;

fn pose_of(p: Pose) -> Option<[f64; 3]> {
    normalize_axis(p.unwrap_or([0.0, 0.0, 1.0]))
}

fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos()
}

/// Does the cutter (`atoms`, from its tip) gouge the solid over the
/// straight move `m` that turns from pose `from` to pose `to`, past
/// `allow`? `Err` when the move cannot be judged.
///
/// The pose between the ends is the controller's: the LETTERS lerp
/// ([`midpose::pose`]), not the axis vector. Each interval takes the pose
/// at its middle, and its swing - the farthest any pose inside it stands
/// from that middle pose - is taken off the allowance at the far end of
/// the stack: each point of the cutter at a true pose stands within
/// `swing * reach` of its place at the middle pose, so a part point more
/// than `allow` deep in the true pose is more than `tight` deep in the
/// middle one, `tight = allow - swing * reach` (a true depth moves no more
/// than the points do), and the interval count keeps `tight` over half
/// the allowance. #8168: that depth is read on the core of the cutter at
/// `tight` ([`super::posed_erode::eroded`]) - a facet that enters the core
/// is a gouge. A radial reading of the allowance would weigh the swing by
/// the slope of a bull-nose corner and read a graze as a gouge. A stack
/// the core does not describe (or a bull whose flute ends inside its
/// corner) keeps the radial reading at `tight`, which never reads less
/// than the core would. At a sharp rim both undercount the rim's dip, so
/// the dip is read beside them (#8197, [`super::posed_dip::dips`]).
pub(super) fn leaning_hits(
    model: &mut SolidIndex,
    m: &Move,
    from: Pose,
    to: Pose,
    atoms: &[Atom],
    allow: f64,
) -> Result<bool, EnvelopeUnjudgedWhy> {
    let (Some(a0), Some(a1)) = (pose_of(from), pose_of(to)) else {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    };
    // The reach of the stack: the farthest point of any atom from the tip.
    let reach = atoms.iter().map(|a| a.z1.hypot(a.rho_max())).fold(0.0, f64::max);
    let travel = (m.to - m.from).dot(m.to - m.from).sqrt();
    let rate = midpose::letter_rate(a0, a1);
    if !(reach.is_finite() && travel.is_finite() && rate.is_finite() && allow.is_finite() && allow > 0.0) {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let (la, lb) = (axis_to_angles(a0), axis_to_angles(a1));
    let by_travel = (travel / STEP).ceil();
    // Half an interval's share of the letters' sweep is its swing.
    let by_turn = (reach * rate / allow).ceil();
    let n = by_travel.max(by_turn).max(1.0);
    if n > MAX_STEPS as f64 {
        return Err(EnvelopeUnjudgedWhy::Unjudgeable);
    }
    let n = n as usize;
    let at = |t: f64| {
        Point3::new(
            m.from.x + (m.to.x - m.from.x) * t,
            m.from.y + (m.to.y - m.from.y) * t,
            m.from.z + (m.to.z - m.from.z) * t,
        )
    };
    for i in 0..n {
        let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
        let mid = midpose::pose(la, lb, (t0 + t1) * 0.5);
        let (e0, e1) = (midpose::pose(la, lb, t0), midpose::pose(la, lb, t1));
        let swing = angle(mid, e0).max(angle(mid, e1)).max(0.5 * rate / n as f64);
        let tight = allow - swing * reach;
        if !(swing.is_finite() && tight > 0.0) {
            return Err(EnvelopeUnjudgedWhy::Unjudgeable);
        }
        let (p0, p1) = (at(t0), at(t1));
        let frame = Frame::new(p0, Some(mid));
        let hit = match posed_erode::eroded(atoms, tight) {
            Some(core) => model.hits(&frame, frame.local(p1), &core, 0.0, 0.0, &[], &[], false, &[]),
            None => model.hits(&frame, frame.local(p1), atoms, tight, 0.0, &[], &[], false, &[]),
        };
        // #8197: the converse depth, a point of the cutter in the part. Its
        // true pose too stands within `swing * reach` of the middle one.
        if hit || posed_dip::dips(model, &frame, frame.local(p1), atoms, tight) {
            return Ok(true);
        }
    }
    Ok(false)
}
