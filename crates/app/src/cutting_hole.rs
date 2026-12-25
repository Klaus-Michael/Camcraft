//! Drill cutting data (#897): the suggestion for a Drill operation whose
//! tool is a twist drill, a spot drill or a center drill - a spindle speed
//! from the cutting speed at the tool's diameter and a feed from the feed
//! per REVOLUTION at the diameter that bears the chip.
//!
//! Provenance: the arithmetic is `camcraft_tools::drill_data` (handbook
//! drilling relations, our own conservative numbers); this module reads a
//! tool and the machine's stated limits into it.
//!
//! The honesty law is the cutting seam's: nothing is suggested where an
//! input is unstated (the document's material, the tool's edge material),
//! and a tool the table cannot speak for is named.

use flecs_ecs::prelude::World;

use crate::cutting::Suggestion;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind, ToolMaterial, WorkMaterial};
use camcraft_tools::drill_data;

/// What a drill suggestion adds (#897): then `fz` is the feed per REV
/// (mm/rev), `rpm` the speed at the tool's diameter and `feed` = fz x rpm,
/// and the plunge feed a hole cycle sends is the same number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HolePlan {
    /// The diameter the feed per rev was read at, mm.
    pub diameter: f64,
    /// The plunge feed, mm/min.
    pub plunge_feed: f64,
}

/// The hole-making tools the drill table speaks for.
#[must_use]
pub fn tabulated(kind: ToolKind) -> bool {
    matches!(kind, ToolKind::Drill | ToolKind::SpotDrill | ToolKind::CenterDrill)
}

/// The diameter whose chip the feed per revolution is read at: the tool's
/// own, but a center drill's PILOT - the weak part - not its body.
#[must_use]
pub fn feed_diameter(tool: &Tool) -> f64 {
    if tool.kind == ToolKind::CenterDrill { tool.tip_diameter } else { tool.diameter }
}

/// The two feed fields of a Drill operation: the cutting feed and the
/// plunge feed the cycles send. `None` for every other kind.
pub fn hole_feeds_mut(p: &mut OpParams) -> Option<(&mut f64, &mut f64)> {
    match p {
        OpParams::Drill { feed, plunge_feed, .. } => Some((feed, plunge_feed)),
        _ => None,
    }
}

/// The feed that a Drill operation posts, read by reference (the Feeds page asks it every frame):
/// each cycle feeds down at the plunge feed (`camcraft_motion::drilling`); no cycle reads `feed` (#8143).
#[must_use]
pub fn hole_feed(p: &OpParams) -> Option<f64> {
    match p {
        OpParams::Drill { plunge_feed, .. } => Some(*plunge_feed),
        _ => None,
    }
}

/// The suggestion for a Drill operation, or the named reason it cannot be
/// made.
pub fn suggest(
    world: &World,
    op: &crate::schema::Operation,
    tool: &Tool,
    material: WorkMaterial,
) -> Result<Suggestion, String> {
    if !matches!(op.params, OpParams::Drill { .. }) {
        return Err(format!(
            "the drill table speaks for a Drill operation; a {} operation with a {} has no drill feed to suggest",
            op.params.kind(),
            tool.kind
        ));
    }
    let tm = tool
        .tool_material
        .ok_or_else(|| format!("tool {} states no tool material (HSS or carbide)", op.tool))?;
    let (machine, default) = crate::cutting_limits::judged_machine(world, op.setup.as_deref());
    let mut s = compute(&op.tool, tool, tm, material, machine.as_ref())?;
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

/// The arithmetic, pure: Vc is the window's middle, n = Vc*1000/(pi*D) at
/// the tool's diameter held to a stated machine's spindle range, and the
/// feed is f * n with f the table's feed per revolution at the feed
/// diameter (a spot drill takes [`drill_data::SPOT_FEED_SHARE`] of it),
/// held to a stated feed ceiling of the machine's Z axis (a drill feeds along Z). The plunge feed is the same number: a
/// hole cycle feeds in at the cutting feed.
pub fn compute(
    tool_name: &str,
    tool: &Tool,
    tm: ToolMaterial,
    material: WorkMaterial,
    machine: Option<&crate::machine::Machine>,
) -> Result<Suggestion, String> {
    if !tabulated(tool.kind) {
        return Err(format!("the cutting-data table does not speak for a {}", tool.kind));
    }
    let d = tool.diameter;
    if !(d.is_finite() && d > 0.0) {
        return Err(format!("tool {tool_name} has invalid diameter {d} mm (must be positive and finite)"));
    }
    let fd = feed_diameter(tool);
    let mut frev = drill_data::feed_per_rev(material, tm, fd)
        .ok_or_else(|| format!("tool {tool_name} has no usable diameter {fd} mm to read a feed at"))?;
    if tool.kind == ToolKind::SpotDrill {
        frev *= drill_data::SPOT_FEED_SHARE;
    }
    let win = drill_data::vc_window(material, tm);
    let vc = 0.5 * (win.0 + win.1);
    let mut notes = Vec::new();
    let mut rpm = camcraft_tools::cutting::rpm_for(vc, d).round();
    if !rpm.is_finite() || rpm < 1.0 {
        return Err(format!("tool {tool_name} diameter {d} mm gives no usable spindle speed"));
    }
    if let Some(m) = machine {
        if let Some(hi) = m.spindle_max
            && rpm > hi
        {
            notes.push(format!("{rpm:.0} rpm held to the machine's {hi:.0}"));
            rpm = hi.floor();
        }
        if let Some(lo) = m.spindle_min
            && rpm < lo
        {
            notes.push(format!("{rpm:.0} rpm raised to the machine's minimum {lo:.0}"));
            rpm = lo.ceil();
        }
    }
    if !(rpm.is_finite() && rpm >= 1.0) {
        return Err(format!("the machine's limits leave no spindle speed ({rpm})"));
    }
    let mut feed = (frev * rpm).round();
    if !feed.is_finite() || feed < 1.0 {
        return Err(format!("tool {tool_name} gives no usable feed ({feed} mm/min)"));
    }
    if let Some(ceil) = machine.and_then(|m| m.feed_ceiling([0.0, 0.0, 1.0]))
        && feed > ceil
    {
        notes.push(format!("{feed:.0} mm/min held to the machine's {ceil:.0}"));
        feed = ceil.floor();
    }
    Ok(Suggestion {
        tool: tool_name.to_owned(),
        material,
        tool_material: tm,
        vc,
        fz: frev,
        thinning: None,
        rpm,
        feed,
        notes,
        turning: None,
        hole: Some(HolePlan { diameter: fd, plunge_feed: feed }),
    })
}
