//! The turns of a seated flat or bull-nose rotary program, cut at the
//! letters' pole so the controller walks the great circle the seat
//! proved (#8171; the law of #8119's Rotary Flow split).
//!
//! The seat proves a turning move with the tip on its line and the pose
//! on the great circle between its ends ([`super::rotary_shaped_geom::slerp`]).
//! The verifier walks the pose on the LETTERS instead (`A = asin(-y)`,
//! `B = atan2(x, z)`, each lerped): the same circle while `B` holds, but
//! a pose that passes the letters' pole (the axis along +-Y, where `B` is
//! free) flips `B` by 180 degrees, and the lerp of that flip swings the
//! axis off the circle. A ball does not care (its swing turns a sphere);
//! a flat tool does.
//!
//! So a turn whose arc passes the pole is cut there into up to three
//! moves: the arc up to a pose 1e-8 rad short of the pole on the first
//! side, a move that does not travel and turns by 2e-8 rad across it (its
//! `B` flips where `cos A` is 1e-8 and `A` reads the pole exactly, so the
//! letters turn nothing), and the arc on from the far side. The tip and the pose are
//! cut at the same share of the move, so the pieces are the proved
//! motion itself (tip on the same line, pose on the same circle, to
//! 1e-12 rad) and no proof is repeated.
//!
//! Why 1e-8 rad and not less: a cut pose much nearer the pole has `x`
//! and `z` near the float noise of the move's ends, so `atan2` reads its
//! `B` off by thousandths of a degree whenever the ends' `B` is not
//! exactly 0 or 180 (a bar tilted about Y), and the pieces' letters walk
//! off the circle by a few 1e-7 rad (at 1e-12 rad on most such turns; at
//! 1e-9 rad still on the longest, 160 degrees and more on a bar tilted
//! 20 degrees). At 1e-8 rad `A` still reads the pole exactly, so the
//! letters' own error beside it is at most 1e-8 rad.
//!
//! Every other move is left as it stands: a turn that does not pass the
//! pole, and a turn through the pole whose pieces would still leave the
//! circle (a `-0` pose component that reads `B = -180`). Neither is
//! refused: this law only takes a stray away, it never adds one.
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
/// enough that `atan2` reads the cut pose's `B` to float precision (see
/// the module doc), near enough that the letters there turn nothing.
const SHORT: f64 = 1e-8;
/// The points of a turn its letters are compared at.
const PROBES: usize = 16;
/// The poles of the letters: the axis along +Y and along -Y.
const POLES: [Point3; 2] = [Point3 { x: 0.0, y: 1.0, z: 0.0 }, Point3 { x: 0.0, y: -1.0, z: 0.0 }];

/// `moves` with each turn whose arc passes the letters' pole cut there.
pub(super) fn split_at_poles(moves: Vec<Move>) -> Result<Vec<Move>, GenError> {
    let mut held: Option<[f64; 3]> = moves.first().and_then(|m| m.axis);
    let mut out = Vec::with_capacity(moves.len());
    for (i, m) in moves.into_iter().enumerate() {
        crate::cancel::check_every(i, 4095)?;
        let (from, to) = (held, m.axis.or(held));
        held = to;
        let pieces = match (from.map(p3), to.map(p3)) {
            (Some(a), Some(b)) if m.arc.is_none() && angle(a, b) > SAME_POSE && !on_circle(a, b) => through_pole(&m, a, b),
            _ => None,
        };
        match pieces {
            Some(p) => out.extend(p),
            None => out.push(m),
        }
    }
    Ok(out)
}

/// The arc `a..b` of `m` cut at the pole into the moves of the module
/// doc, or `None` when the arc does not pass a pole or a piece still
/// leaves its circle.
fn through_pole(m: &Move, a: Point3, b: Point3) -> Option<Vec<Move>> {
    let t = angle(a, b);
    let g = POLES.into_iter().find(|&g| (angle(a, g) + angle(g, b) - t).abs() <= ON_POLE)?;
    let (ta, tb) = (angle(a, g), angle(g, b));
    // A turn that starts (ends) on the pole flips its letters there,
    // before (after) any travel.
    let u = if ta <= SHORT {
        0.0
    } else if tb <= SHORT {
        1.0
    } else {
        ta / t
    };
    let (u0, u1) = ((u - SHORT / t).max(0.0), (u + SHORT / t).min(1.0));
    let (g1, g2) = (slerp(a, b, u0), slerp(a, b, u1));
    let tip = if u == 0.0 {
        m.from
    } else if u == 1.0 {
        m.to
    } else {
        lerp(m.from, m.to, u)
    };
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
    turns.iter().all(|&(p, q)| on_circle(p, q)).then_some(moves)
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
    if t.is_finite() {
        t
    } else {
        std::f64::consts::PI
    }
}

#[cfg(test)]
#[path = "rotary_shaped_letters_tests.rs"]
mod tests;
