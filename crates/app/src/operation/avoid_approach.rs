//! #5747: the live post gate's seam to the opening-traverse law
//! (`verify::avoid_approach_low_posed`): the opening traverse from the
//! tool-change position (Z, then X/Y from an X/Y the control does not
//! know) against each 'Do not touch' item. The cached path starts over its
//! entry, so `avoid::clearance_problems` never sees that traverse.
//!
//! PR #5824 review: on a machine whose work-turning rotaries the post
//! turns only after that traverse (no `rotariesBeforeTraverse`), the work
//! can stand at any pose, so the items are read through every pose - the
//! pose set of the posed first-traverse law (`first_traverse_posed::
//! turn_of`, #3084, #3100), read the way generate reads it. A tilted or
//! posed read is not a Z height in the user's frame (a tilt origin off the
//! WCS shifts it), so its refusal names the shortfall alone (#2991).
//! An explicit post script is the order that runs, not the mounted post's
//! declaration (#760, #1174): [`skipped_by_mount`] names the operations
//! whose mounted post declares `rotariesBeforeTraverse` while the script
//! that posts does not, and the poster re-reads those through every pose.
//! Provenance: our own reading of the shop rule "never traverse through
//! what must not be touched"; no vendor material consulted.

use flecs_ecs::prelude::World;

use super::OpParams;
use crate::cl::Toolpath;
use crate::machine::{AxisLimits, Kind};
use crate::verify::{self, AVOID_VERIFY_TOL, AvoidSpec, PosedTurn};

/// The poses the work can stand in during the opening traverse of an
/// operation of `params` on `setup`'s machine: `Ok(None)` for its own pose
/// alone (no work-turning rotary that tilts, or a post that turns the
/// rotaries first). A rotary line that cannot be bounded is `Err`, as
/// generate refuses it. Each mill and mill-turn setup reads the mill
/// order, as `first_traverse_posed::newly_judged` does: stricter, never
/// looser. `script` is the text of the script that posts when it is not
/// the mounted post's (an explicit script): its declaration, not the
/// mount's, decides the order.
fn approach_turn(world: &World, setup: Option<&str>, params: &OpParams, script: Option<&str>) -> Result<Option<PosedTurn>, String> {
    let first = match script {
        Some(text) => super::first_traverse_posed::declares_first(text),
        None => super::first_traverse_posed::post_order(world, setup, params).first,
    };
    if first {
        return Ok(None);
    }
    let mill = matches!(crate::machine::kind_of_setup(world, setup), Kind::Mill | Kind::MillTurn);
    let rotaries: Vec<AxisLimits> = crate::machine::of_setup(world, setup).1.map(|m| m.axes).unwrap_or_default();
    let (_, wcs_origin) = crate::posting::wcs_context(world, setup);
    super::first_traverse_posed::turn_of_chain(world, setup, params, mill, Some(&rotaries), wcs_origin)
}

/// PR #5824 review: the mounted post of `setup` declares that it turns the
/// rotaries first, so the live read judged the operation at its own pose,
/// but `script`, which posts instead, does not declare it.
pub(super) fn skipped_by_mount(world: &World, setup: Option<&str>, params: &OpParams, script: &str) -> bool {
    super::first_traverse_posed::post_order(world, setup, params).first && !super::first_traverse_posed::declares_first(script)
}

/// The live problems of `path`'s opening traverse against `spec`, for an
/// operation of `params` on `setup`, posted through `script` when given
/// (else the mounted post).
pub(super) fn live_problems(
    world: &World,
    setup: Option<&str>,
    params: &OpParams,
    path: &Toolpath,
    spec: &AvoidSpec,
    script: Option<&str>,
) -> Vec<String> {
    match approach_turn(world, setup, params, script) {
        Ok(turn) => approach_problems(path, spec, turn.as_ref()),
        Err(e) => vec![format!("cannot judge the opening traverse against 'Do not touch' {}: {e}", spec.names_list())],
    }
}

/// `mm` rounded up to the printed micron: raising by the printed value clears.
fn up_to_micron(mm: f64) -> f64 {
    (mm * 1000.0).ceil() / 1000.0
}

fn approach_problems(path: &Toolpath, spec: &AvoidSpec, turn: Option<&PosedTurn>) -> Vec<String> {
    match verify::avoid_approach_low_posed(path, spec, AVOID_VERIFY_TOL, turn) {
        Ok(low) => low
            .into_iter()
            .map(|l| {
                if !l.tilted && !l.posed {
                    return format!(
                        "the opening traverse from the tool-change position runs at Z {:.3} over an unknown X/Y and can pass within {:.2} mm of 'Do not touch' {} (top Z {:.3}): raise the clearance height to at least Z {:.3}",
                        l.height_mm,
                        spec.clearance,
                        l.label,
                        l.top_mm,
                        up_to_micron(l.need_mm)
                    );
                }
                let read = if l.posed {
                    "read along the tool axis through every pose the work-turning rotaries can leave before the post turns them"
                } else {
                    "read along the tool axis"
                };
                let short = up_to_micron(l.need_mm - l.height_mm);
                format!(
                    "the opening traverse from the tool-change position runs {short:.3} mm under 'Do not touch' {} plus its {:.2} mm clearance ({read}) over an unknown X/Y: raise the clearance height by at least {short:.3} mm",
                    l.label, spec.clearance
                )
            })
            .collect(),
        Err(e) => vec![format!("cannot judge the opening traverse against 'Do not touch' {}: {e}", spec.names_list())],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::{Move, MoveKind};
    use crate::geometry::{Point3, Triangle};
    use crate::verify::{AvoidItem, Cutter};

    fn spec(y: f64, top: f64, clearance: f64) -> AvoidSpec {
        let t = Triangle::new(Point3::new(-6.0, y - 6.0, top), Point3::new(6.0, y - 6.0, top), Point3::new(6.0, y + 6.0, top));
        let cutter = Cutter {
            radius: 3.0, corner_r: 0.0, tip_angle: 0.0, flute_len: 15.0, shank_radius: 6.0, shank_len: 12.0,
            holder_radius: 14.0, holder_len: 20.0, body: None, neck: None, undercut: None, pilot: None, outline: None,
        };
        AvoidSpec { items: vec![AvoidItem { label: "tower face #1".into(), tris: vec![t], edges: vec![] }], cutter, clearance }
    }

    fn opening(from: Point3, axis: [f64; 3]) -> Toolpath {
        let mut m = Move::new(MoveKind::Rapid, from, Point3::new(from.x, from.y, 0.0), None);
        m.axis = Some(axis);
        Toolpath::new(vec![m])
    }

    #[test]
    fn a_tilted_refusal_names_the_shortfall_not_a_z_height() {
        // Axis +X (B 90), plane at X -40 along it, item top at X 6 + 5:
        // 51 short. No Z height is printed: along +X a Z means nothing.
        let p = approach_problems(&opening(Point3::new(-40.0, 0.0, 20.0), [1.0, 0.0, 0.0]), &spec(0.0, 24.0, 5.0), None);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("by at least 51.000 mm") && !p[0].contains(" Z ") && p[0].contains("tower face #1"), "{p:?}");
    }

    #[test]
    fn a_posed_refusal_reads_the_item_through_every_pose() {
        // Line X through the origin: the item at Y 50..56, Z 24 reaches
        // sqrt(56^2 + 24^2) = 60.926; + 5 = 65.926 over the 65 plane.
        let path = opening(Point3::new(40.0, 40.0, 65.0), [0.0, 0.0, 1.0]);
        let s = spec(50.0, 24.0, 5.0);
        assert!(approach_problems(&path, &s, None).is_empty(), "its own pose alone stands far under the plane");
        let turn = PosedTurn::Line { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
        let p = approach_problems(&path, &s, Some(&turn));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("every pose") && p[0].contains("by at least 0.927 mm"), "{p:?}");
    }

    #[test]
    fn an_upright_refusal_rounds_the_needed_z_up_to_the_micron() {
        // Top 24.0004 + 5 = 29.0004: `{:.3}` alone prints 29.000, which
        // stays 0.4 um under the need (over the 0.1 um tolerance) and
        // still refuses. Rounded up, the printed Z clears.
        let s = spec(0.0, 24.0004, 5.0);
        let at = |z: f64| approach_problems(&opening(Point3::new(40.0, 40.0, z), [0.0, 0.0, 1.0]), &s, None);
        let p = at(26.0);
        assert!(p.len() == 1 && p[0].contains("at least Z 29.001"), "{p:?}");
        assert!(at(29.001).is_empty(), "the printed Z clears");
        assert!(!at(29.0).is_empty(), "the Z {{:.3}} alone would print still refuses");
    }

    #[test]
    fn an_upright_refusal_keeps_its_z_heights() {
        let p = approach_problems(&opening(Point3::new(40.0, 40.0, 26.0), [0.0, 0.0, 1.0]), &spec(0.0, 24.0, 5.0), None);
        assert!(p.len() == 1 && p[0].contains("at least Z 29.000"), "{p:?}");
    }
}
