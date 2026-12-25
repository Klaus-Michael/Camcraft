//! The tangential lead of the posed rotary twins (#7479 slice A) against
//! the "Do not touch" items (#7407): each lead, with the move that leads
//! into it (and, on a lead-out, the lift that leaves it), is read by the
//! same full-tool swept check the generation's own proof reads the whole
//! program with (`AvoidSpec::hits_named`, holder included, at the spec's
//! clearance, which already carries the stock to leave). A lead that comes
//! nearer is not written: its pass keeps its plunge or lift, with a note
//! naming the item. The whole program is still proven afterwards.
//!
//! Provenance: keep-out checks against protected faces ("avoid" or
//! "check" surfaces) of public CAM manuals; our own composition.

use camcraft_sim::verify::{AvoidSpec, Warning, AVOID_VERIFY_TOL};

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;

/// `Ok` when no item is set or the tool clears each one along the lead:
/// from the end of `before` (its own pose), through the lead's `tips`
/// (each under its pose), then on to the end of `lift` when it is given.
/// Else the reason, naming the first item met.
pub(super) fn clear(
    avoid: Option<&AvoidSpec>,
    before: &Move,
    tips: impl Iterator<Item = (Point3, [f64; 3])>,
    lift: Option<&Move>,
) -> Result<(), String> {
    let Some(spec) = avoid.filter(|a| !a.is_empty()) else { return Ok(()) };
    // A still move at the end of `before` carries its pose, so the turn
    // into the lead's held pose is swept as the posted program sweeps it.
    let mut moves = vec![Move { axis: before.axis, ..Move::new(before.kind, before.to, before.to, before.feed) }];
    for (k, (t, pose)) in tips.enumerate() {
        let kind = if k == 0 && lift.is_none() { MoveKind::Plunge } else { MoveKind::Feed };
        let from = moves.last().map_or(before.to, |m| m.to);
        moves.push(Move { axis: Some(pose), ..Move::new(kind, from, t, before.feed) });
    }
    if let Some(l) = lift {
        let from = moves.last().map_or(before.to, |m| m.to);
        moves.push(Move { from, ..*l });
    }
    let hits = spec
        .hits_named(&Toolpath { moves, ..Toolpath::default() }, AVOID_VERIFY_TOL)
        .map_err(|e| format!("it cannot be read against the 'Do not touch' items: {e}"))?;
    match hits.into_iter().next() {
        None => Ok(()),
        Some((Warning::AvoidHit { part, short_mm, .. }, label)) => {
            let part = format!("{part:?}").to_lowercase();
            Err(format!("its {part} comes {short_mm:.3} mm inside the {:.3} mm clearance of 'Do not touch' {label}", spec.clearance))
        }
        Some((_, label)) => Err(format!("it meets 'Do not touch' {label}")),
    }
}
