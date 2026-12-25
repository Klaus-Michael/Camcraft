//! The cutting-data seam (M13.2): the document's workpiece material,
//! the feeds-and-speeds suggestion an operation's page offers, and the
//! spindle-power estimate the machine check judges a program by.
//!
//! Provenance: the formulas and the table are `camcraft_tools::cutting`
//! (public handbook relations, our own numbers); this module only reads
//! an operation's own engagement numbers - stepdown, stepover, optimal
//! load - into them. Specced from ROADMAP M13.2.
//!
//! The honesty law is the unstated-limit law's: an estimate is claimed
//! only where every input is STATED - the material in force (the setup
//! stock's, else the document's: `stock_material::in_force`), the
//! tool's flute count, and an engagement the operation's numbers fix.
//! Where any is missing, nothing is claimed (and nothing is suggested);
//! a guess dressed as an estimate would be the silent wrong answer.

use flecs_ecs::core::WorldGet; // not in prelude (0.2.2)
use flecs_ecs::prelude::World;

use crate::machining2d::PocketStrategy;
use crate::model;
use crate::operation::OpParams;
use crate::schema::WorkMaterialDef;
use camcraft_tools::cutting::{self, MaterialRow};
use crate::tools::{Tool, ToolKind, ToolMaterial, WorkMaterial};

/// The document's stated workpiece material; `None` when unstated.
#[must_use]
pub fn material_of(world: &World) -> Option<WorkMaterial> {
    world.try_get::<&WorkMaterialDef>(|m| m.0).unwrap_or_default()
}

/// Write the singleton. For `SetWorkMaterial` and the project reader.
pub fn material_set(world: &World, m: Option<WorkMaterial>) {
    world.set(WorkMaterialDef(m));
}

/// The rotating milling cutters the table speaks for. Taps are not tabulated; drills (#897,
/// [`crate::cutting_hole::tabulated`]) and turning steels (#891, [`crate::cutting_turn::tabulated`]) have their own.
#[must_use]
pub fn tabulated(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::EndMill | ToolKind::BallNose | ToolKind::BullNose | ToolKind::Taper)
}

/// The operation's adaptive load (ae/D) where it rides one: the
/// constant-engagement ladders, whose radial width IS the load.
#[must_use]
pub fn adaptive_load(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Adaptive2D { optimal_load, .. } => Some(*optimal_load),
        OpParams::Pocket { strategy: PocketStrategy::Adaptive, optimal_load, .. }
        | OpParams::Pocket3D { strategy: PocketStrategy::Adaptive, optimal_load, .. }
        | OpParams::MultiAxisRough { strategy: PocketStrategy::Adaptive, optimal_load, .. } => {
            Some(*optimal_load)
        }
        _ => None,
    }
}

/// The engagement an operation's own numbers fix, (ap, ae) in mm, or
/// `None` where they fix none. Adaptive ladders bite `load x D`; the
/// other pocket ladders and the slot cut full width somewhere (a row or
/// ring with uncut material on both sides IS a slot - the worst case is
/// the honest one for a ceiling); a staged face bites its stepover.
#[must_use]
pub fn engagement(p: &OpParams, d: f64) -> Option<(f64, f64)> {
    if !(d.is_finite() && d > 0.0) {
        return None;
    }
    if let Some(load) = adaptive_load(p) {
        let ap = match p {
            OpParams::Adaptive2D { stepdown, .. }
            | OpParams::Pocket { stepdown, .. }
            | OpParams::Pocket3D { stepdown, .. }
            | OpParams::MultiAxisRough { stepdown, .. } => *stepdown,
            _ => return None,
        };
        return Some((ap, load * d));
    }
    match p {
        OpParams::Pocket { stepdown, .. }
        | OpParams::Offset2D { stepdown, .. }
        | OpParams::Slot { stepdown, .. }
        | OpParams::TrochoidalSlot { stepdown, .. }
        | OpParams::Pocket3D { stepdown, .. }
        | OpParams::MultiAxisRough { stepdown, .. } => Some((*stepdown, d)),
        OpParams::Face { stepdown: Some(ap), stepover, .. } => {
            Some((*ap, stepover.min(d)))
        }
        _ => None,
    }
}

/// A spindle-power estimate for one operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    pub kw: f64,
    /// Material removal rate, mm^3/min.
    pub mrr: f64,
    /// Specific cutting force at the operation's mean chip, N/mm^2.
    pub kc: f64,
}

/// The estimate: Pc = ae*ap*vf*kc/(60e6*eta), kc from the Kienzle law
/// at the mean chip of fz = vf/(n*z). `None` = not claimable (module
/// law): an untabulated tool, unstated flutes, no fixed engagement.
#[must_use]
pub fn power_of(p: &OpParams, tool: &Tool, m: WorkMaterial) -> Option<Power> {
    power_of_rpm(p, tool, m, tool.rpm)
}

/// [`power_of`] evaluated at a stated spindle speed `rpm` (#5172), so an
/// operation overriding `Tool::rpm` judges power at its actual speed.
#[must_use]
pub fn power_of_rpm(p: &OpParams, tool: &Tool, m: WorkMaterial, rpm: f64) -> Option<Power> {
    // #7211: one copy of the arithmetic, with a depth cap the machine
    // gate reads from the stock ahead (`crate::cutting_bite`).
    crate::cutting_bite::power_capped(p, tool, m, rpm, f64::INFINITY)
}

/// Cutting-data notes for an operation's spindle speed override (#5172):
/// checks the setup's mounted machine range, the tool's turning maximum,
/// and the setup's workholding rpm limit when `op.spindle_rpm` is set.
#[must_use]
pub fn spindle_override_notes(world: &World, op: &crate::schema::Operation, tool: &Tool) -> Vec<String> {
    let Some(rpm) = op.spindle_rpm else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    if let Some(hi) = tool.turning.and_then(|t| t.max_rpm)
        && rpm > hi
    {
        notes.push(format!(
            "operation spindle speed {rpm:.0} rpm is above tool {}'s maximum {hi:.0}",
            op.tool
        ));
    }
    if let Some(hold) = crate::setup_workholding::of(world, op.setup.as_deref())
        && (crate::cutting_turn::css_op(&op.params)
            || op.params.kind().info().family() == crate::operation::Family::Turn)
        && rpm > hold
    {
        notes.push(format!(
            "operation spindle speed {rpm:.0} rpm is above the setup's workholding maximum {hold:.0}"
        ));
    }
    if let (_, Some(m)) = crate::machine::of_setup(world, op.setup.as_deref()) {
        if let Some(hi) = m.spindle_max
            && rpm > hi
        {
            notes.push(format!(
                "operation spindle speed {rpm:.0} rpm is above {}'s maximum {hi:.0}",
                m.model
            ));
        }
        if let Some(lo) = m.spindle_min
            && rpm < lo
        {
            notes.push(format!(
                "operation spindle speed {rpm:.0} rpm is below {}'s minimum {lo:.0}",
                m.model
            ));
        }
    }
    notes
}

/// What the page offers: the table's numbers for the op's tool, the speed and feed they make.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub tool: String,
    pub material: WorkMaterial,
    pub tool_material: ToolMaterial,
    /// Cutting speed, m/min (the table window's middle).
    pub vc: f64,
    /// Feed per tooth the table states for this diameter, mm.
    pub fz: f64,
    /// The chip-thinning factor hex/fz the feed was raised by (optimal load).
    pub thinning: Option<f64>,
    /// Whole rpm, after the machine's stated spindle range.
    pub rpm: f64,
    /// Whole mm/min, after the machine's stated feed ceiling.
    pub feed: f64,
    /// Every clamp a stated machine limit applied, named.
    pub notes: Vec<String>,
    /// `Some` for a turning suggestion (#891): then `fz` is the feed
    /// per REV (mm/rev), `rpm` the speed at the working diameter and
    /// `feed` = fz x rpm, so the posted per-rev F is exactly `fz`.
    pub turning: Option<TurnPlan>,
    /// `Some` for a drill suggestion (#897, [`crate::cutting_hole`]).
    pub hole: Option<crate::cutting_hole::HolePlan>,
}

/// What a turning suggestion adds (#891, [`crate::cutting_turn`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnPlan {
    /// The working (swing) diameter the rpm was read at, mm.
    pub diameter: f64,
    /// The plunge feed, mm/min: half the feed per rev, at `rpm`.
    pub plunge_feed: f64,
    /// The tool's own max-rpm clamp, kept as the tool states it.
    pub max_rpm: Option<f64>,
}

/// Compute the suggestion for operation `name`, or say by name why the
/// table cannot speak for it.
pub fn suggest(world: &World, name: &str) -> Result<Suggestion, String> {
    let e = model::find_by_name(world, name).ok_or_else(|| format!("no operation named '{name}'"))?;
    let op = model::operation_of(world, &e).ok_or_else(|| format!("'{name}' is not an operation"))?;
    // #1110: a kind that mounts no library tool (a wire cut) has no tool
    // for the table to read - said so, not "tool  is not in the library".
    if !op.params.kind().info().mounts_tool() {
        return Err(format!(
            "a {} mounts no library tool - its cut is the machine's EDM condition, and the cutting-data table speaks for milling tools only",
            op.params.kind()
        ));
    }
    let tool = model::find_by_name(world, &op.tool)
        .and_then(|t| model::tool_of(world, &t))
        .ok_or_else(|| format!("tool {} is not in the library", op.tool))?;
    if tool.kind == ToolKind::Wire {
        return Err(format!(
            "the cutting-data table does not speak for a {} - a wire cut uses the machine's EDM condition",
            tool.kind
        ));
    }
    // #8143: the material in force on the operation's setup - its stock's, else the document's.
    let material = crate::stock_material::in_force(world, op.setup.as_deref())
        .ok_or("no workpiece material is stated - state it on the Stock page or the document")?;
    if crate::cutting_turn::css_op(&op.params) {
        return crate::cutting_turn::suggest(world, &op, &tool, material);
    }
    if crate::cutting_hole::tabulated(tool.kind) { return crate::cutting_hole::suggest(world, &op, &tool, material); }
    if !tabulated(tool.kind) {
        return Err(format!("the cutting-data table does not speak for a {}", tool.kind));
    }
    let tm = tool
        .tool_material
        .ok_or_else(|| format!("tool {} states no tool material (HSS or carbide)", op.tool))?;
    let z = tool.flutes.ok_or_else(|| format!("tool {} states no flute count", op.tool))?;
    let (machine, default) = crate::cutting_limits::judged_machine(world, op.setup.as_deref());
    let mut s = compute(&op.tool, &tool, z, tm, material, adaptive_load(&op.params), machine.as_ref())?;
    crate::cutting_limits::hold_to_driven_axes(&mut s, &op.params, machine.as_ref());
    if default {
        for n in &mut s.notes {
            *n = n.replace("the machine's", "the default machine's");
        }
        if !s.notes.is_empty() {
            s.notes.push("no machine is mounted on this setup: the post checks it against the default machine file".into());
        }
    }
    Ok(s)
}

/// The arithmetic, pure: n = Vc*1000/(pi*D), fz scaled by diameter and
/// raised by 1/sin(phi) under an optimal load, vf = fz*z*n - each
/// clamped to what a stated machine allows. Err names a tool diameter
/// that is not positive and finite before any arithmetic, or a speed
/// or feed that overflows to non-finite.
pub fn compute(
    tool_name: &str,
    tool: &Tool,
    z: u32,
    tm: ToolMaterial,
    material: WorkMaterial,
    load: Option<f64>,
    machine: Option<&crate::machine::Machine>,
) -> Result<Suggestion, String> {
    if !(tool.diameter.is_finite() && tool.diameter > 0.0) {
        return Err(format!(
            "tool {tool_name} has invalid diameter {} mm (must be positive and finite)",
            tool.diameter
        ));
    }
    let win = material.window(tm);
    let vc = 0.5 * (win.vc.0 + win.vc.1);
    // #3068: a V-bit cuts mostly near its tip, so on a router material
    // its chip load is the one of a cutter half its diameter. The metal
    // rows keep their reading at the full diameter.
    let d_chip = if material.router() && tool.kind == ToolKind::Taper { 0.5 * tool.diameter } else { tool.diameter };
    let fz = 0.5 * (win.fz10.0 + win.fz10.1) * material.chip_scale(d_chip);
    let thinning = load.map(cutting::thinning_factor).filter(|f| *f < 1.0);
    let fz_prog = fz / thinning.unwrap_or(1.0);
    let mut notes = Vec::new();
    // #6889: the stated limits read through the one mapping the UI uses.
    let lim = crate::cutting_limits::Limits::of(machine);
    let mut rpm = cutting::rpm_for(vc, tool.diameter).round();
    if !rpm.is_finite() {
        return Err(format!(
            "tool {tool_name} diameter {} mm gives a non-finite spindle speed",
            tool.diameter
        ));
    }
    if let Some(hi) = lim.max_rpm
        && rpm > hi
    {
        notes.push(format!("{rpm:.0} rpm held to the machine's {hi:.0}"));
        rpm = hi.floor();
    }
    if let Some(lo) = machine.and_then(|m| m.spindle_min)
        && rpm < lo
    {
        notes.push(format!("{rpm:.0} rpm raised to the machine's minimum {lo:.0}"));
        rpm = lo.ceil();
    }
    let mut feed = cutting::feed_for(fz_prog, z, rpm).round();
    if !feed.is_finite() {
        return Err(format!(
            "tool {tool_name} diameter {} mm gives a non-finite feed rate",
            tool.diameter
        ));
    }
    if let Some(ceil) = lim.max_feed
        && feed > ceil
    {
        notes.push(format!("{feed:.0} mm/min held to the machine's {ceil:.0}"));
        feed = ceil.floor();
    }
    Ok(Suggestion { tool: tool_name.to_owned(), material, tool_material: tm, vc, fz, thinning, rpm, feed, notes, turning: None, hole: None })
}

/// The row a material reads (re-exported for the pages' readouts).
#[must_use]
pub fn row(m: WorkMaterial) -> &'static MaterialRow {
    m.row()
}

/// An operation's cutting feed, mm/min (every kind states one).
#[must_use]
pub fn feed_of(p: &OpParams) -> Option<f64> {
    let mut q = p.clone();
    feed_mut(&mut q).map(|f| *f)
}

/// The cutting feed field of the milling kinds the table can suggest
/// for; `None` for the rest (turning feeds are per revolution of the
/// WORK, which no milling table speaks for).
pub fn feed_mut(p: &mut OpParams) -> Option<&mut f64> {
    match p {
        OpParams::Face { feed, .. }
        | OpParams::Contour { feed, .. }
        | OpParams::Pocket { feed, .. }
        | OpParams::Adaptive2D { feed, .. }
        | OpParams::Offset2D { feed, .. }
        | OpParams::VCarve { feed, .. }
        | OpParams::Engrave { feed, .. }
        | OpParams::Chamfer2D { feed, .. }
        | OpParams::Circular { feed, .. }
        | OpParams::Slot { feed, .. }
        | OpParams::TrochoidalSlot { feed, .. }
        | OpParams::Trace { feed, .. }
        | OpParams::Pocket3D { feed, .. }
        | OpParams::Finish3D { feed, .. }
        | OpParams::Deburr { feed, .. } | OpParams::MultiAxisDeburr { feed, .. }
        | OpParams::Contour5D { feed, .. }
        | OpParams::Parallel5D { feed, .. }
        | OpParams::Swarf { feed, .. }
        | OpParams::AdvancedSwarf { feed, .. }
        | OpParams::RotaryContour { feed, .. }
        | OpParams::RotaryParallel { feed, .. }
        | OpParams::RotaryOffset { feed, .. }
        | OpParams::MultiAxisRough { feed, .. }
        | OpParams::Flow5D { feed, .. }
        | OpParams::MultiAxisContour { feed, .. }
        // The flow passes feed along their lines (#2826).
        | OpParams::RotaryFlow { feed, .. }
        | OpParams::RotaryGuided { feed, .. }
        | OpParams::Bore { feed, .. }
        | OpParams::Thread { feed, .. } => Some(feed),
        _ => None,
    }
}

#[cfg(test)]
#[path = "cutting_tests.rs"]
mod tests;
