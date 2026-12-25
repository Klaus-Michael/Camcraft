//! #6878: the spindle hold rides the `ChangeTool` edit command. A tool
//! edit that states a speed above the mounted machine's spindle maximum
//! lands at that maximum, and the note says so - so the GUI and the MCP
//! `edit_tool` store the same speed for the same input on the same
//! machine, and a held speed is never silent. #7569: the cap runs before
//! the command is judged, so the gates, the rows in force and the digest
//! all read the speed that lands; and an edit that pushes an operation's
//! chip load over the material's stated upper limit is refused by name.
//! Provenance: our own rule; a machine states its spindle maximum in its
//! machine file, and the chip-load limits are the cutting table's - the
//! same table our own suggestion reads (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::{ChangeTool, CommandError};
use crate::tools::Tool;

impl ChangeTool {
    /// #6878: hold the stated speed to the mounted machine's spindle
    /// maximum. `ChangeTool::new` calls this before it judges, so every
    /// user edit path stores the held speed, and the whole command - its
    /// gates, its rows and its digest - reads the speed that lands. The
    /// speed stays as stated when no machine or maximum is mounted, the
    /// value is inside the maximum, or the maximum holds no usable
    /// speed; the machine check still holds such a post. Returns the tool
    /// as it lands and, when the cap fired, the hold's note.
    ///
    /// #8143: an operation runs the row of its setup's material, so each
    /// row in force - on the active setup, and on the setup of every
    /// operation of this tool - is held to that setup's machine too. A row
    /// that is in force nowhere stays as stated.
    ///
    /// #7569: before the cap lands, every operation whose speed the hold
    /// moves is checked: a chip load over the material's stated upper
    /// limit refuses the edit, and the tool stays as it was - the post
    /// stays refused by the machine check.
    pub(super) fn cap(world: &World, name: &str, next: Tool) -> Result<(Tool, Option<String>), CommandError> {
        let mut held = next.clone();
        let mut notes = Vec::new();
        if let Some(top) = held_speed(crate::machine::of(world).1.as_ref(), next.rpm) {
            held.rpm = top;
            notes.push(format!("spindle speed {:.0} rpm held to the machine's maximum {top:.0}", next.rpm));
        }
        // The stored `Unknown` row follows the running numbers first (#2015, the judge's own
        // step): a held row must not read as an edit of the table that stops it.
        if let Some(prev) = crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e)) {
            crate::cutting_rows::follow_running(&prev, &mut held, crate::cutting::material_of(world));
        }
        for setup in setups_of(world, name) {
            let machine = crate::machine::of_setup(world, setup.as_deref()).1;
            let material = crate::stock_material::in_force(world, setup.as_deref());
            let key = crate::cutting_rows::row_in(&held, material).and_then(|r| r.material);
            // A derived `Unknown` row is not stored: it follows the tool's own speed, held above.
            let Some(row) = held.cutting.iter_mut().find(|r| r.material == key && !r.is_recipe()) else { continue };
            if let Some(top) = held_speed(machine.as_ref(), row.rpm) {
                notes.push(format!(
                    "spindle speed {:.0} rpm of the {} row held to the machine's maximum {top:.0}",
                    row.rpm,
                    camcraft_tools::cutting_rows::material_label(row.material)
                ));
                row.rpm = top;
            }
        }
        if notes.is_empty() {
            return Ok((next, None));
        }
        if let Some(why) = Self::chip_load_refusal(world, name, &next, &held) {
            return Err(why);
        }
        Ok((held, Some(notes.join("; "))))
    }

    /// #7569: the first operation whose chip load at the held speed passes
    /// the material's stated upper limit - the fz10 window maximum times
    /// the diameter's chip scale, the table's own reading. An operation
    /// with its own spindle speed states its own pair and is skipped, and
    /// so is one whose row the hold did not move (#8143). A
    /// speed the table cannot judge (no stated material, tool material or
    /// flutes, or no readable feed) is skipped: the refusal is for the
    /// pair the edit lands, not for data the tool does not state.
    fn chip_load_refusal(world: &World, name: &str, tool: &Tool, held: &Tool) -> Option<CommandError> {
        let tool_material = tool.tool_material?;
        let flutes = tool.flutes?;
        if flutes == 0 {
            return None;
        }
        let named = crate::model::named_entities(world);
        for (op_name, e) in &named {
            let Some(op) = crate::model::operation_of(world, e) else { continue };
            if op.tool != name || op.spindle_rpm.is_some() {
                continue;
            }
            // #8143: each operation is judged at the speed of its own row, on the material in force on its setup.
            let top = crate::cutting_rows::rpm_in(world, op.setup.as_deref(), held);
            if top >= crate::cutting_rows::rpm_in(world, op.setup.as_deref(), tool) {
                continue;
            }
            let Some(material) = crate::stock_material::in_force(world, op.setup.as_deref()) else { continue };
            // #3068's reading: a V-bit on a router material cuts near its tip.
            let d = if material.router() && tool.kind == crate::tools::ToolKind::Taper {
                0.5 * tool.diameter
            } else {
                tool.diameter
            };
            if !(d.is_finite() && d > 0.0) {
                continue;
            }
            let upper = material.window(tool_material).fz10.1 * material.chip_scale(d);
            let Some(feed) = crate::cutting::feed_of(&op.params) else { continue };
            if !(feed.is_finite() && feed > 0.0) {
                continue;
            }
            let fz = feed / (top * f64::from(flutes));
            if fz > upper + 1e-9 {
                return Some(CommandError::Invalid(format!(
                    "tool '{name}': {op_name} runs {feed:.0} at the held {top:.0} rpm. \
                     The chip load is {fz:.4} mm/tooth, over the material's stated {upper:.4}. \
                     State a lower speed, or lower the feed."
                )));
            }
        }
        None
    }

    /// #7569: the final edit lands on the tool as it is. The execution arms
    /// compare before the history entry: a held edit that changes nothing
    /// shows its note without an undo step and clears no redo.
    #[must_use]
    pub fn unchanged(&self) -> bool {
        self.prev == self.next
    }

    /// #6878: the hold line of this edit, for the status line and the MCP
    /// reply, when the speed was held.
    #[must_use]
    pub fn hold_note(&self) -> Option<String> {
        self.hold.clone()
    }
}

/// The speed that `rpm` is held to: the whole speed at or under the stated
/// maximum of `machine`. `None` where there is nothing to hold: no machine or
/// maximum, a speed inside it, or a maximum below 1 rpm (no usable speed).
fn held_speed(machine: Option<&crate::machine::Machine>, rpm: f64) -> Option<f64> {
    let hi = machine?.spindle_max.filter(|hi| hi.is_finite() && *hi > 0.0)?;
    (rpm.is_finite() && rpm > hi).then(|| hi.floor()).filter(|top| *top > 0.0)
}

/// The setups whose rows an edit of the tool `name` can post on: the active
/// one, and the setup of each operation that names the tool.
fn setups_of(world: &World, name: &str) -> Vec<Option<String>> {
    let mut out = vec![crate::setup::active(world)];
    for (_, e) in crate::model::named_entities(world) {
        if let Some(op) = crate::model::operation_of(world, &e)
            && op.tool == name
            && !out.contains(&op.setup)
        {
            out.push(op.setup);
        }
    }
    out
}
