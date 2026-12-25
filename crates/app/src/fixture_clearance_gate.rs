//! Gate-parity and path-evaluation helpers for [`crate::fixture_clearance`]
//! (#7223): folds turning/lathe and picked-tool steel laws from
//! [`crate::fixture_struck::op_hits`] and judges a single path (copy 1 or a
//! shifted pattern copy) against every setup fixture.
//!
//! Provenance: our own composition over `camcraft_sim::verify::clearance`,
//! `operation::picked_tool_steel_hits`, and `operation::lathe_steel_hits`;
//! no vendor material consulted.

use camcraft_sim::fixture::FIXTURE_HIT_TOL;
use camcraft_tools::lathe_holder::LatheClearance;
use flecs_ecs::prelude::{Entity, World};

use crate::cl::Toolpath as ClPath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::Point3;
use crate::operation::{self, Section};
use crate::schema::Operation;
use crate::tools::Tool;
use crate::verify::clearance::{hole_for_move, path_clearance_to_fixture, FixtureClearance, PartClearance};
use crate::verify::{FixturePart, SteelBand, Warning};

use super::{
    location_label, part_word, ClearanceNotChecked, ClearanceWarning, FixtureClearanceEntry,
    OpClearanceReport,
};

/// True when an operation relies on turning/lathe steel laws whose exact
/// non-collision signed distance is not computed by the mill `steel_stack`.
pub(super) fn is_turning_op(op: &Operation, lathe: Option<&LatheClearance>) -> bool {
    op.params.kind().info().section == Section::Turning || lathe.is_some()
}

/// Why an op that the gate judges along a turning chain (#1973, an A cradle
/// carrying a C platter) is not checked here, or None. The distances of this
/// report read one rotary line at most, so on a chain they are not those of
/// the machine; a chain that the gate refuses is not checked either.
pub(super) fn chain_not_checked(world: &World, e: &Entity, op: &Operation, path: &ClPath, label: &str) -> Option<String> {
    match crate::fixture::turning_chain_at(world, Some(e), op, path) {
        Ok(None) => None,
        Ok(Some(_)) => Some(format!("{label}: clearance on nested rotaries is not computed (the post gate judges the turning chain)")),
        Err(why) => Some(format!("{label}: {why}")),
    }
}

/// Run the non-mill workholding laws (`picked_tool_steel_hits` and
/// `lathe_steel_hits`) on a single fixture box, matching `fixture_struck::op_hits`.
pub(super) fn extra_fixture_hits(
    world: &World,
    op: &Operation,
    path: &ClPath,
    tool: &Tool,
    lathe: Option<&LatheClearance>,
    fbox: &FixtureBox,
    is_fixed: bool,
) -> Result<Vec<Warning>, String> {
    let one = std::slice::from_ref(fbox);
    let steel = if is_fixed { (&[][..], one) } else { (one, &[][..]) };
    let mut hits = operation::picked_tool_steel_hits(world, op, path, tool, steel)?;
    if let Some(body) = lathe {
        for w in operation::lathe_steel_hits(world, op, path, body, steel)
            .map_err(|e| format!("tool {}: {e}", op.tool))?
        {
            if !hits.contains(&w) {
                hits.push(w);
            }
        }
    }
    Ok(hits)
}

fn fold_part_slot(slot: &mut Option<PartClearance>, cand: PartClearance) {
    if slot.is_none_or(|cur| cur.distance_mm >= 0.0) {
        *slot = Some(cand);
    }
}

/// Fold any `FixtureHit` warnings from turning/lathe or picked-tool laws into
/// `cl` as a strictly negative clearance (`-FIXTURE_HIT_TOL`), creating a
/// `FixtureClearance` if the mill stack produced `None`.
pub(super) fn fold_extra_hits(
    mut cl: Option<FixtureClearance>,
    path: &ClPath,
    hits: &[Warning],
    used_mesh: bool,
) -> Option<FixtureClearance> {
    for hit in hits {
        let Warning::FixtureHit { at, fixture_part } = *hit else {
            continue;
        };
        let hole = hole_for_move(path, at);
        let position = path.moves.get(at).map_or([0.0; 3], |m| [m.to.x, m.to.y, m.to.z]);
        let cand = PartClearance { distance_mm: -FIXTURE_HIT_TOL, move_index: at, hole, position };
        let entry = cl.get_or_insert_with(|| FixtureClearance {
            min_distance_mm: cand.distance_mm,
            min_part: fixture_part,
            move_index: at,
            hole,
            position,
            cutter: None,
            shank: None,
            holder: None,
            spindle: None,
            holes: Vec::new(),
            used_mesh,
            unjudged_moves: 0,
        });
        if entry.min_distance_mm >= 0.0 {
            entry.min_distance_mm = cand.distance_mm;
            entry.min_part = fixture_part;
            entry.move_index = at;
            entry.hole = hole;
            entry.position = position;
        }
        match fixture_part {
            FixturePart::Flute | FixturePart::Rapid => fold_part_slot(&mut entry.cutter, cand),
            FixturePart::Shank => fold_part_slot(&mut entry.shank, cand),
            FixturePart::Holder => fold_part_slot(&mut entry.holder, cand),
            FixturePart::Spindle => fold_part_slot(&mut entry.spindle, cand),
        }
    }
    cl
}

pub(super) struct SetupFixtures<'a> {
    pub target: &'a Option<String>,
    pub threshold_mm: f64,
    pub named_boxes: &'a [(String, FixtureBox, bool)],
    pub meshes: &'a [MeshedFixture],
}

pub(super) struct OpEval<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub op: &'a Operation,
    pub path: &'a ClPath,
    pub tool: &'a Tool,
    pub stack: &'a [SteelBand],
    pub rot_axis: Option<&'a camcraft_sim::verify::RotaryAxis>,
    pub lathe: Option<&'a LatheClearance>,
    pub is_turning: bool,
}

pub(super) struct ReportAccum<'a> {
    pub warnings: &'a mut Vec<ClearanceWarning>,
    pub not_checked: &'a mut Vec<ClearanceNotChecked>,
    pub any_collision: &'a mut bool,
}

/// Grow each face of a fixture collision box outward by `d` (#5773),
/// matching `fixture_struck::grown`.
fn grown_box(b: &FixtureBox, d: f64) -> FixtureBox {
    let out = |p: Point3, k: f64| Point3::new(p.x + k, p.y + k, p.z + k);
    FixtureBox { min: out(b.min, -d), max: out(b.max, d) }
}

/// Judge one path (base operation or enabled shifted pattern copy) against
/// all workholding fixtures in the setup.
pub(super) fn eval_path(
    world: &World,
    fix: &SetupFixtures<'_>,
    ev: &OpEval<'_>,
    acc: &mut ReportAccum<'_>,
) -> OpClearanceReport {
    let mut entries = Vec::with_capacity(fix.named_boxes.len());
    let mut op_incomplete: Option<String> = None;
    let mut op_collision = false;

    // #5773: when post smoothing is on, mirror `fixture_struck::op_hits` by
    // growing steel bands on meshed fixtures and growing boxes on unmeshed
    // boxes and non-mill steel checks by `smoothing::deviation_of`.
    let swell = crate::smoothing::deviation_of(world, ev.op);
    let grown_stack: Vec<SteelBand> = if swell > 0.0 {
        ev.stack
            .iter()
            .map(|b| SteelBand { lo: b.lo - swell, hi: b.hi + swell, r: b.r + swell, ..*b })
            .collect()
    } else {
        Vec::new()
    };

    for (fname, fbox, is_fixed) in fix.named_boxes {
        let twins = fix.named_boxes.iter().filter(|(_, o, _)| o == fbox).count();
        let mut owners = fix.meshes.iter().filter(|m| m.aabb == *fbox);
        let mesh_ref = match (twins, owners.next(), owners.next()) {
            (1, Some(m), None) => m.mesh().ok(),
            _ => None,
        };
        let judged_box = if swell > 0.0 { grown_box(fbox, swell) } else { *fbox };
        let judged_stack = if swell > 0.0 && mesh_ref.is_some() { &grown_stack[..] } else { ev.stack };
        let extra_hits =
            match extra_fixture_hits(world, ev.op, ev.path, ev.tool, ev.lathe, &judged_box, *is_fixed) {
                Ok(h) => h,
                Err(why) => {
                    let reason = format!("{}: {why}", ev.label);
                    acc.not_checked.push(ClearanceNotChecked {
                        setup: fix.target.clone(),
                        op_key: Some(ev.key.to_owned()),
                        reason: reason.clone(),
                    });
                    op_incomplete.get_or_insert(reason);
                    Vec::new()
                }
            };
        let raw = path_clearance_to_fixture(
            ev.path, judged_stack, &judged_box, mesh_ref, *is_fixed, ev.rot_axis, operation::GOUGE_TOL,
        );
        let Some(cl) = fold_extra_hits(raw, ev.path, &extra_hits, mesh_ref.is_some()) else {
            let reason = format!("{}: could not judge clearance to '{fname}'", ev.label);
            acc.not_checked.push(ClearanceNotChecked {
                setup: fix.target.clone(),
                op_key: Some(ev.key.to_owned()),
                reason: reason.clone(),
            });
            op_incomplete.get_or_insert(reason);
            continue;
        };
        if cl.unjudged_moves > 0 {
            let reason = format!("{}: {} move(s) unjudged against '{fname}'", ev.label, cl.unjudged_moves);
            acc.not_checked.push(ClearanceNotChecked {
                setup: fix.target.clone(),
                op_key: Some(ev.key.to_owned()),
                reason: reason.clone(),
            });
            op_incomplete.get_or_insert(reason);
        }
        let collision = cl.min_distance_mm < 0.0;
        let below_threshold = !collision && !ev.is_turning && cl.min_distance_mm < fix.threshold_mm;
        if collision {
            *acc.any_collision = true;
            op_collision = true;
        }
        if below_threshold {
            let loc = location_label(cl.move_index, cl.hole);
            let msg = format!(
                "{}: {} clears '{fname}' by {:.3} mm (below {:.3} mm threshold) at {loc}",
                ev.label,
                part_word(cl.min_part),
                cl.min_distance_mm,
                fix.threshold_mm,
            );
            acc.warnings.push(ClearanceWarning {
                setup: fix.target.clone(),
                op_key: ev.key.to_owned(),
                op_name: ev.label.to_owned(),
                fixture: fname.clone(),
                part: cl.min_part,
                distance_mm: cl.min_distance_mm,
                threshold_mm: fix.threshold_mm,
                move_index: cl.move_index,
                hole: cl.hole,
                message: msg,
            });
        }
        entries.push(FixtureClearanceEntry {
            fixture: fname.clone(),
            clearance: cl,
            below_threshold,
            collision,
        });
    }
    if ev.is_turning && !op_collision {
        let reason = format!("{}: turning clearance distance is not computed (collision gate checked)", ev.label);
        acc.not_checked.push(ClearanceNotChecked {
            setup: fix.target.clone(),
            op_key: Some(ev.key.to_owned()),
            reason: reason.clone(),
        });
        op_incomplete.get_or_insert(reason);
    }
    OpClearanceReport {
        key: ev.key.to_owned(),
        name: ev.label.to_owned(),
        tool: ev.op.tool.clone(),
        checked: op_incomplete.is_none() && !entries.is_empty(),
        not_checked_reason: op_incomplete,
        entries,
    }
}
