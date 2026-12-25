//! Fine boring in the post engine (#1445, #1479): the gate that refuses
//! the cycle for a script that cannot write it, and the shift a script
//! reads, taken from the cycle's own chain. Also the chain properties of
//! every cycle (`ChainFeedRate`, `ChainBottomZ`, `HopZ`, #6547).
//!
//! Provenance: our own engine law. The cycle's shape is the published G76
//! fine boring canned cycle (Haas Mill Operator's Manual, G76, words I and
//! J): feed in, dwell, oriented spindle stop, shift, rapid out.

use super::cnc::{CycleRec, MoveRec, Record};
use crate::cl::MoveKind;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Two stream numbers are the same point (the stream carries micrometres).
const SAME: f64 = 1e-6;

/// The shift of a fine-bore cycle, read from its chain: the lateral rapid
/// at the bottom that follows the feed in, followed by the rapid out at the
/// shifted XY. `rest` is the stream after the cycle record. `None` when the
/// chain does not have that shape - the cycle must then be refused, because
/// a fine bore with no shift drags the tip up the finished wall.
pub(super) fn shift_of(c: &CycleRec, rest: &[Record]) -> Option<(f64, f64)> {
    let group: Vec<&MoveRec> = rest
        .iter()
        .take_while(|r| !matches!(r, Record::Cycle(_) | Record::Section { begin: false }))
        .filter_map(|r| match r {
            Record::Move(m) => Some(m),
            _ => None,
        })
        .collect();
    let [cut, shift, out, ..] = group.as_slice() else { return None };
    let on_axis = (cut.x - c.x).abs() < SAME && (cut.y - c.y).abs() < SAME;
    let at_bottom = |m: &MoveRec| (m.z - c.bottom_z).abs() < SAME;
    if cut.kind == MoveKind::Rapid || !on_axis || !at_bottom(cut) {
        return None;
    }
    if shift.kind != MoveKind::Rapid || !at_bottom(shift) || shift.center.is_some() {
        return None;
    }
    let (dx, dy) = (shift.x - c.x, shift.y - c.y);
    if !(dx.is_finite() && dy.is_finite()) || dx.hypot(dy) < SAME {
        return None;
    }
    // The rapid out runs at the shifted XY, up to the R plane.
    let lifted = out.kind == MoveKind::Rapid
        && (out.x - shift.x).abs() < SAME
        && (out.y - shift.y).abs() < SAME
        && (out.z - c.r_z).abs() < SAME;
    lifted.then_some((dx, dy))
}

/// Voice one fine-bore cycle record: refuse it by name for a script that
/// does not declare `fineBoring`, and give the script the shift as
/// `ShiftX` / `ShiftY` (null when the chain carries none, which is also a
/// refusal). Nothing is guessed: no default shift, no other cycle.
pub(super) fn voice(
    voiced: bool,
    c: &CycleRec,
    rest: &[Record],
    op: &str,
    props: &mut BTreeMap<String, Value>,
    warnings: &mut Vec<String>,
) {
    if !voiced {
        warnings.push(format!(
            "operation {op}: fine boring is not supported by this post (fineBoring is not declared) - \
             the cycle needs an oriented spindle stop and a shift off the wall, and this post has no \
             verified word for them; it is refused, not posted as another cycle"
        ));
    }
    let shift = shift_of(c, rest);
    if shift.is_none() {
        warnings.push(format!(
            "operation {op}: the fine bore at X{} Y{} has no shift move at the bottom of its chain - \
             refused: with no shift the stopped tip drags up the finished wall",
            c.x, c.y
        ));
    }
    props.insert("ShiftX".into(), json!(shift.map(|s| s.0)));
    props.insert("ShiftY".into(), json!(shift.map(|s| s.1)));
}

/// How close (mm) a move's XY must be to the hole to belong to its chain
/// (the same strict test as `sameHole` in the Klartext post).
const SAME_XY: f64 = 1e-6;

/// The Z of the first rapid above the cycle's R plane in the hole's own
/// column (the lift to the hop plane), or `None` when the chain makes no
/// such lift (#6547). The search stops, with `None`, at a record that is
/// not a move, an arc, a move outside the column, a move with a Z that is
/// not finite, and a cutting move above R: the lift must be the first thing
/// the chain does above R, as a rapid.
#[must_use]
pub fn hop_z(c: &CycleRec, after: &[Record]) -> Option<f64> {
    for rec in after {
        let Record::Move(m) = rec else { return None };
        if m.center.is_some() || !m.z.is_finite() || !((m.x - c.x).abs() < SAME_XY && (m.y - c.y).abs() < SAME_XY) {
            return None;
        }
        if m.z > c.r_z + SAME_XY {
            return (m.kind == MoveKind::Rapid).then_some(m.z);
        }
    }
    None
}

/// The chain properties of a cycle: the first cutting feed, the lowest cutting
/// Z, and (#6547) the Z where the tool leaves the hole (`HopZ`).
pub fn chain_props(c: &CycleRec, after: &[Record], props: &mut BTreeMap<String, Value>) {
    let chain: Vec<&MoveRec> = after
        .iter()
        .take_while(|r| !matches!(r, Record::Cycle(_) | Record::Section { begin: false }))
        .filter_map(|r| match r {
            Record::Move(m) if m.kind != MoveKind::Rapid => Some(m),
            _ => None,
        })
        .collect();
    props.insert("ChainFeedRate".into(), json!(chain.first().and_then(|m| m.feed)));
    props.insert("ChainBottomZ".into(), json!(chain.iter().map(|m| m.z).reduce(f64::min)));
    props.insert("HopZ".into(), json!(hop_z(c, after)));
}

#[cfg(test)]
mod hop_tests {
    use super::*;
    use crate::cl::ArcPlane;

    fn cycle() -> CycleRec {
        CycleRec { kind: crate::cl::CycleKind::Drill, x: 5.0, y: 5.0, r_z: 11.0, bottom_z: 0.0, entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(100.0) }
    }

    fn mv(kind: MoveKind, z: f64) -> Record {
        Record::Move(MoveRec { kind, x: 5.0, y: 5.0, z, feed: None, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
    }

    #[test]
    fn the_hop_is_the_first_rapid_above_r() {
        let after = [mv(MoveKind::Plunge, 0.0), mv(MoveKind::Rapid, 11.0), mv(MoveKind::Rapid, 12.0), mv(MoveKind::Rapid, 15.0)];
        assert_eq!(hop_z(&cycle(), &after), Some(12.0));
    }

    #[test]
    fn a_cutting_move_above_r_ends_the_search() {
        // The probe of the #6563 review: plunge, rapid to R, feed above R, rapid.
        let after = [mv(MoveKind::Plunge, 0.0), mv(MoveKind::Rapid, 11.0), mv(MoveKind::Feed, 11.5), mv(MoveKind::Rapid, 12.0)];
        assert_eq!(hop_z(&cycle(), &after), None);
    }

    #[test]
    fn a_z_that_is_not_finite_ends_the_search() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let after = [mv(MoveKind::Plunge, 0.0), mv(MoveKind::Rapid, bad), mv(MoveKind::Rapid, 12.0)];
            assert_eq!(hop_z(&cycle(), &after), None, "{bad}");
        }
    }

    #[test]
    fn a_move_in_another_column_or_a_note_ends_the_search() {
        let mut other = mv(MoveKind::Rapid, 12.0);
        if let Record::Move(m) = &mut other {
            m.x = 6.0;
        }
        assert_eq!(hop_z(&cycle(), &[mv(MoveKind::Rapid, 11.0), other]), None);
        assert_eq!(hop_z(&cycle(), &[mv(MoveKind::Rapid, 11.0), Record::warn("n"), mv(MoveKind::Rapid, 12.0)]), None);
    }
}
