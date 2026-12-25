//! #5747: the opening traverse from the tool-change position against each
//! "Do not touch" item - the #2901 premise (the control does not know its
//! X/Y after a tool change, so the post sends Z and then X/Y on one plane
//! that can cross any point of the setup) applied to the protected items.
//! Provenance: our own reading of the shop rule "never traverse through
//! what must not be touched"; no vendor material consulted.
//!
//! The opening rapid of a cached path starts over its own entry
//! (`Toolpath::seat_approach`), so no move of the path holds the traverse
//! and the move-by-move check (`AvoidSpec::hits_named`) cannot see it. No
//! line of that traverse is known, so this law judges the plane: the
//! path's start height, read along the first move's tool axis, must stand
//! at or over each item's top plus the required standoff. The tool tip is
//! the lowest point of a milling tool along its axis, so the shank and the
//! holder stand higher still and add nothing to the verdict.

use super::avoid::AvoidSpec;
use super::first_traverse_posed::{PosedTurn, posed_top};
use crate::cl::{Toolpath, normalize_axis};
use crate::geometry::Point3;

/// One protected item that stands above the opening traverse plane.
#[derive(Clone, Debug, PartialEq)]
pub struct ApproachLow {
    /// The item's label (`AvoidItem::label`).
    pub label: String,
    /// The plane the opening traverse runs on, mm along the tool axis.
    pub height_mm: f64,
    /// The item's highest point, mm along the same axis.
    pub top_mm: f64,
    /// The height the plane must reach: `top_mm` plus the spec's standoff.
    pub need_mm: f64,
    /// Whether the first move's tool axis is not upright: then the
    /// heights are measured along that axis, not along Z.
    pub tilted: bool,
    /// Whether the item was read through every pose of the work-turning
    /// rotaries ([`avoid_approach_low_posed`]), not at the path's own pose.
    pub posed: bool,
}

/// Every item of `spec` whose top plus `spec.clearance` stands more than
/// `tol` over the plane of `path`'s opening traverse, in item order.
/// Empty for an empty path or spec. `Err` names a non-finite start, axis,
/// standoff, tolerance or item point, or an item with no geometry: the
/// law cannot judge it, so the caller refuses.
pub fn avoid_approach_low(path: &Toolpath, spec: &AvoidSpec, tol: f64) -> Result<Vec<ApproachLow>, String> {
    avoid_approach_low_posed(path, spec, tol, None)
}

/// [`avoid_approach_low`], with each item read through every pose of
/// `turn` (PR #5824 review): before the post turns the work-turning
/// rotaries, the work stands wherever the previous program left it, so
/// an item's top is its [`posed_top`] along the path's axis, not its
/// height at the path's own pose. `None` reads the path's own pose.
pub fn avoid_approach_low_posed(path: &Toolpath, spec: &AvoidSpec, tol: f64, turn: Option<&PosedTurn>) -> Result<Vec<ApproachLow>, String> {
    if !tol.is_finite() || tol < 0.0 {
        return Err("the opening traverse tolerance is not a finite, non-negative length".to_owned());
    }
    let Some(first) = path.moves.first() else {
        return Ok(Vec::new());
    };
    if spec.items.is_empty() {
        return Ok(Vec::new());
    }
    let axis = match first.axis {
        Some(a) => normalize_axis(a).ok_or_else(|| "the first move's tool axis is not a finite direction".to_owned())?,
        None => [0.0, 0.0, 1.0],
    };
    let along = |p: [f64; 3]| p[0] * axis[0] + p[1] * axis[1] + p[2] * axis[2];
    let top_of = |p: [f64; 3]| match turn {
        Some(t) => posed_top(Point3::new(p[0], p[1], p[2]), t, axis, Point3::new(0.0, 0.0, 0.0)),
        None => along(p),
    };
    let height = along([first.from.x, first.from.y, first.from.z]);
    if !height.is_finite() || !spec.clearance.is_finite() || spec.clearance < 0.0 {
        return Err("the opening traverse height or the 'Do not touch' clearance is not finite".to_owned());
    }
    let tilted = (axis[2] - 1.0).abs() > 1e-9;
    let mut out = Vec::new();
    for item in &spec.items {
        let pts = item.tris.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| [p.x, p.y, p.z]).chain(item.edges.iter().flat_map(|(a, b)| [*a, *b]));
        let mut top = f64::NEG_INFINITY;
        for p in pts {
            let h = top_of(p);
            if !h.is_finite() {
                return Err(format!("protected item '{}' has non-finite geometry", item.label));
            }
            top = top.max(h);
        }
        if !top.is_finite() {
            return Err(format!("protected item '{}' has no geometry", item.label));
        }
        let need = top + spec.clearance;
        if need > height + tol {
            out.push(ApproachLow { label: item.label.clone(), height_mm: height, top_mm: top, need_mm: need, tilted, posed: turn.is_some() });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::Triangle;
    use crate::verify::{AvoidItem, Cutter};

    fn spec(top: f64, clearance: f64) -> AvoidSpec {
        let t = Triangle::new(Point3::new(-6.0, -6.0, top), Point3::new(6.0, -6.0, top), Point3::new(6.0, 6.0, top));
        let cutter = Cutter {
            radius: 3.0,
            corner_r: 0.0,
            tip_angle: 0.0,
            flute_len: 15.0,
            shank_radius: 6.0,
            shank_len: 12.0,
            holder_radius: 14.0,
            holder_len: 20.0,
            body: None,
            neck: None,
            undercut: None,
            pilot: None, outline: None,
        };
        AvoidSpec { items: vec![AvoidItem { label: "tower face #1".into(), tris: vec![t], edges: vec![] }], cutter, clearance }
    }

    fn opening(z: f64, axis: Option<[f64; 3]>) -> Toolpath {
        let mut m = Move::new(MoveKind::Rapid, Point3::new(40.0, 40.0, z), Point3::new(40.0, 40.0, 20.0), None);
        m.axis = axis;
        Toolpath::new(vec![m])
    }

    #[test]
    fn an_item_over_the_traverse_plane_is_named() {
        let low = avoid_approach_low(&opening(26.0, None), &spec(24.0, 5.0), 1e-4).expect("judged");
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].label, "tower face #1");
        assert!((low[0].need_mm - 29.0).abs() < 1e-9 && (low[0].height_mm - 26.0).abs() < 1e-9 && !low[0].tilted);
    }

    #[test]
    fn a_plane_over_the_item_and_its_standoff_is_clear() {
        assert!(avoid_approach_low(&opening(29.0, None), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
        assert!(avoid_approach_low(&opening(35.0, Some([0.0, 0.0, 1.0])), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
        assert!(avoid_approach_low(&Toolpath::new(vec![]), &spec(24.0, 5.0), 1e-4).expect("judged").is_empty());
    }

    #[test]
    fn a_tilted_axis_reads_heights_along_the_axis() {
        // Axis +X: the start at X 40 stands 40 along it; the item reaches X 6 (+5 = 11).
        let low = avoid_approach_low(&opening(26.0, Some([1.0, 0.0, 0.0])), &spec(24.0, 5.0), 1e-4).expect("judged");
        assert!(low.is_empty());
        let low = avoid_approach_low(&opening(26.0, Some([0.0, 1.0, 1.0])), &spec(80.0, 5.0), 1e-4).expect("judged");
        assert_eq!(low.len(), 1);
        assert!(low[0].tilted);
    }

    #[test]
    fn a_non_finite_start_is_refused_not_passed() {
        assert!(avoid_approach_low(&opening(f64::NAN, None), &spec(24.0, 5.0), 1e-4).is_err());
    }

    #[test]
    fn a_non_finite_or_negative_tolerance_is_refused_not_passed() {
        // NaN or +inf makes `need > height + tol` false: a silent pass.
        for tol in [f64::NAN, f64::INFINITY, -1.0] {
            assert!(avoid_approach_low(&opening(26.0, None), &spec(24.0, 5.0), tol).is_err(), "tol {tol}");
        }
    }

    #[test]
    fn an_item_with_no_geometry_is_refused_not_skipped() {
        let mut s = spec(24.0, 5.0);
        s.items[0].tris.clear();
        let why = avoid_approach_low(&opening(26.0, None), &s, 1e-4).expect_err("an empty item cannot be judged");
        assert!(why.contains("tower face #1"), "{why}");
    }

    #[test]
    fn a_work_turning_rotary_reads_the_item_through_every_pose() {
        // Item at Y 50..56 (moved off the origin), Z 24; line X through
        // the origin: it reaches sqrt(56^2 + 24^2) = 60.926, + 5 > 65.
        let mut s = spec(24.0, 5.0);
        let t = &mut s.items[0].tris[0];
        for p in [&mut t.a, &mut t.b, &mut t.c] {
            p.y += 50.0;
        }
        let path = opening(65.0, None);
        assert!(avoid_approach_low(&path, &s, 1e-4).expect("judged").is_empty(), "its own pose stands far under the plane");
        let turn = PosedTurn::Line { origin: Point3::new(0.0, 0.0, 0.0), dir: [1.0, 0.0, 0.0] };
        let low = avoid_approach_low_posed(&path, &s, 1e-4, Some(&turn)).expect("judged");
        assert_eq!(low.len(), 1);
        assert!(low[0].posed && (low[0].top_mm - 3712f64.sqrt()).abs() < 1e-9, "{low:?}");
        assert!(avoid_approach_low_posed(&opening(66.0, None), &s, 1e-4, Some(&turn)).expect("judged").is_empty());
    }
}
