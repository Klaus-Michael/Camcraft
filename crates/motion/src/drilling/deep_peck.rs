//! The chain of one deep-hole pecked hole (#4095): the Deep cycle with the
//! optional group of a decrement per peck, a minimum peck, chip breaking,
//! an advance stop and a deepened start. Every post writes this chain as
//! plain moves, and verify, the gouge check and the simulation read the
//! same moves, so what is checked is what runs.
//!
//! Provenance: the behaviour of the deep-hole peck as the published
//! HEIDENHAIN iTNC 530 user manual 533 190-22 (cycle 205 UNIVERSAL
//! PECKING, pp. 346-348) and the TNC 640 cycles manual 1303406-22
//! (pp. 95-101) describe it, read for behaviour only. The numbers below
//! are our own names. No vendor text and no vendor code.
//!
//! The law, with peck P0, decrement D, minimum M, chip-break depth C and
//! retract H, advance stop A, deepened start S, R plane `r_z`:
//! 1. The tool is over the hole at R. With S above zero it feeds from R
//!    down to R - S at the pre-positioning feed (the control's set-up
//!    clearance above the deepened start is zero in this chain).
//! 2. The first plunging depth counts from that start: R - S - P0. The
//!    manuals say the deepened start "changes the starting point of the
//!    infeed"; counting from R would waste the first peck in air.
//! 3. Peck k is P0 for k = 1 and `max(P(k-1) - D, M)` after it; with D = 0
//!    every peck is P0 and M is not applied. The last depth is clipped to
//!    the bottom.
//! 4. Inside one plunging depth the tool feeds in steps of C, and after
//!    each step but the last it hops up by H and feeds on. The count
//!    restarts at each plunging depth. When C is not less than the depth
//!    of that peck there is no chip break in it (the hop would sit at the
//!    bottom, where the full retract follows).
//! 5. After each plunging depth but the last: rapid to R, rapid down to A
//!    above the depth already cut, feed on.
//!
//! The chain ends at the bottom; the caller lifts to the hop plane.

use crate::cl::{DeepPeck, MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::GenError;
use crate::units::{self, Unit};

/// More plunging depths than this is not a plan.
const MAX_DEPTHS: usize = 4096;
/// The most moves one hole's chain may make: the old Deep cycle refuses above
/// 4096 pecks of one plunge and one retract each. The chip breaks and the
/// pecks together are bounded here, not each alone.
pub const MAX_CHAIN_MOVES: usize = 8192;
/// The most moves the whole operation may hold while a chain is made.
pub const MAX_OPERATION_MOVES: usize = 100_000;
/// A depth within this of the bottom or of the cut face is on it (mm).
const EPS: f64 = 1e-9;

/// One hole's numbers.
pub(super) struct Hole1 {
    pub xy: Point2,
    pub r_z: f64,
    pub bottom: f64,
    /// 1-based, for the sentences.
    pub n: usize,
    /// The hole's mouth, where a refusal points.
    pub mouth: Point3,
}

/// Refuse by name, with the numbers, a chain or an operation that has grown
/// past its cap. Counted while the moves are pushed, so a tiny value never
/// builds the millions of moves first.
fn within_caps(b: &PathBuilder, first: usize, fail: &dyn Fn(String) -> GenError) -> Result<(), GenError> {
    let (chain, all) = (b.moves_len().saturating_sub(first), b.moves_len());
    if chain > MAX_CHAIN_MOVES {
        return Err(fail(format!(
            "peck plan unusable: the chain of this hole has more than {MAX_CHAIN_MOVES} moves (it has made {chain} so far) - use a larger peck or chip-break depth"
        )));
    }
    if all > MAX_OPERATION_MOVES {
        return Err(fail(format!(
            "peck plan unusable: the operation has more than {MAX_OPERATION_MOVES} moves ({all} so far) - use a larger peck or chip-break depth, or fewer holes in one operation"
        )));
    }
    Ok(())
}

/// Push the chain of `h` onto `b`, which stands over the hole at R. Returns
/// the first peck. Refuses by name what cannot be a chain.
pub(super) fn chain(
    b: &mut PathBuilder,
    h: &Hole1,
    entered_peck: f64,
    plunge_feed: f64,
    dp: &DeepPeck,
    unit: Unit,
) -> Result<f64, GenError> {
    // #740: the sentence speaks the document's unit; the location stays mm.
    let l = |v: f64| format!("{} {}", units::len(v, unit, 3), unit.suffix());
    let fail = |why: String| {
        GenError::invalid_at(format!("hole {} at ({}, {}): {why}", h.n, units::len(h.xy.x, unit, 3), units::len(h.xy.y, unit, 3)), h.mouth)
    };
    if let Some(why) = dp.refusal_in(entered_peck, unit) {
        return Err(GenError::invalid_at(why, h.mouth));
    }
    let p0 = entered_peck;
    let first = b.moves_len();
    let (x, y) = (h.xy.x, h.xy.y);
    let at = |z: f64| Point3::new(x, y, z);
    let z_start = h.r_z - dp.start_depth;
    if z_start - h.bottom <= EPS {
        return Err(fail(format!(
            "the deepened start {} is not above the hole bottom {} (R plane {})",
            l(dp.start_depth),
            l(h.bottom),
            l(h.r_z)
        )));
    }
    if dp.start_depth > 0.0 {
        b.push(MoveKind::Plunge, at(z_start), Some(dp.preposition_feed.unwrap_or(plunge_feed)));
    }
    let mut prev = z_start;
    let mut peck = p0;
    for k in 1..=MAX_DEPTHS {
        if k >= 2 && dp.decrement > 0.0 {
            peck = (peck - dp.decrement).max(dp.min_peck);
        }
        if !(peck.is_finite() && peck > 0.0) {
            return Err(fail("peck plan unusable: a peck is not above zero".into()));
        }
        let target = (prev - peck).max(h.bottom);
        if target >= prev - EPS {
            return Err(fail("peck plan unusable: a peck makes no progress".into()));
        }
        let (c, hop) = (dp.chip_break_depth, dp.chip_break_retract);
        if c > 0.0 && c < prev - target - EPS {
            if (prev - target) / c > MAX_DEPTHS as f64 {
                return Err(fail("peck plan unusable: too many chip breaks in one peck".into()));
            }
            let mut cut = prev;
            while cut - c > target + EPS {
                cut -= c;
                b.push(MoveKind::Plunge, at(cut), Some(plunge_feed));
                b.push(MoveKind::Rapid, at((cut + hop).min(h.r_z)), None);
                within_caps(b, first, &fail)?;
            }
        }
        b.push(MoveKind::Plunge, at(target), Some(plunge_feed));
        within_caps(b, first, &fail)?;
        if target <= h.bottom + EPS {
            return Ok(p0);
        }
        b.push(MoveKind::Rapid, at(h.r_z), None);
        b.push(MoveKind::Rapid, at(target + dp.advance_stop), None);
        within_caps(b, first, &fail)?;
        prev = target;
    }
    Err(fail("peck plan unusable: more than 4096 plunging depths".into()))
}
