//! The pass's own slope at a lead's join (#7479 slice A), read through
//! three stations by chord length. Moved out of `rotary_lead_posed` by
//! the 400-line law; a pure move.
//!
//! Provenance: the three-point (quadratic) derivative by chord length of
//! general numerical analysis; our own composition.

use crate::geometry::Point3;

use super::{add, scale};

/// The pass's travel at its end station `a`, heading to the next station
/// `b` (and `c` after it, when the pass has one): the slope at `a` of the
/// quadratic through the three, by chord length. On a straight pass it
/// is the chord; on a ring it is the circle's tangent, so the lead does
/// not run back inside the ring along a secant. Two stations, or a
/// spacing that does not read, keep the chord.
pub(super) fn tangent(a: Point3, b: Point3, c: Option<Point3>) -> Point3 {
    let chord = b - a;
    let Some(c) = c else { return chord };
    let s1 = chord.dot(chord).sqrt();
    let s2 = s1 + (c - b).dot(c - b).sqrt();
    if !(s1 > 1e-9 && s2 - s1 > 1e-9 && s2.is_finite()) {
        return chord;
    }
    let d = add(
        add(scale(a, -(1.0 / s1 + 1.0 / s2)), scale(b, s2 / (s1 * (s2 - s1)))),
        scale(c, -s1 / (s2 * (s2 - s1))),
    );
    // A slope more than 45 degrees off the chord does not read as the
    // pass's own: keep the chord.
    let l = d.dot(d).sqrt();
    if l.is_finite() && l > 1e-12 && d.dot(chord) >= std::f64::consts::FRAC_1_SQRT_2 * l * s1 {
        d
    } else {
        chord
    }
}
