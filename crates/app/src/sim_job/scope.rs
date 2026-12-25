//! What a sim job covers: the setup, its frame, its stock history and its
//! operations, with each refusal named.
//! Provenance: our own rules over this repo's post gate (`posting::program_ops`)
//! and read-back plan (`camcraft_gcode::readback::plan_op`).

use camcraft_gcode::readback::{plan_op, OpFacts, PlanFrame};
use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::machine::Kind;
use crate::operation::{self, Family};
use crate::setup_stock::{self, StockSource};
use crate::{model, pattern_folder, posting, setup, setup_align, setup_mount, setup_wcs_flip};

/// The work offset of a setup: the zero of the program in the setup frame.
pub(super) struct Frame {
    pub origin: [f64; 3],
    /// 1 = G54 .. 6 = G59.
    pub work_offset: u8,
}

/// One operation of the job.
pub(super) struct JobOp {
    pub name: String,
    pub tool: String,
    pub clearance_z: f64,
    pub retract_z: f64,
    pub path: Toolpath,
}

/// The setup to export; `None` for a document that declares none.
pub(super) fn target(world: &World, asked: Option<&str>) -> Result<Option<String>, String> {
    let names = setup::names(world);
    match asked {
        Some(name) if names.iter().any(|n| n == name) => Ok(Some(name.to_owned())),
        Some(name) => Err(format!("no setup named '{name}'")),
        None if names.len() > 1 => Err(format!(
            "the project has {} setups ({}) - a sim job holds one setup, so name it",
            names.len(),
            names.join(", ")
        )),
        None => Ok(names.into_iter().next()),
    }
}

fn label(setup: Option<&str>) -> String {
    setup.map_or_else(|| "the project".to_owned(), |s| format!("setup '{s}'"))
}

/// The work offset of `setup`, refusing every frame the job cannot state.
pub(super) fn frame(world: &World, setup: Option<&str>) -> Result<Frame, String> {
    let at = label(setup);
    let kind = setup_mount::kind_of_setup(world, setup);
    if kind != Kind::Mill {
        return Err(format!("{at}: its machine is no mill - a sim job holds mill work only"));
    }
    if let Some(machine) = setup_mount::machine_of(world, setup).1 {
        let inverted = machine.inverted_axes();
        if !inverted.is_empty() {
            return Err(format!("{at}: the machine inverts axis {} - the job cannot state that frame", inverted.join(", ")));
        }
    }
    if let Some(def) = setup.and_then(|s| setup::def_of(world, s)) {
        if def.trunnion_pivot.is_some() || def.work_datum.is_some() || def.wcs_from_pivot.is_some() {
            return Err(format!("{at}: a trunnion setup - the job cannot state an indexed frame"));
        }
        if def.part_in_spindle.is_some() {
            return Err(format!("{at}: the part is in the spindle - a sim job holds mill work only"));
        }
    }
    if setup_wcs_flip::of_setup(world, setup).iter().any(|f| *f) {
        return Err(format!("{at}: a flipped work offset - the job cannot state that frame"));
    }
    let wcs = setup::wcs_entity(world, setup).and_then(|e| model::transform_of(world, &e));
    if wcs.is_some_and(|t| !setup_align::is_identity_rot(t.rot)) {
        return Err(format!("{at}: a rotated work offset - the job cannot state that frame"));
    }
    let (index, origin) = posting::wcs_context(world, setup);
    let work_offset = u8::try_from(index)
        .ok()
        .filter(|w| (1..=6).contains(w))
        .ok_or_else(|| format!("{at}: work offset {index} is past G59 - the job cannot carry it"))?;
    if !origin.iter().all(|v| v.is_finite()) {
        return Err(format!("{at}: the work offset origin is not a finite point"));
    }
    Ok(Frame { origin, work_offset })
}

/// The job states the setup's own stock. A setup that starts from material
/// cut earlier is refused: no read gives that body as an exact mesh.
pub(super) fn own_stock(world: &World, setup: Option<&str>) -> Result<(), String> {
    let Some(name) = setup else { return Ok(()) };
    let refuse = |from: &str| {
        format!("setup '{name}': its stock is what setup '{from}' leaves behind - a sim job cannot carry cut stock yet")
    };
    if setup_stock::effective(world, name) == Some(StockSource::FromPrevious) {
        return Err(refuse(&setup_stock::previous(world, name).unwrap_or_default()));
    }
    // The same hold with an own block still keeps the earlier cuts.
    let cut: Vec<Option<String>> = crate::active_program::active(world)
        .iter()
        .filter_map(|(_, e)| model::operation_of(world, e))
        .map(|op| setup::effective(world, op.setup.as_deref()))
        .collect();
    let mut current = name.to_owned();
    while let Some(previous) = setup_stock::previous(world, &current) {
        if !setup_stock::same_hold(world, &previous, &current) {
            break;
        }
        if cut.iter().any(|s| s.as_deref() == Some(previous.as_str())) {
            return Err(refuse(&previous));
        }
        current = previous;
    }
    Ok(())
}

/// The setup's operations of the program that would post, in program order.
pub(super) fn operations(world: &World, setup: Option<&str>, frame: &Frame) -> Result<Vec<JobOp>, String> {
    let program = posting::program_ops(world)?;
    let folders = pattern_folder::folders(world);
    let plan_frame = PlanFrame { origin: frame.origin, sign: [1.0; 3] };
    let mut ops = Vec::new();
    for (name, entity) in program {
        let op = model::operation_of(world, &entity).ok_or_else(|| format!("{name}: no operation"))?;
        if setup::effective(world, op.setup.as_deref()).as_deref() != setup {
            continue;
        }
        if folders.iter().any(|(_, p)| !p.suppressed && p.members.contains(&name)) {
            return Err(format!("{name}: it is in a posted pattern - the job cannot state the copies"));
        }
        if op.params.kind().info().family() != Family::Mill {
            return Err(format!("{name}: not a mill operation - a sim job holds mill work only"));
        }
        let path = model::toolpath_of(world, &entity).ok_or_else(|| format!("{name}: no toolpath"))?.path;
        let heights = operation::resolve_params(world, op.setup.as_deref(), Some(&op.src), &op.params)
            .map_err(|why| format!("{name}: cannot resolve its heights: {why}"))?;
        let clearance_z = heights.clearance;
        let retract_z = heights.retract.unwrap_or(heights.clearance);
        // The plan that a later read-back builds from the job: its refusals
        // (tilted or rotary moves, control compensation, probing, ...) are
        // the job's refusals.
        let facts = OpFacts {
            name: &name,
            tool_number: 1,
            clearance_z,
            retract_z,
            work_offset: Some(frame.work_offset),
        };
        plan_op(&path, &facts, &plan_frame).map_err(|e| format!("{name}: {e}"))?;
        ops.push(JobOp { name, tool: op.tool, clearance_z, retract_z, path });
    }
    if ops.is_empty() {
        return Err(format!("{}: no operations in the program", label(setup)));
    }
    Ok(ops)
}
