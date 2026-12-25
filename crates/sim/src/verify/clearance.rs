//! Per-fixture signed clearance report (#7223): minimum signed distance
//! (positive = clearance, negative = penetration) from cutter, shank,
//! holder, and spindle housing to one fixture's exact collision geometry
//! (closed triangle mesh when available, else its collision box), along
//! with the move and drill hole where the closest approach occurs.
//!
//! Uses the same [`SteelBand`] assembly stack, arc chord flattening, and
//! [`FixtureMesh`] / [`FixtureBox`] geometry as [`super::mesh_steel`].
//!
//! Provenance: our own composition over [`crate::fixture_mesh`] GJK/BVH
//! signed distance and [`super::mesh_steel`]; no vendor material.

use crate::cl::{MoveKind, Toolpath};
use crate::fixture::FixtureBox;
use crate::fixture_mesh::{band_signed_distance_box, FixtureMesh};

use super::mesh_steel::{chords, SteelBand};
use super::posed_steel::{turn_about, upright_turn};
use super::rotary::RotaryAxis;
use super::types::FixturePart;
use super::upright::is_upright;

/// 1-based hole number for move `at` in `path.cycles`, if any.
///
/// Cycle groups are contiguous in hole order (`first_move..next.first_move`),
/// matching [`crate::cl::Cycle::first_move`].
#[must_use]
pub fn hole_for_move(path: &Toolpath, at: usize) -> Option<usize> {
    if path.cycles.is_empty() {
        return None;
    }
    let idx = path.cycles.partition_point(|c| c.first_move <= at);
    if idx == 0 { None } else { Some(idx) }
}

/// Closest approach of one assembly component (cutter, shank, holder, or
/// spindle) to a fixture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartClearance {
    pub distance_mm: f64,
    pub move_index: usize,
    pub hole: Option<usize>,
    pub position: [f64; 3],
}

/// Closest approach to a fixture during one drilled hole's cycle moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleClearance {
    /// 1-based hole number in the operation's cycle list.
    pub hole: usize,
    /// Hole center XY (world mm).
    pub xy: [f64; 2],
    pub distance_mm: f64,
    pub move_index: usize,
    pub part: FixturePart,
    pub cutter_mm: Option<f64>,
    pub shank_mm: Option<f64>,
    pub holder_mm: Option<f64>,
    pub spindle_mm: Option<f64>,
}

/// Minimum signed clearance from an operation's toolpath to one fixture.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureClearance {
    pub min_distance_mm: f64,
    pub min_part: FixturePart,
    pub move_index: usize,
    pub hole: Option<usize>,
    pub position: [f64; 3],
    pub cutter: Option<PartClearance>,
    pub shank: Option<PartClearance>,
    pub holder: Option<PartClearance>,
    pub spindle: Option<PartClearance>,
    /// Per-hole minimum clearances when the operation has drill cycles.
    pub holes: Vec<HoleClearance>,
    /// True when judged against the fixture's closed triangle mesh;
    /// false when judged against its collision bounding box (e.g., table).
    pub used_mesh: bool,
    /// Number of moves that could not be judged (non-finite, unplaceable
    /// rotary/C-axis frame). Non-zero means the reading is incomplete.
    pub unjudged_moves: usize,
}

fn update_part(slot: &mut Option<PartClearance>, cand: PartClearance) {
    if slot.is_none_or(|cur| cand.distance_mm < cur.distance_mm - 1e-9) {
        *slot = Some(cand);
    }
}

fn update_opt_min(slot: &mut Option<f64>, d: f64) {
    if slot.is_none_or(|cur| d < cur - 1e-9) {
        *slot = Some(d);
    }
}

fn unit_axis(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l.is_finite() && l > 1e-12 {
        Some([a[0] / l, a[1] / l, a[2] / l])
    } else {
        None
    }
}

/// Compute the minimum signed distance from `path` (carrying `stack`) to
/// one fixture (`fixture_mesh` when closed and available, else `fixture_box`).
///
/// Returns `None` if the path has no moves, the stack has no active bands,
/// or no move could be judged at all.
#[must_use]
pub fn path_clearance_to_fixture(
    path: &Toolpath,
    stack: &[SteelBand],
    fixture_box: &FixtureBox,
    fixture_mesh: Option<&FixtureMesh>,
    fixed: bool,
    axis: Option<&RotaryAxis>,
    chord_tol: f64,
) -> Option<FixtureClearance> {
    if path.moves.is_empty() || stack.is_empty() {
        return None;
    }
    let tol = if chord_tol.is_finite() && chord_tol > 0.0 { chord_tol } else { 0.01 };
    let used_mesh = fixture_mesh.is_some();

    let mut cutter: Option<PartClearance> = None;
    let mut shank: Option<PartClearance> = None;
    let mut holder: Option<PartClearance> = None;
    let mut spindle: Option<PartClearance> = None;
    let mut overall: Option<(FixturePart, PartClearance)> = None;
    let mut unjudged_moves = 0usize;

    let mut hole_acc: Vec<Option<HoleClearance>> = vec![None; path.cycles.len()];

    let mut held_axis: Option<[f64; 3]> = path.moves.first().and_then(|m| m.axis);
    let mut held_c: Option<f64> = path.moves.first().and_then(|m| m.rotary);

    for (i, m) in path.moves.iter().enumerate() {
        let from_axis = held_axis;
        let from_c = held_c;
        held_axis = m.axis.or(held_axis);
        held_c = m.rotary.or(held_c);

        if !(m.from.is_finite() && m.to.is_finite()) {
            unjudged_moves += 1;
            continue;
        }
        let flat_c = |c: Option<f64>| c.is_none_or(|v| v == 0.0);
        // Fail closed on spindle C-axis moves (Prime Directive: never report a false pass).
        if !(flat_c(from_c) && flat_c(held_c)) {
            unjudged_moves += 1;
            continue;
        }
        let Some(segs) = chords(m, tol) else {
            unjudged_moves += 1;
            continue;
        };

        let up = |a: Option<[f64; 3]>| a.is_none_or(|v| is_upright(&v));
        let (ax_vec, rot_turn) = if up(from_axis) && up(held_axis) {
            ([0.0, 0.0, 1.0], None)
        } else {
            let Some(a_from) = unit_axis(from_axis.unwrap_or([0.0, 0.0, 1.0])) else {
                unjudged_moves += 1;
                continue;
            };
            let Some(a_to) = unit_axis(held_axis.unwrap_or([0.0, 0.0, 1.0])) else {
                unjudged_moves += 1;
                continue;
            };
            // Fail closed on simultaneous 5-axis changing-pose moves; fixed 3+2 stays judged.
            let cos_turn = a_from[0] * a_to[0] + a_from[1] * a_to[1] + a_from[2] * a_to[2];
            if !cos_turn.is_finite() || cos_turn < 1.0 - 1e-9 {
                unjudged_moves += 1;
                continue;
            }
            if fixed && let Some(rot) = axis {
                let Some(th) = upright_turn(rot, a_to) else {
                    unjudged_moves += 1;
                    continue;
                };
                ([0.0, 0.0, 1.0], Some((rot, th)))
            } else {
                (a_to, None)
            }
        };

        let hole = hole_for_move(path, i);
        let pos = [m.to.x, m.to.y, m.to.z];
        let mut move_unjudged = false;

        for b in stack {
            if b.hi - b.lo <= 0.0 {
                continue;
            }
            if !(b.lo.is_finite() && b.hi.is_finite() && b.r.is_finite()) {
                move_unjudged = true;
                continue;
            }
            for &(p0, p1, pad) in &segs {
                let (ep0, ep1) = match rot_turn {
                    Some((rot, th)) => (turn_about(rot, p0, th), turn_about(rot, p1, th)),
                    None => (p0, p1),
                };
                let dist = match fixture_mesh {
                    Some(mesh) => mesh.band_signed_distance_along(ep0, ep1, ax_vec, b.lo, b.hi, b.r, pad),
                    None => band_signed_distance_box(ep0, ep1, ax_vec, b.lo, b.hi, b.r, fixture_box, pad),
                };
                let Some(d) = dist else {
                    move_unjudged = true;
                    continue;
                };
                let cand = PartClearance { distance_mm: d, move_index: i, hole, position: pos };
                let reported_part = if m.kind == MoveKind::Rapid && b.part == FixturePart::Flute {
                    FixturePart::Rapid
                } else {
                    b.part
                };
                match b.part {
                    FixturePart::Flute | FixturePart::Rapid => update_part(&mut cutter, cand),
                    FixturePart::Shank => update_part(&mut shank, cand),
                    FixturePart::Holder => update_part(&mut holder, cand),
                    FixturePart::Spindle => update_part(&mut spindle, cand),
                }
                if overall.is_none_or(|(_, cur)| d < cur.distance_mm - 1e-9) {
                    overall = Some((reported_part, cand));
                }
                if let Some(h) = hole
                    && let Some(slot) = hole_acc.get_mut(h - 1)
                {
                    let xy = path.cycles.get(h - 1).map_or([pos[0], pos[1]], |c| [c.xy.x, c.xy.y]);
                    let entry = slot.get_or_insert(HoleClearance {
                        hole: h,
                        xy,
                        distance_mm: d,
                        move_index: i,
                        part: reported_part,
                        cutter_mm: None,
                        shank_mm: None,
                        holder_mm: None,
                        spindle_mm: None,
                    });
                    if d < entry.distance_mm - 1e-9 {
                        entry.distance_mm = d;
                        entry.move_index = i;
                        entry.part = reported_part;
                    }
                    match b.part {
                        FixturePart::Flute | FixturePart::Rapid => update_opt_min(&mut entry.cutter_mm, d),
                        FixturePart::Shank => update_opt_min(&mut entry.shank_mm, d),
                        FixturePart::Holder => update_opt_min(&mut entry.holder_mm, d),
                        FixturePart::Spindle => update_opt_min(&mut entry.spindle_mm, d),
                    }
                }
            }
        }
        if move_unjudged {
            unjudged_moves += 1;
        }
    }

    let (min_part, best) = overall?;
    let holes = hole_acc.into_iter().flatten().collect();
    Some(FixtureClearance {
        min_distance_mm: best.distance_mm,
        min_part,
        move_index: best.move_index,
        hole: best.hole,
        position: best.position,
        cutter,
        shank,
        holder,
        spindle,
        holes,
        used_mesh,
        unjudged_moves,
    })
}
