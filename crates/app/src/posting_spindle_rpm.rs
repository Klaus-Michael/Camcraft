//! The spindle speed that a program commands for one operation, with the
//! per-operation override of #5172. Source: RS-274 / ISO 6983 S, G96 and
//! G97 words; own design note.

/// Whether `kind` turns a spindle that an operation can override (#5172).
#[must_use]
pub const fn spins_spindle(kind: crate::tools::ToolKind) -> bool {
    !matches!(
        kind,
        crate::tools::ToolKind::Probe
            | crate::tools::ToolKind::Torch
            | crate::tools::ToolKind::Electrode
            | crate::tools::ToolKind::Waterjet
            | crate::tools::ToolKind::Laser
            | crate::tools::ToolKind::Wire
    )
}

/// The spindle speed a program commands for `tool`, rpm (#565): a touch
/// probe is never spun (0 - its catalog `rpm` is never posted, and the
/// posts start no spindle for it, #523); every cutter runs its own. The
/// one answer the post and the machine's spindle-range check both read.
#[must_use]
pub fn posted_rpm(tool: &crate::tools::Tool) -> f64 {
    // A torch or wire states rpm 0 by law (#670, #2011): no spindle word, like a probe.
    if matches!(tool.kind, crate::tools::ToolKind::Probe | crate::tools::ToolKind::Torch | crate::tools::ToolKind::Wire) { 0.0 } else { tool.rpm }
}

/// The spindle speed a program commands for `op` with `tool`, rpm (#5172):
/// takes `op.spindle_rpm` when set (on a tool that turns a spindle), else
/// the tool's rpm ([`posted_rpm`] for a spindle tool).
#[must_use]
pub fn posted_rpm_for(op: &crate::schema::Operation, tool: &crate::tools::Tool) -> f64 {
    if !spins_spindle(tool.kind) {
        0.0
    } else {
        op.spindle_rpm.unwrap_or(tool.rpm)
    }
}

/// #8143: the spindle speed a program commands for `op` with `tool` in
/// `world`: the operation's own speed, else the speed of the tool's row for
/// the material in force on the operation's setup (`cutting_rows::rpm_in`).
/// Every consumer of the S word reads this one answer.
#[must_use]
pub fn posted_rpm_in(world: &flecs_ecs::prelude::World, op: &crate::schema::Operation, tool: &crate::tools::Tool) -> f64 {
    if !spins_spindle(tool.kind) {
        0.0
    } else {
        op.spindle_rpm.unwrap_or_else(|| crate::cutting_rows::rpm_in(world, op.setup.as_deref(), tool))
    }
}

/// True when `op` with `tool` posts constant RPM (`G97`) rather than
/// constant surface speed (`G96`): an explicit `op.spindle_rpm` override
/// always runs constant RPM (#5172).
#[must_use]
pub fn is_g97(op: &crate::schema::Operation, tool: &crate::tools::Tool) -> bool {
    op.spindle_rpm.is_some() || crate::cutting_turn::css_of(&op.params, tool).is_none()
}

/// Why an operation whose feed is tied to the tool's spindle speed takes
/// no override of its own (#5172). The tool's name follows it.
pub const SYNCED_FEED_REFUSAL: &str = "a tapping cycle feeds at the tool's pitch x rpm, so the operation \
     cannot carry its own spindle speed - set the speed on tool";

/// True when the feed that `params` generates with a tool of `tool_kind`
/// is computed from the tool's spindle speed (#5172): a tapping cycle
/// feeds at the tool's pitch x rpm (`motion::drilling`), fixed in the
/// toolpath at generate. Such an operation takes no spindle override, or
/// the posted S word would not match the posted feed. `None` is a tool
/// that is not known: only a stated tapping cycle answers true then.
/// The lead of a turned thread is posted per revolution, and a thread
/// mill's feed is a stated number, so neither is of this class.
#[must_use]
pub fn feed_depends_on_spindle(params: &crate::operation::OpParams, tool_kind: Option<crate::tools::ToolKind>) -> bool {
    use crate::drilling::CycleChoice;
    match params {
        crate::operation::OpParams::Drill { cycle, .. } => match cycle {
            CycleChoice::Tap | CycleChoice::FloatingTap | CycleChoice::ChipBreakTap => true,
            CycleChoice::Auto => tool_kind == Some(crate::tools::ToolKind::Tap),
            _ => false,
        },
        _ => false,
    }
}

/// The post clause (#5172): one blocking line for each program operation
/// that carries a spindle override while its feed is tied to the tool's
/// spindle speed. The commands and the project load refuse such an
/// operation; this stops a document that got one another way (a tool
/// changed to a tap under an overridden operation).
#[must_use]
pub fn synced_feed_problems(world: &flecs_ecs::prelude::World) -> Vec<String> {
    // The program's members as they stand (suppressed ones are not posted):
    // the clause does not wait for a generated or a fresh toolpath.
    crate::active_program::membership(world)
        .active
        .iter()
        .filter_map(|(name, e)| {
            let op = crate::model::operation_of(world, e)?;
            let rpm = op.spindle_rpm?;
            let kind = crate::model::find_by_name(world, &op.tool).and_then(|t| crate::model::tool_of(world, &t)).map(|t| t.kind);
            feed_depends_on_spindle(&op.params, kind)
                .then(|| format!("{name}: carries the operation spindle speed {rpm:.0} rpm, but {SYNCED_FEED_REFUSAL} {}", op.tool))
        })
        .collect()
}
