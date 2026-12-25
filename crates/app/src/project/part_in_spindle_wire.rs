//! Validate saved spindle work before loading any entities (#3406).
//! Provenance: our own project grammar and command validation rules.

use super::*;

/// Select the version that can represent all records in the document.
pub(super) fn written_version(entities: &[EntityDto]) -> u32 {
    let holds_tip_form = entities
        .iter()
        .filter_map(|entity| entity.tool.as_ref())
        .any(|tool| !tool.tip_form.is_sharp());
    let ordinary = written_project_version(holds_tip_form);
    let holds_part_in_spindle = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.part_in_spindle.is_some());
    let spindle = if holds_part_in_spindle {
        ordinary.max(PART_IN_SPINDLE_PROJECT_VERSION)
    } else {
        ordinary
    };
    // #3592: a setup that states its trunnion pivot or work datum.
    let holds_trunnion_mount = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.trunnion_pivot.is_some() || setup.work_datum.is_some());
    let mounted = if holds_trunnion_mount { spindle.max(TRUNNION_MOUNT_PROJECT_VERSION) } else { spindle };
    // #4303: a Contour finish sequence or finish feed steps above the mount.
    let holds_contour_finish = entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| {
        matches!(&op.params, ParamsDto::Contour { finish, finish_feed, .. } if finish.is_some() || finish_feed.is_some())
    });
    let finished = if holds_contour_finish { mounted.max(super::file::CONTOUR_FINISH_PROJECT_VERSION) } else { mounted };
    // #4596: a persistent model group steps above the finish step.
    let holds_model_group = entities.iter().any(|entity| matches!(entity.kind, Some(EntityKind::ModelGroup)));
    let grouped = if holds_model_group { finished.max(super::file::MODEL_GROUP_PROJECT_VERSION) } else { finished };
    // #4719: a 2D Pocket's explicit retract feed steps above the group step.
    let holds_retract_feed = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| {
            matches!(
                &op.params,
                ParamsDto::Pocket { links: Some(l), .. }
                    if l.approach.as_ref().is_some_and(|a| a.retract_feed.is_some())
            )
        });
    let fed = if holds_retract_feed { grouped.max(RETRACT_FEED_PROJECT_VERSION) } else { grouped };
    // #1449: "pre-drilled only" on any operation steps above v93.
    let holds_predrilled_only = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|op| asks_predrilled_only(&op.params));
    let predrilled = if holds_predrilled_only { fed.max(super::file::PREDRILLED_ONLY_PROJECT_VERSION) } else { fed };
    // #4670: a non-default coarse_cause steps above v94.
    let holds_coarse_cause = entities.iter().any(|entity| !entity.coarse_cause.is_default());
    let coarse = if holds_coarse_cause { predrilled.max(super::file::COARSE_CAUSE_PROJECT_VERSION) } else { predrilled };
    // #5985: a shared geometry steps above coarse_cause (v96).
    let geometry = if super::shared_geometry_dto::holds_geometry(entities) {
        coarse.max(super::shared_geometry_dto::SHARED_GEOMETRY_PROJECT_VERSION)
    } else {
        coarse
    };
    // #5455: a setup that states its WCS origin from its rotary pivot steps
    // above shared geometry (v97).
    let holds_wcs_from_pivot =
        entities.iter().filter_map(|entity| entity.setup.as_ref()).any(|setup| setup.wcs_from_pivot.is_some());
    let pivot =
        if holds_wcs_from_pivot { geometry.max(super::file::WCS_FROM_PIVOT_PROJECT_VERSION) } else { geometry };
    // #4718: nonzero floor stock steps above each earlier conditional step,
    // the WCS-from-pivot step included: a file with all of them is v98.
    let holds_floor_stock = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .any(|operation| operation.params.has_nonzero_floor_stock());
    let floor = if holds_floor_stock { pivot.max(FLOOR_STOCK_PROJECT_VERSION) } else { pivot };
    // #6509: a Trace edge-follow record steps above every earlier step,
    // floor stock included.
    let edge = if super::edge_follow_dto::holds_edge_follow(entities) {
        floor.max(super::edge_follow_dto::EDGE_FOLLOW_PROJECT_VERSION)
    } else {
        floor
    };
    // #5172: a per-operation spindle speed override steps above every other
    // step, the edge-follow step included: a file with it is v101, whatever
    // other keys it holds.
    let holds_op_spindle_rpm =
        entities.iter().filter_map(|entity| entity.operation.as_ref()).any(|op| op.spindle_rpm.is_some());
    let spindle =
        if holds_op_spindle_rpm { edge.max(super::op_spindle_version::OP_SPINDLE_RPM_PROJECT_VERSION) } else { edge };
    // #7127: a tool loaded by hand steps above v101 (v102).
    let holds_manual_load = entities.iter().filter_map(|entity| entity.tool.as_ref()).any(|tool| tool.manual_load);
    let spindle = super::manual_load_version::written(spindle, holds_manual_load);
    // #5447: a cached ramp-law finding steps above every other step (v112).
    // An older reader has no `ramp_too_steep` tag and must refuse the file
    // by its version.
    let holds_ramp_finding = entities
        .iter()
        .filter_map(|entity| entity.operation.as_ref())
        .filter_map(|op| op.cache.as_ref())
        .any(|cache| cache.warnings.iter().any(|w| matches!(w, Warning::RampTooSteep { .. })));
    let spindle =
        if holds_ramp_finding { spindle.max(super::ramp_limit_version::RAMP_LIMIT_PROJECT_VERSION) } else { spindle };
    // #6137: a tool that states a maximum chip load steps above it (v103).
    let holds_chip_load = entities.iter().filter_map(|entity| entity.tool.as_ref()).any(|tool| tool.max_chip_load.is_some());
    let chip = super::max_chip_load_version::written(spindle, holds_chip_load);
    // #7882: a contour that states a tab position steps above it (v104).
    let tabs = super::contour_tab_version::written(chip, super::contour_tab_version::holds_tab_positions(entities));
    // #4095: the deep-hole pecking group steps above every other step (v108).
    let peck = super::deep_peck_version::written(tabs, super::deep_peck_version::holds(entities));
    // #6374: a replaced modeled thread steps above every other step (v109).
    let threaded = super::thread_callouts_dto::written(peck, entities);
    // #6645: a setup-managed "Probe work offset" op steps above every other step (v110).
    if super::setup_probe_wire::holds_setup_probe(entities) {
        threaded.max(super::setup_probe_wire::SETUP_PROBE_PROJECT_VERSION)
    } else {
        threaded
    }
}

/// #1449: the operation's saved approach says "pre-drilled only", on any
/// kind. A params record that does not serialize steps the file too: an
/// old reader refuses a file it might misread.
fn asks_predrilled_only(params: &ParamsDto) -> bool {
    let Ok(value) = serde_json::to_value(params) else {
        return true;
    };
    let on = |v: &serde_json::Value| v.pointer("/links/approach/predrilled_only") == Some(&serde_json::Value::Bool(true));
    on(&value) || value.as_object().is_some_and(|kinds| kinds.values().any(on))
}

pub(super) fn check(file: &ProjectFile) -> Result<(), ProjectError> {
    super::setup_probe_wire::check(file)?;
    for dto in &file.entities {
        let Some(setup) = &dto.setup else { continue };
        let Some(mode) = &setup.part_in_spindle else {
            continue;
        };
        if let Some(why) = crate::part_in_spindle::invalid(mode) {
            return Err(corrupt(format!("setup '{}': {why}", dto.name)));
        }
        let machine = match &setup.machine {
            Some(own) => own.machine.as_ref(),
            None => file.machine.as_ref().map(|m| &m.machine),
        };
        let kind = crate::machine::kind(machine);
        if kind != crate::machine::Kind::Mill {
            return Err(corrupt(format!(
                "setup '{}': part-in-spindle mode requires a mill; its machine is a {}",
                dto.name,
                kind.word()
            )));
        }
        for station in &mode.stations {
            if !file.entities.iter().any(|tool| {
                tool.name == station.tool
                    && tool.kind == Some(EntityKind::Tool)
                    && tool.tool.is_some()
            }) {
                return Err(corrupt(format!(
                    "setup '{}': table station '{}' does not name a tool",
                    dto.name, station.tool
                )));
            }
        }
    }
    Ok(())
}
