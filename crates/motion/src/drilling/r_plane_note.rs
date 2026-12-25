//! #5613: advisory note when a drilling cycle's R plane sits on the top of a
//! hole with no approach gap (or no run-in for tapping).
//!
//! Provenance: RS-274 / ISO 6983 canned-cycle semantics (`R` is the rapid
//! plane where feed starts) and standard CNC drilling and rigid-tapping shop
//! practice; clean-room implementation, no vendor material consulted.

use crate::cl::{Cycle, CycleKind};
use crate::units::{self, Unit};

/// Prefix of the path note emitted when a drilling cycle's R plane sits on
/// the top of at least one hole.
pub const R_PLANE_ON_HOLE_TOP_NOTE: &str = "R plane on hole top:";

/// Distance (mm) within which an R plane counts as sitting on the hole's top:
/// one micron, matching posted G-code resolution without tripping on float
/// roundoff.
pub const R_PLANE_ON_TOP_TOL: f64 = 1e-3;

/// Returns an advisory note when any cycle's R plane sits on the material top
/// over its hole (`|r_z - top| <= R_PLANE_ON_TOP_TOL`). `tops` is aligned with
/// `cycles` (falling back to each cycle's `entry_z` when absent or non-finite).
/// The operation still generates and posts; the note warns that the rapid
/// stops on the surface with no approach gap (and no tap run-in for taps).
#[must_use]
pub fn r_plane_on_top_note(cycles: &[Cycle], tops: &[f64], unit: Unit) -> Option<String> {
    let mut hits: usize = 0;
    let mut first: Option<(&Cycle, f64)> = None;
    let mut has_tap = false;
    for (i, c) in cycles.iter().enumerate() {
        let top = tops.get(i).copied().filter(|z| z.is_finite()).unwrap_or(c.entry_z);
        if !(c.r_z.is_finite() && top.is_finite()) {
            continue;
        }
        if (c.r_z - top).abs() <= R_PLANE_ON_TOP_TOL {
            hits += 1;
            if first.is_none() {
                first = Some((c, top));
            }
            if matches!(c.kind, CycleKind::Tap | CycleKind::FloatingTap) {
                has_tap = true;
            }
        }
    }
    let (c, top) = first?;
    let u = unit.suffix();
    let count = if hits == 1 {
        format!(
            "hole at ({}, {}) (top Z {} {u})",
            units::len(c.xy.x, unit, 3),
            units::len(c.xy.y, unit, 3),
            units::len(top, unit, 3)
        )
    } else {
        format!(
            "{hits} holes (first at ({}, {}), top Z {} {u})",
            units::len(c.xy.x, unit, 3),
            units::len(c.xy.y, unit, 3),
            units::len(top, unit, 3)
        )
    };
    let gap = if has_tap { "no approach gap or tap run-in" } else { "no approach gap" };
    Some(format!(
        "{R_PLANE_ON_HOLE_TOP_NOTE} R plane Z {} {u} sits on {count} with {gap} - raise top_z (R plane) above the hole top",
        units::len(c.r_z, unit, 3)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo2d::Point2;

    fn cycle(kind: CycleKind, x: f64, y: f64, r_z: f64, entry_z: f64) -> Cycle {
        Cycle {
            kind,
            xy: Point2::new(x, y),
            r_z,
            bottom_z: entry_z - 10.0,
            entry_z,
            peck: 0.0,
            dwell: 0.0,
            first_move: 0, deep: None,
        }
    }

    #[test]
    fn clear_r_plane_emits_no_note() {
        let cycles = [cycle(CycleKind::Drill, 10.0, 20.0, 22.0, 20.0)];
        assert_eq!(r_plane_on_top_note(&cycles, &[20.0], Unit::Millimeters), None);
    }

    #[test]
    fn single_drill_on_hole_top_emits_note_without_tap_wording() {
        let cycles = [cycle(CycleKind::Drill, 10.0, 20.0, 20.0, 20.0)];
        let note = r_plane_on_top_note(&cycles, &[20.0], Unit::Millimeters).expect("note");
        assert!(note.starts_with(R_PLANE_ON_HOLE_TOP_NOTE), "{note}");
        assert!(note.contains("hole at (10.000, 20.000)"), "{note}");
        assert!(note.contains("no approach gap"), "{note}");
        assert!(!note.contains("tap run-in"), "{note}");
    }

    #[test]
    fn tap_and_floating_tap_on_hole_top_mention_run_in() {
        for kind in [CycleKind::Tap, CycleKind::FloatingTap] {
            let cycles = [
                cycle(kind, 10.0, 10.0, 20.0, 20.0),
                cycle(kind, 30.0, 10.0, 20.0, 20.0),
            ];
            let note = r_plane_on_top_note(&cycles, &[20.0, 20.0], Unit::Millimeters).expect("note");
            assert!(note.contains("2 holes"), "{kind:?}: {note}");
            assert!(note.contains("tap run-in"), "{kind:?}: {note}");
        }
    }

    #[test]
    fn mixed_hole_heights_counts_only_holes_at_the_r_plane() {
        let cycles = [
            cycle(CycleKind::Drill, 10.0, 0.0, 20.0, 10.0),
            cycle(CycleKind::Drill, 20.0, 0.0, 20.0, 20.0),
        ];
        let note = r_plane_on_top_note(&cycles, &[10.0, 20.0], Unit::Millimeters).expect("note");
        assert!(note.contains("hole at (20.000, 0.000)"), "{note}");
        assert!(!note.contains("2 holes"), "{note}");
    }

    #[test]
    fn material_top_above_entry_z_triggers_note_and_formats_inches() {
        let cycles = [cycle(CycleKind::Drill, 25.4, 0.0, 25.4, 20.0)];
        let note = r_plane_on_top_note(&cycles, &[25.4], Unit::Inches).expect("note");
        assert!(note.contains("R plane Z 1.00000 in"), "{note}");
        assert!(note.contains("hole at (1.00000, 0.00000) (top Z 1.00000 in)"), "{note}");
    }

    #[test]
    fn non_finite_heights_are_skipped_without_panicking() {
        let cycles = [cycle(CycleKind::Drill, 0.0, 0.0, f64::NAN, 20.0)];
        assert_eq!(r_plane_on_top_note(&cycles, &[20.0], Unit::Millimeters), None);
    }
}
