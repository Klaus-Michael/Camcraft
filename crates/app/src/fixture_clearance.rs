//! Per-setup fixture clearance report (#7223): minimum signed distance
//! from cutter, shank, holder, and spindle housing to each fixture's
//! exact collision geometry (closed triangle mesh when available, else
//! collision box), per operation, per enabled pattern copy, and per drill hole.
//!
//! Reads the same workholding list (`fixture::for_each_workholding_box`),
//! meshes (`fixture::meshes_for`), mill tool/neck/holder stack (`tool_body`,
//! `verify::steel_stack`), smoothing deviation (`smoothing::deviation_of`,
//! #5773), arc chord flattening, rotary axis (`fixture::rotary_axis_of`), and
//! active pattern-folder shifted copies (`pattern_folder::enabled_offsets`,
//! `cl::transform::copies`) as the post gate (`fixture_struck::op_hits` and
//! `posting_pattern::pattern_problems`), and folds `picked_tool_steel_hits`
//! and `lathe_steel_hits` collisions (marking clear turning ops `NotChecked`)
//! so operations blocked by those tool-to-fixture laws never report `Pass`.
//! An op that the gate judges along a turning chain (#1973,
//! `fixture::turning_chain_at`) is `NotChecked`.
//! Non-tool-to-fixture gate clauses (`CarriedFixture`, `IndexSwing`,
//! `SwingStanding`) are outside this report and stay in their own post-gate
//! clauses.
//!
//! Provenance: our own report over `camcraft_sim::verify::clearance`;
//! no vendor material consulted.

use flecs_ecs::prelude::*;

use crate::fixture::{self, FixtureBox, MeshedFixture};
use crate::fixture_struck::housing_of;
use crate::operation::{self, OpStatus};
use crate::verify::clearance::FixtureClearance;
use crate::verify::FixturePart;
use crate::{active_program, model, setup};

#[path = "fixture_clearance_gate.rs"]
mod gate;
#[path = "fixture_clearance_pattern.rs"]
mod pattern;
#[path = "fixture_clearance_threshold.rs"]
mod threshold;
#[path = "fixture_clearance_view.rs"]
mod view;

pub use threshold::{
    set_stored_thresholds, set_threshold, stored_thresholds, threshold_of, validate_threshold,
    FixtureClearanceThreshold, SetFixtureClearanceThreshold, DEFAULT_THRESHOLD_MM, MAX_THRESHOLD_MM,
};
pub use view::part_word;

/// Overall verdict for a setup or program clearance report.
/// `Pass` is returned ONLY when every operation and fixture was checked
/// cleanly with no collisions and no clearances below threshold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearanceStatus {
    Pass,
    Warning,
    Collision,
    NotChecked,
}

impl ClearanceStatus {
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Warning => "warning",
            Self::Collision => "collision",
            Self::NotChecked => "not_checked",
        }
    }
}

/// One `(operation, fixture)` clearance reading.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureClearanceEntry {
    pub fixture: String,
    pub clearance: FixtureClearance,
    pub below_threshold: bool,
    pub collision: bool,
}

/// Clearance report for one operation (or shifted pattern copy) across all
/// fixtures in its setup.
#[derive(Clone, Debug, PartialEq)]
pub struct OpClearanceReport {
    pub key: String,
    pub name: String,
    pub tool: String,
    pub checked: bool,
    pub not_checked_reason: Option<String>,
    pub entries: Vec<FixtureClearanceEntry>,
}

/// A non-collision clearance below the configured threshold.
#[derive(Clone, Debug, PartialEq)]
pub struct ClearanceWarning {
    pub setup: Option<String>,
    pub op_key: String,
    pub op_name: String,
    pub fixture: String,
    pub part: FixturePart,
    pub distance_mm: f64,
    pub threshold_mm: f64,
    pub move_index: usize,
    pub hole: Option<usize>,
    pub message: String,
}

/// An operation, fixture, or setup scope that could not be checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearanceNotChecked {
    pub setup: Option<String>,
    pub op_key: Option<String>,
    pub reason: String,
}

/// Clearance report for one setup context.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupClearanceReport {
    pub setup: Option<String>,
    pub threshold_mm: f64,
    pub fixtures: Vec<String>,
    pub operations: Vec<OpClearanceReport>,
    pub warnings: Vec<ClearanceWarning>,
    pub not_checked: Vec<ClearanceNotChecked>,
    pub status: ClearanceStatus,
}

/// Clearance report across all setups in program order.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramClearanceReport {
    pub setups: Vec<SetupClearanceReport>,
    pub warnings: Vec<ClearanceWarning>,
    pub not_checked: Vec<ClearanceNotChecked>,
    pub status: ClearanceStatus,
}

/// Format a move/hole location consistently across reports and warnings.
#[must_use]
pub fn location_label(move_index: usize, hole: Option<usize>) -> String {
    match hole {
        Some(h) => format!("hole {h}, move {move_index}"),
        None => format!("move {move_index}"),
    }
}

/// Compute the clearance report for one setup using its configured threshold.
#[must_use]
pub fn for_setup(world: &World, declared: Option<&str>) -> SetupClearanceReport {
    for_setup_with_threshold(world, declared, threshold_of(world, declared))
}

/// Compute the clearance report for one setup using an explicit `threshold_mm`.
#[must_use]
pub fn for_setup_with_threshold(
    world: &World,
    declared: Option<&str>,
    threshold_mm: f64,
) -> SetupClearanceReport {
    let target = setup::effective(world, declared);
    let ctx = target.as_deref();
    let threshold_mm = validate_threshold(threshold_mm).unwrap_or(DEFAULT_THRESHOLD_MM);

    let mut named_boxes: Vec<(String, FixtureBox, bool)> = Vec::new();
    fixture::for_each_workholding_box(world, ctx, |name, b, fixed| {
        named_boxes.push((name.to_owned(), b, fixed));
    });
    let meshes: Vec<MeshedFixture> = fixture::meshes_for(world, ctx);
    let fixtures: Vec<String> = named_boxes.iter().map(|(n, _, _)| n.clone()).collect();

    let mut not_checked: Vec<ClearanceNotChecked> = Vec::new();
    for unreadable in fixture::unreadable_for(world, ctx) {
        not_checked.push(ClearanceNotChecked {
            setup: target.clone(),
            op_key: None,
            reason: format!("fixture '{unreadable}' has no finite collision geometry"),
        });
    }

    let ops: Vec<(String, Entity)> = active_program::active(world)
        .into_iter()
        .filter(|(_, e)| {
            let op_setup = model::operation_of(world, e).and_then(|o| o.setup);
            setup::effective(world, op_setup.as_deref()) == target
        })
        .collect();

    if fixtures.is_empty() {
        not_checked.push(ClearanceNotChecked {
            setup: target.clone(),
            op_key: None,
            reason: "no fixtures in setup".to_owned(),
        });
    }
    if ops.is_empty() {
        not_checked.push(ClearanceNotChecked {
            setup: target.clone(),
            op_key: None,
            reason: "no active operations in setup".to_owned(),
        });
    }

    let patterns = pattern::for_setup(world, ctx, &ops);
    for reason in &patterns.refusals {
        not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: None, reason: reason.clone() });
    }

    let spindle = housing_of(crate::machine::of_setup(world, ctx).1.as_ref());
    let mut operations = Vec::with_capacity(ops.len());
    let mut warnings = Vec::new();
    let mut any_collision = false;
    let fix = gate::SetupFixtures {
        target: &target,
        threshold_mm,
        named_boxes: &named_boxes,
        meshes: &meshes,
    };

    for (key, e) in ops {
        let name = model::operation_label(world, &key, &e);
        let Some(op) = model::operation_of(world, &e) else {
            let reason = format!("{name}: operation record is missing");
            not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: Some(key.clone()), reason: reason.clone() });
            operations.push(OpClearanceReport { key, name, tool: String::new(), checked: false, not_checked_reason: Some(reason), entries: Vec::new() });
            continue;
        };
        let tool_name = op.tool.clone();
        let status = operation::status_of(world, &e);
        let cache = model::toolpath_of(world, &e);
        if status != OpStatus::Ok || cache.is_none() {
            let reason = format!("{name}: toolpath is not current ({status:?})");
            not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: Some(key.clone()), reason: reason.clone() });
            operations.push(OpClearanceReport { key, name, tool: tool_name, checked: false, not_checked_reason: Some(reason), entries: Vec::new() });
            continue;
        }
        let Some(cache) = cache else { continue };
        if fixtures.is_empty() {
            operations.push(OpClearanceReport { key, name, tool: tool_name, checked: false, not_checked_reason: Some("no fixtures in setup".to_owned()), entries: Vec::new() });
            continue;
        }
        let Some((tool_entity, tool)) = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t).map(|d| (t, d)))
        else {
            let reason = format!("{name}: tool '{}' not found", op.tool);
            not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: Some(key.clone()), reason: reason.clone() });
            operations.push(OpClearanceReport { key, name, tool: tool_name, checked: false, not_checked_reason: Some(reason), entries: Vec::new() });
            continue;
        };
        // #1973: the gate judges this op along its turning chain, which the distances here do not read.
        if let Some(reason) = gate::chain_not_checked(world, &e, &op, &cache.path, &name) {
            not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: Some(key.clone()), reason: reason.clone() });
            operations.push(OpClearanceReport { key, name, tool: tool_name, checked: false, not_checked_reason: Some(reason), entries: Vec::new() });
            continue;
        }
        let stored = tool.geom();
        let neck = crate::tool_cutter::neck_of(world, &tool_entity, &tool);
        let (tool, body) = match crate::tool_body::judged(world, &tool_entity, tool) {
            Ok(v) => v,
            Err(why) => {
                let reason = format!("{name}: tool {}: {why}", op.tool);
                not_checked.push(ClearanceNotChecked { setup: target.clone(), op_key: Some(key.clone()), reason: reason.clone() });
                operations.push(OpClearanceReport { key, name, tool: tool_name, checked: false, not_checked_reason: Some(reason), entries: Vec::new() });
                continue;
            }
        };
        let tool = crate::operation::planned_tool(tool, &op.params); // #8826
        let neck = camcraft_tools::neck::shank_with_body(&stored, body.as_ref(), neck);
        let holder = crate::tool_body::stack(&tool.geom(), body.as_ref()).with_neck(neck);
        let geom = crate::undercut::fixture_geom(&tool);
        let stack = crate::verify::steel_stack(&geom, &holder, spindle);
        let rot_axis = fixture::rotary_axis_of(world, &op);
        let lathe = crate::tool_body_lathe::clearance_of(world, &tool_entity);
        let is_turning = gate::is_turning_op(&op, lathe.as_deref());

        let mut acc = gate::ReportAccum {
            warnings: &mut warnings,
            not_checked: &mut not_checked,
            any_collision: &mut any_collision,
        };
        let ev = gate::OpEval {
            key: &key,
            label: &name,
            op: &op,
            path: &cache.path,
            tool: &tool,
            stack: &stack,
            rot_axis: rot_axis.as_ref(),
            lathe: lathe.as_deref(),
            is_turning,
        };
        operations.push(gate::eval_path(world, &fix, &ev, &mut acc));

        for (copy_label, shift) in patterns.copies_for(&key) {
            match crate::cl::transform::copies(&cache.path, &[*shift], 0.0) {
                Ok(shifted_path) => {
                    let copy_ev = gate::OpEval {
                        label: copy_label,
                        path: &shifted_path,
                        ..ev
                    };
                    operations.push(gate::eval_path(world, &fix, &copy_ev, &mut acc));
                }
                Err(why) => {
                    let reason = format!("{copy_label}: {why}");
                    acc.not_checked.push(ClearanceNotChecked {
                        setup: target.clone(),
                        op_key: Some(key.clone()),
                        reason: reason.clone(),
                    });
                    operations.push(OpClearanceReport {
                        key: key.clone(),
                        name: copy_label.clone(),
                        tool: tool_name.clone(),
                        checked: false,
                        not_checked_reason: Some(reason),
                        entries: Vec::new(),
                    });
                }
            }
        }
    }

    let status = if any_collision {
        ClearanceStatus::Collision
    } else if !not_checked.is_empty() {
        ClearanceStatus::NotChecked
    } else if !warnings.is_empty() {
        ClearanceStatus::Warning
    } else {
        ClearanceStatus::Pass
    };

    SetupClearanceReport { setup: target, threshold_mm, fixtures, operations, warnings, not_checked, status }
}

/// Compute the clearance report across all setups in program order.
#[must_use]
pub fn program(world: &World) -> ProgramClearanceReport {
    program_with_threshold(world, None)
}

/// Compute the clearance report across all setups, optionally overriding
/// every setup's threshold with `override_mm`.
#[must_use]
pub fn program_with_threshold(world: &World, override_mm: Option<f64>) -> ProgramClearanceReport {
    let names = setup::names(world);
    let contexts: Vec<Option<String>> = if names.is_empty() {
        vec![None]
    } else {
        names.into_iter().map(Some).collect()
    };
    let setups: Vec<SetupClearanceReport> = contexts
        .iter()
        .map(|s| match override_mm {
            Some(mm) => for_setup_with_threshold(world, s.as_deref(), mm),
            None => for_setup(world, s.as_deref()),
        })
        .collect();
    let warnings: Vec<ClearanceWarning> = setups.iter().flat_map(|s| s.warnings.iter().cloned()).collect();
    let not_checked: Vec<ClearanceNotChecked> = setups.iter().flat_map(|s| s.not_checked.iter().cloned()).collect();
    let status = if setups.iter().any(|s| s.status == ClearanceStatus::Collision) {
        ClearanceStatus::Collision
    } else if !not_checked.is_empty() || setups.is_empty() {
        ClearanceStatus::NotChecked
    } else if !warnings.is_empty() {
        ClearanceStatus::Warning
    } else {
        ClearanceStatus::Pass
    };
    ProgramClearanceReport { setups, warnings, not_checked, status }
}

/// Non-blocking clearance warning messages for a posted mount's setups.
#[must_use]
pub fn warnings_for_setups(world: &World, setups: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let list: Vec<Option<&str>> = if setup::names(world).is_empty() || setups.is_empty() {
        vec![None]
    } else {
        setups.iter().map(|s| Some(s.as_str())).collect()
    };
    for s in list {
        let rep = for_setup(world, s);
        for w in rep.warnings {
            if !out.contains(&w.message) {
                out.push(w.message);
            }
        }
    }
    out
}
