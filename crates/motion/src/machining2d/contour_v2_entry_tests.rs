//! #8183: the Helix and the Ramp entry and level transition of the V2 2D
//! Contour, each the kernel entry stage onto the start of the lead in,
//! proved in the material that the roughing cleared: no plunge into
//! material, no rapid below the retract plane, no entry move outside the
//! swept ring, and a helix that does not fit refused by name. Provenance:
//! our own design record `docs/decisions/8183-v2-contour-entry.md`; helical
//! and ramp entries as in public machining handbooks (Machinery's Handbook,
//! milling entry practice).

use super::tests::{R_TOOL, R_WALL, between_levels, inside, params, refusal, roughing, two_levels, walls};
use super::*;
use crate::links::Link;
use camcraft_pathkernel::entry::HELIX_NO_ROOM;

/// The outer edge of the tool-centre ring that the roughing swept (leave 0.2).
const SWEPT: f64 = R_WALL - R_TOOL - 0.2 + 0.005;

/// The moves that descend while they move across: the ramp or the helix.
fn descents(path: &Toolpath) -> Vec<Move> {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid && m.to.z < m.from.z && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-9).copied().collect()
}

/// Each law of a path that enters each level by a ramp or a helix: rapids at
/// or above the retract plane, no plunge below `deepest_plunge`, descents in
/// the swept ring that reach each of `levels`.
fn check(path: &Toolpath, cp: &ContourParams, deepest_plunge: f64, levels: &[f64]) {
    for m in &path.moves {
        match m.kind {
            MoveKind::Rapid => assert!(m.to.z >= cp.retract_z - 1e-9, "a rapid below the retract plane: {m:?}"),
            MoveKind::Plunge => assert!(m.to.z >= deepest_plunge - 1e-9, "a plunge into material: {m:?}"),
            _ => {}
        }
    }
    let down = descents(path);
    for m in &down {
        assert!(m.from.x.hypot(m.from.y) <= SWEPT && m.to.x.hypot(m.to.y) <= SWEPT, "an entry move outside the swept ring: {m:?}");
    }
    for z in levels {
        assert!(down.iter().any(|m| (m.to.z - z).abs() < 1e-9), "a descent reaches Z{z}");
    }
}

#[test]
fn a_helix_and_a_ramp_entry_plan_on_a_roughed_round_wall_in_cleared_material() {
    for entry in [Entry3D::Helix, Entry3D::Ramp] {
        let cp = ContourParams { entry, ..params() };
        let path = contour_v2(&cp, inside(&walls(), &[roughing(0.2, -5.0)])).unwrap_or_else(|e| panic!("{entry:?}: {e}"));
        check(&path, &cp, cp.top_z, &[-5.0]);
    }
}

#[test]
fn a_helix_wider_than_the_swept_room_is_refused_by_name() {
    // The Arc lead of R 3 starts at R 14; a helix of R 2.9 tangent to it
    // reaches R 17.2, past the swept ring (R 16.8). Never a smaller helix.
    let cp = ContourParams { entry: Entry3D::Helix, helix_radius: 2.9, ..params() };
    let text = refusal(&cp, &[roughing(0.2, -5.0)]);
    assert!(text.contains("the helix entry of contour lap 1") && text.contains(HELIX_NO_ROOM), "{text}");
}

#[test]
fn the_helix_and_the_ramp_level_transitions_plan_on_two_levels() {
    let rough = [roughing(0.2, -5.0)];
    for t in [Entry3D::Helix, Entry3D::Ramp] {
        for level in [Link::Retract, Link::KeepDown] {
            let mut cp = two_levels(level, 0.0);
            cp.links.transition = Some(t);
            cp.links.ramp_angle = 10.0;
            let path = contour_v2(&cp, inside(&walls(), &rough)).unwrap_or_else(|e| panic!("{t:?} {level:?}: {e}"));
            // The first level plunges to the top, the second level enters by its transition.
            check(&path, &cp, -2.5, &[-5.0]);
            if t == Entry3D::Ramp {
                // The ramp transition descends at no more than the ramp angle.
                let tan = 10.0_f64.to_radians().tan() + 1e-9;
                assert!(descents(&path).iter().all(|m| m.from.z - m.to.z <= (m.to.x - m.from.x).hypot(m.to.y - m.from.y) * tan), "steeper than the ramp angle");
            }
            if level == Link::KeepDown {
                let hop = between_levels(&path);
                assert!(hop.iter().all(|m| m.kind != MoveKind::Rapid && m.to.z <= m.from.z + 1e-9), "{t:?}: stays down and never rises: {hop:?}");
            }
        }
    }
}
