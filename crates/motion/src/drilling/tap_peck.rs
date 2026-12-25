//! The chain of a rigid tap that breaks the chip (#3482): the tap cuts one
//! peck, backs out of the thread to the R plane, and cuts on to the next
//! depth, until the bottom.
//!
//! Provenance: the motion is the peck rigid tapping cycle of the Fanuc
//! Series 0i-F / 30i-B operator's manuals (B-64604EN-2, rigid tapping:
//! `G84 X Y Z R P Q F K` after `M29 S`, with Q the depth of each cut). In
//! rigid mode the control holds the Z feed to the spindle turn in the two
//! directions, so the tap follows its own thread out and in again; that
//! is why the back-out does not damage the formed thread. The control
//! parameter 5200 bit 5 selects how far each back-out goes: a short
//! distance (parameter 5213) or the R plane. The chain takes the R plane.
//! It is the longer of the two, and the short back-out stays inside it,
//! so the verifier and the simulation read each point that the control
//! can reach. Read for behaviour only; no vendor code consulted.
//!
//! Each move of the chain is a `Feed` at pitch x rpm: a back-out inside
//! a formed thread is never a rapid.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;

/// The most pecks in one tapped hole, as the drill pecks have it.
const MAX_PECKS: f64 = 4096.0;

/// Push the chip-break tap chain of one hole, from the R plane `r_z` to
/// `bottom`, and give back the peck depth that the cycle record carries.
///
/// The peck depth is the user's number. A tap has no Auto rule for it:
/// the depth that breaks the chip depends on the material and the tap,
/// so a peck that is not stated (`<= 0`) is refused by name. `at` is the
/// hole's mouth, where a refusal points.
pub(super) fn chain(
    b: &mut PathBuilder,
    xy: Point2,
    r_z: f64,
    bottom: f64,
    peck: f64,
    tap_feed: f64,
    at: Point3,
) -> Result<f64, GenError> {
    if !(peck.is_finite() && peck > 0.0) {
        return Err(GenError::invalid_at(
            format!(
                "chip-break tap at ({}, {}): state the peck depth - a tap has no Auto peck, \
                 and without one the cycle would be a plain tap",
                xy.x, xy.y
            ),
            at,
        ));
    }
    let travel = r_z - bottom;
    if !travel.is_finite() || travel / peck > MAX_PECKS {
        return Err(GenError::invalid_at(
            format!(
                "chip-break tap at ({}, {}): a peck of {peck} needs more than {MAX_PECKS} pecks to tap {travel} deep",
                xy.x, xy.y
            ),
            at,
        ));
    }
    let to = |z: f64| Point3::new(xy.x, xy.y, z);
    // A counted plan: peck `i` of `n` ends `i` pecks below R, the last at
    // the bottom. The count is at most MAX_PECKS, so the loop ends.
    let n = (travel / peck).ceil().max(1.0) as usize;
    for i in 1..=n {
        let t = if i == n { bottom } else { (r_z - i as f64 * peck).max(bottom) };
        b.push(MoveKind::Feed, to(t), Some(tap_feed));
        // The back-out to R follows each peck, the last one too: the
        // last is the cycle's own feed out of the finished thread.
        b.push(MoveKind::Feed, to(r_z), Some(tap_feed));
    }
    Ok(peck)
}
