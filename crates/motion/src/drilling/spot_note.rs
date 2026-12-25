//! #7189: the note that a spot cycle stopped above the hole's floor - the
//! spot law (`SPOT_DEPTH` below the mouth, or the floor if it is
//! shallower) replaced the hole's depth, so the operation says which
//! depth it used and how to state one.
//!
//! Provenance: general spot-drilling shop practice (a shallow dimple to
//! start the drill, not a full-depth hole) and RS-274 / ISO 6983 canned
//! cycle semantics; clean-room implementation, no vendor material.

use super::hole::{Hole, SPOT_DEPTH};
use crate::cl::{Cycle, CycleKind};
use crate::units::{self, Unit};

/// Prefix of the path note that a spot cycle stopped above a hole floor.
pub const SPOT_DEPTH_NOTE: &str = "Spot depth:";

/// How far (mm) above a hole's floor a spot bottom must stop before the
/// note counts it: one micron, the posted resolution.
const SPOT_NOTE_TOL: f64 = 1e-3;

/// Returns the note when a spot cycle bottoms above its hole's floor -
/// that is, when the spot law shortened the hole. `holes` is aligned with
/// `cycles` (the order [`super::drill`] takes them in); a cycle with no
/// hole at its index, or one of a different kind, is skipped. `None` when
/// each spot reached its floor: the stated depth was cut.
#[must_use]
pub fn spot_depth_note(cycles: &[Cycle], holes: &[Hole], unit: Unit) -> Option<String> {
    let mut hits: usize = 0;
    let mut first: Option<(&Cycle, f64)> = None;
    for (c, h) in cycles.iter().zip(holes) {
        if c.kind != CycleKind::Spot || !(c.bottom_z.is_finite() && h.floor_z.is_finite()) {
            continue;
        }
        if c.bottom_z > h.floor_z + SPOT_NOTE_TOL {
            hits += 1;
            first.get_or_insert((c, h.floor_z));
        }
    }
    let (c, floor) = first?;
    let u = unit.suffix();
    let l = |v: f64| units::len(v, unit, 3);
    let which = if hits == 1 { "the hole".to_string() } else { format!("{hits} holes, the first") };
    Some(format!(
        "{SPOT_DEPTH_NOTE} the spot cycle cuts {} {u} below each hole mouth (or to a shallower floor), not to the hole \
         floor - {which} at ({}, {}) spots to Z {} {u}, its floor is Z {} {u}; set bottom_z to state the spot depth",
        l(SPOT_DEPTH),
        l(c.xy.x),
        l(c.xy.y),
        l(c.bottom_z),
        l(floor)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn hole(floor_z: f64) -> Hole {
        Hole { xy: Point2::new(1.0, 2.0), radius: 3.0, entry_z: 10.0, floor_z, through: false, stepped: false }
    }

    fn cycle(kind: CycleKind, bottom_z: f64) -> Cycle {
        Cycle { kind, xy: Point2::new(1.0, 2.0), r_z: 12.0, bottom_z, entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, deep: None }
    }

    #[test]
    fn a_spot_above_its_floor_names_the_depth_used_and_the_floor() {
        let n = spot_depth_note(&[cycle(CycleKind::Spot, 8.0)], &[hole(7.25)], Unit::Millimeters);
        let n = n.unwrap_or_default();
        assert!(n.starts_with(SPOT_DEPTH_NOTE), "{n}");
        for w in ["2.000 mm below each hole mouth", "(1.000, 2.000)", "Z 8.000 mm", "floor is Z 7.250 mm", "bottom_z"] {
            assert!(n.contains(w), "'{w}' in: {n}");
        }
        let two = spot_depth_note(&[cycle(CycleKind::Spot, 8.0); 2], &[hole(7.25); 2], Unit::Millimeters).unwrap_or_default();
        assert!(two.contains("2 holes, the first"), "{two}");
    }

    #[test]
    fn a_spot_at_its_floor_or_another_cycle_says_nothing() {
        assert_eq!(spot_depth_note(&[cycle(CycleKind::Spot, 9.0)], &[hole(9.0)], Unit::Millimeters), None);
        assert_eq!(spot_depth_note(&[cycle(CycleKind::Drill, 8.0)], &[hole(7.25)], Unit::Millimeters), None);
        assert_eq!(spot_depth_note(&[], &[], Unit::Millimeters), None);
    }
}
