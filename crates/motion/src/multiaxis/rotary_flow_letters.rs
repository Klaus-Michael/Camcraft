//! The turns of a seated Rotary Flow program, cut where the controller's
//! letters would leave the great circle the seat proved (#7523, slice 2).
//!
//! The seat proves a turning move with the tip on its line and the pose
//! on the great circle between its ends ([`super::rotary_shaped_geom::slerp`]).
//! The verifier, and a controller fed these poses, walk the pose on the
//! LETTERS instead (`A = asin(-y)`, `B = atan2(x, z)`, each lerped): the
//! same circle while `B` holds, but a pose that passes the letters' pole
//! (the axis along +-Y, where `B` is free) flips `B` by 180 degrees, and
//! the lerp of that flip swings the axis off the circle - a tenth of a
//! millimetre of rim on a 3 mm cutter turning 7.5 degrees beside the pole.
//! A ball does not care (its swing turns a sphere); a flat tool does.
//!
//! So a turn whose arc passes the pole is cut there into three moves:
//! the arc up to a pose 1e-8 rad short of the pole on the first side,
//! a move that does not travel and turns by 2e-8 rad across it (its `B`
//! flips where `cos A` is 1e-8 and `A` reads the pole exactly, so the
//! letters turn nothing), and the arc on from the far side. The pieces
//! are the proved motion itself (tip on the same line, pose on the same
//! circle, to 1e-12 rad), so no proof is repeated. Why 1e-8 rad and not
//! less: `rotary_shaped_letters.rs` (#8171) has the reason, a bar tilted
//! about Y (#8554). A turn whose letters still leave its circle
//! (the `B` wrap at 180 degrees, met by a part turned about Y) is refused
//! by name.
//!
//! Provenance: the letter convention is this codebase's
//! ([`crate::cl::axis_to_angles`]); the pole split is our own. No vendor
//! material consulted.

use crate::cl::{angles_to_axis, axis_to_angles, Move};
use crate::geometry::Point3;
use crate::machining2d::GenError;

use super::rotary_shaped_geom::{lerp, p3, slerp};

/// Two poses this close (rad) are one pose: the verifier's own floor.
const SAME_POSE: f64 = 1e-9;
/// The letters' walk may stand off the great circle by this much, rad:
/// above the letters' own resolution beside the pole (`A` is the `asin`
/// of a unit component, good to about 1.5e-8 rad there), and on a
/// 100 mm stack 1e-5 mm, a tenth of the seat's graze.
const ON_CIRCLE: f64 = 1e-7;
/// A pole stands on the arc when the arc's angle through it is longer
/// than the arc by this much or less, rad.
const ON_POLE: f64 = 1e-9;
/// How far short of the pole the arc stops on each side, rad: far
/// enough that `atan2` reads the cut pose's `B` to float precision on a
/// bar tilted about Y (#8554), near enough that the letters there turn
/// nothing. The same value as in `rotary_shaped_letters.rs`.
const SHORT: f64 = 1e-8;
/// The points of a turn its letters are compared at.
const PROBES: usize = 16;

/// `moves` with each turn whose arc passes the letters' pole cut there;
/// `kind` names the operation in a refusal.
pub(super) fn walk_letters(kind: &str, mut moves: Vec<Move>) -> Result<Vec<Move>, GenError> {
    // A zero component is read as +0: `B = atan2(x, z)` reads -180 for a
    // -0 `x` under the bar and +180 for a +0 one, a wrap no turn makes.
    for m in &mut moves {
        if let Some(a) = m.axis.as_mut() {
            *a = a.map(|v| v + 0.0);
        }
    }
    let mut held: Option<[f64; 3]> = moves.first().and_then(|m| m.axis);
    let mut out = Vec::with_capacity(moves.len());
    for (i, m) in moves.into_iter().enumerate() {
        crate::cancel::check_every(i, 4095)?;
        let (from, to) = (held, m.axis.or(held));
        held = to;
        let (Some(a), Some(b)) = (from.map(p3), to.map(p3)) else {
            out.push(m);
            continue;
        };
        if m.arc.is_some() || angle(a, b) <= SAME_POSE || on_circle(a, b) {
            out.push(m);
            continue;
        }
        let Some(pieces) = through_pole(&m, a, b) else {
            return Err(GenError::Invalid(format!(
                "{kind}: move {i} turns the tool from {a:?} to {b:?} on a path the controller's letters do not follow \
                 (B wraps through 180 degrees) - turn the part about X, or use a ball-nose tool"
            )));
        };
        out.extend(pieces);
    }
    Ok(out)
}

/// The arc `a..b` of `m` cut at the pole into the three moves of the
/// module doc, or `None` when the arc does not pass a pole or a piece
/// still leaves its circle.
fn through_pole(m: &Move, a: Point3, b: Point3) -> Option<Vec<Move>> {
    let t = angle(a, b);
    for g in [Point3::new(0.0, 1.0, 0.0), Point3::new(0.0, -1.0, 0.0)] {
        let (ta, tb) = (angle(a, g), angle(g, b));
        if (ta + tb - t).abs() > ON_POLE {
            continue;
        }
        // A turn that starts (ends) on the pole flips its letters there,
        // before (after) any travel.
        let u = if ta <= SHORT { 0.0 } else if tb <= SHORT { 1.0 } else { ta / t };
        let (u0, u1) = ((u - SHORT / t).max(0.0), (u + SHORT / t).min(1.0));
        let (g1, g2) = (slerp(a, b, u0), slerp(a, b, u1));
        let tip = if u == 0.0 { m.from } else if u == 1.0 { m.to } else { lerp(m.from, m.to, u) };
        let piece = |from: Point3, to: Point3, pose: Point3| {
            let mut p = *m;
            (p.from, p.to, p.axis) = (from, to, Some([pose.x, pose.y, pose.z]));
            p
        };
        let mut moves = Vec::with_capacity(3);
        let mut turns = Vec::with_capacity(3);
        if u0 > 0.0 {
            moves.push(piece(m.from, tip, g1));
            turns.push((a, g1));
        }
        moves.push(piece(tip, tip, g2));
        turns.push((if u0 > 0.0 { g1 } else { a }, g2));
        if u1 < 1.0 {
            moves.push(piece(tip, m.to, b));
            turns.push((g2, b));
        }
        return turns.iter().all(|&(p, q)| on_circle(p, q)).then_some(moves);
    }
    None
}

/// Does the letters' walk from `a` to `b` stand on their great circle?
fn on_circle(a: Point3, b: Point3) -> bool {
    let (la, lb) = (axis_to_angles([a.x, a.y, a.z]), axis_to_angles([b.x, b.y, b.z]));
    (1..PROBES).all(|k| {
        let u = k as f64 / PROBES as f64;
        let l = [la[0] + (lb[0] - la[0]) * u, la[1] + (lb[1] - la[1]) * u, la[2] + (lb[2] - la[2]) * u];
        angles_to_axis(l).is_some_and(|w| angle(p3(w), slerp(a, b, u)) <= ON_CIRCLE)
    })
}

/// The angle between two axes, rad: by `atan2`, exact to the last bit
/// near zero, where `acos` loses half the digits.
fn angle(a: Point3, b: Point3) -> f64 {
    let c = a.cross(b);
    let t = c.dot(c).sqrt().atan2(a.dot(b));
    if t.is_finite() { t } else { std::f64::consts::PI }
}

#[cfg(test)]
#[path = "rotary_flow_letters_tests.rs"]
mod tests;
