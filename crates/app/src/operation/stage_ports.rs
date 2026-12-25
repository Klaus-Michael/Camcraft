//! The ports of the 2D Pocket's operation graph (#7534): for each node,
//! the values that go in and come out, each as one row `label: value`.
//! The label is the short name a machinist reads in the Properties panel
//! ("Stepover", "Top Z", "Feed"); the node at the other end and the
//! technical detail go in [`Port::tip`], the hover text (the maintainer's
//! order "we need to make better / shorter labels for stuff").
//!
//! A row that the stage reads from the operation itself has no wire. When
//! the Properties panel edits that value for this operation now, the row
//! names its [`Param`] and the pane can edit it (through the panel's
//! command, see [`super::stage_edit`]).
//!
//! Values come, in this order, from the operation's stored parameters
//! ([`super::stage_values`]), from a [`StageReading`] for a stage output,
//! and else they read "not available" (the kernel stage outputs are owed
//! to #7536). No value is made up, and nothing here runs a stage.
//!
//! The stages follow the chain in `docs/design/path-kernel-k0-rev3.md`
//! section 2.1 (passes, order, load check, depth cuts, links, entry/exit).
//! Provenance: our own design, specced from issue #7534 and the
//! maintainer's orders on it; no vendor material.

use flecs_ecs::prelude::World;

use super::stage_edit::Param;
use super::stage_trace::StageReading;
use super::stage_values::{boundary, height, len, link_name, num_to, strategy_name, tool};
use crate::schema::Operation;

/// The value of a port that no source can read yet.
pub const NOT_AVAILABLE: &str = "not available";

/// The peer of a port that the stage reads from the operation's own
/// parameters (no wire).
pub const OPERATION: &str = "operation";

/// The peer of the last stage's output: the toolpath (not a node).
pub const TOOLPATH: &str = "toolpath";

/// The node titles of the 2D Pocket graph (plain words; the decision file
/// `docs/decisions/7534-op-graph-edit.md` has the old names).
pub const BOUNDARY: &str = "Boundary";
pub const HEIGHTS: &str = "Heights";
pub const PASSES: &str = "Passes";
pub const CUT_ORDER: &str = "Cut order";
pub const TOOL_LOAD: &str = "Tool load";
pub const DEPTH_CUTS: &str = "Depth cuts";
pub const LINKING: &str = "Linking";
pub const ENTRY_EXIT: &str = "Entry and exit";

/// The direction of a port.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDir {
    In,
    Out,
}

/// One row of a node: a port and its value. `peer` is the node at the
/// other end (or [`OPERATION`] / [`TOOLPATH`]); `wired` says that a wire
/// of the trace joins the two. `name` is the short label; `detail` is the
/// technical note of the hover text. `param` names the value when the pane
/// can edit it now (the panel edits it for this operation as it stands).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub dir: PortDir,
    pub peer: &'static str,
    pub name: &'static str,
    pub wired: bool,
    pub value: String,
    pub detail: String,
    pub param: Option<Param>,
}

impl Port {
    /// The short label ("Stepover", "Passes").
    #[must_use]
    pub fn label(&self) -> &'static str {
        self.name
    }

    /// The row a node shows: `label: value` (an empty value reads "not
    /// available").
    #[must_use]
    pub fn line(&self) -> String {
        let v = self.value.trim();
        format!("{}: {}", self.name, if v.is_empty() { NOT_AVAILABLE } else { v })
    }

    /// The hover text: where the value comes from or goes to, then the
    /// technical detail.
    #[must_use]
    pub fn tip(&self) -> String {
        let from = match (self.dir, self.peer) {
            (PortDir::In, OPERATION) if self.param.is_some() => "Set on this operation. Edit it here or in Properties.".to_owned(),
            (PortDir::In, OPERATION) => "Set on this operation, in Properties.".to_owned(),
            (PortDir::In, peer) => format!("Comes from {peer}."),
            (PortDir::Out, TOOLPATH) => "Goes to the toolpath.".to_owned(),
            (PortDir::Out, peer) => format!("Goes to {peer}."),
        };
        if self.detail.is_empty() { from } else { format!("{from}\n{}", self.detail) }
    }
}

/// A parameter row: editable when `param` is `Some`.
fn param(name: &'static str, value: String, detail: impl Into<String>, edit: Option<Param>) -> Port {
    Port { dir: PortDir::In, peer: OPERATION, name, wired: false, value, detail: detail.into(), param: edit }
}

fn wire_in(peer: &'static str, name: &'static str, value: String, detail: &str) -> Port {
    Port { dir: PortDir::In, peer, name, wired: true, value, detail: detail.to_owned(), param: None }
}

fn wire_out(peer: &'static str, name: &'static str, value: String, detail: &str) -> Port {
    Port { dir: PortDir::Out, peer, name, wired: peer != TOOLPATH, value, detail: detail.to_owned(), param: None }
}

/// The text of a reading, or "not available" when it is empty.
fn or_na(s: Option<&str>) -> String {
    match s.map(str::trim) {
        Some(v) if !v.is_empty() => v.to_owned(),
        _ => NOT_AVAILABLE.to_owned(),
    }
}

/// What a stage hands on: its reading's output, else "not available".
fn out_of(readings: &dyn Fn(&str) -> Option<StageReading>, stage: &str) -> String {
    or_na(readings(stage).as_ref().map(|r| r.output.as_str()))
}

/// What a stage takes from `source`: the source's output, else the
/// stage's own reading of its input, else "not available".
fn in_of(readings: &dyn Fn(&str) -> Option<StageReading>, source: &str, stage: &str) -> String {
    let up = out_of(readings, source);
    if up != NOT_AVAILABLE {
        return up;
    }
    or_na(readings(stage).as_ref().map(|r| r.input.as_str()))
}

/// `on` gives `Some(p)`: the row is editable only where the panel shows it.
fn when(on: bool, p: Param) -> Option<Param> {
    on.then_some(p)
}

/// The ports of the 2D Pocket node `node`, in row order (In rows first).
/// `readings` answers for a stage by its node name (`None` = no reading).
/// An operation that is no 2D Pocket, or an unknown node, has no ports.
#[must_use]
pub fn pocket_ports(world: &World, op: &Operation, node: &str, readings: &dyn Fn(&str) -> Option<StageReading>) -> Vec<Port> {
    let super::OpParams::Pocket {
        floor_stock,
        stepover,
        stock_to_leave,
        clearance_z,
        retract_z,
        top_z,
        bottom_z,
        stepdown,
        feed,
        plunge_feed,
        climb,
        strategy,
        entry,
        helix_radius,
        links,
        optimal_load,
        pass_start,
        ..
    } = &op.params
    else {
        return Vec::new();
    };
    let unit = crate::units::of(world);
    let u = unit.suffix();
    let f = unit.feed_suffix();
    let mm = |v: f64| format!("{} {u}", len(v, unit));
    let z = |h: &super::Height| format!("{} {u}", height(h, unit));
    let range = format!("{} to {}", z(top_z), z(bottom_z));
    let retract = retract_z.as_ref().map_or_else(|| "off".to_owned(), z);
    let safe = format!("clearance {}, retract {retract}", z(clearance_z));
    let by_load = strategy.steps_by_load();
    let tool_row = || param("Tool", tool(world, op, unit), "The cutter of this operation.", None);
    match node {
        BOUNDARY => vec![
            wire_out(PASSES, "Boundary", boundary(&op.src), "The area that the pocket clears."),
            // The loops (count, closed, length) are the region stage's
            // output: owed to #7536, never guessed here.
            wire_out(PASSES, "Outlines", NOT_AVAILABLE.to_owned(), "The closed loops of the boundary (count and length)."),
        ],
        HEIGHTS => vec![
            param("Top Z", z(top_z), "Where the first cut level starts.", Some(Param::TopZ)),
            param("Bottom Z", z(bottom_z), "The floor: the last cut level.", Some(Param::BottomZ)),
            param("Clearance Z", z(clearance_z), "The safe height for moves between areas.", Some(Param::ClearanceZ)),
            param(
                "Retract Z",
                retract.clone(),
                "The lower hop height between passes. Turn it on or off in Properties (Heights tab).",
                when(retract_z.is_some(), Param::RetractZ),
            ),
            wire_out(DEPTH_CUTS, "Depth range", range.clone(), "From Top Z down to Bottom Z."),
            wire_out(ENTRY_EXIT, "Safe heights", safe.clone(), "Clearance Z and Retract Z."),
        ],
        PASSES => vec![
            wire_in(BOUNDARY, "Boundary", boundary(&op.src), "The area that the pocket clears."),
            wire_in(BOUNDARY, "Outlines", NOT_AVAILABLE.to_owned(), "The closed loops of the boundary (count and length)."),
            tool_row(),
            param("Strategy", strategy_name(*strategy).to_owned(), "The pass pattern. Change it in Properties (Passes tab).", None),
            param(
                "Stepover",
                mm(*stepover),
                if by_load { "Not used: with this strategy, Optimal load sets the step." } else { "The distance between two passes side by side." },
                when(!by_load, Param::Stepover),
            ),
            param("Stock to leave", mm(*stock_to_leave), "Material left on the walls.", Some(Param::StockToLeave)),
            param("Floor stock", mm(*floor_stock), "Material left on the floor.", Some(Param::FloorStock)),
            param("Pass starts at", pass_start.label().to_owned(), "Where the rings start: Auto, Inside or Outside.", Some(Param::PassStart)),
            wire_out(CUT_ORDER, "Passes", out_of(readings, PASSES), "The passes of one level, before ordering."),
        ],
        CUT_ORDER => vec![
            wire_in(PASSES, "Passes", in_of(readings, PASSES, CUT_ORDER), "The passes of one level, before ordering."),
            param(
                "Climb milling",
                if *climb { "on" } else { "off" }.to_owned(),
                "On: climb milling. Off: conventional milling.",
                Some(Param::Climb),
            ),
            wire_out(TOOL_LOAD, "Ordered passes", out_of(readings, CUT_ORDER), "The passes in cut order, with their start points."),
        ],
        TOOL_LOAD => vec![
            wire_in(CUT_ORDER, "Ordered passes", in_of(readings, CUT_ORDER, TOOL_LOAD), "The passes in cut order, with their start points."),
            param(
                "Optimal load",
                format!("{} %", num_to(*optimal_load * 100.0, 2)),
                format!(
                    "The width of cut as a percent of the tool diameter (ae/D {}), about {}° of cutter contact.{}",
                    num_to(*optimal_load, 3),
                    num_to(crate::load::degrees_of_load(*optimal_load), 1),
                    if by_load { "" } else { " Not used: with this strategy, Stepover sets the step." }
                ),
                when(by_load, Param::OptimalLoad),
            ),
            tool_row(),
            wire_out(DEPTH_CUTS, "Checked passes", out_of(readings, TOOL_LOAD), "The passes after the tool load check."),
        ],
        DEPTH_CUTS => vec![
            wire_in(TOOL_LOAD, "Checked passes", in_of(readings, TOOL_LOAD, DEPTH_CUTS), "The passes after the tool load check."),
            wire_in(HEIGHTS, "Depth range", range, "From Top Z down to Bottom Z."),
            param("Stepdown", mm(*stepdown), "The depth of one cut level.", Some(Param::Stepdown)),
            param("Feed", format!("{} {f}", len(*feed, unit)), "The cutting feed rate.", Some(Param::Feed)),
            param("Plunge feed", format!("{} {f}", len(*plunge_feed, unit)), "The feed rate down into the material.", Some(Param::PlungeFeed)),
            wire_out(LINKING, "Cuts", out_of(readings, DEPTH_CUTS), "The passes at each cut level."),
        ],
        LINKING => vec![
            wire_in(DEPTH_CUTS, "Cuts", in_of(readings, DEPTH_CUTS, LINKING), "The passes at each cut level."),
            param("Between levels", link_name(links.level).to_owned(), "How the tool moves to the next level. Change it in Properties.", None),
            param("Between passes", link_name(links.pass).to_owned(), "How the tool moves to the next pass. Change it in Properties.", None),
            param(
                "Max stay-down",
                if links.max_stay_down > 0.0 { mm(links.max_stay_down) } else { "no limit".to_owned() },
                "The longest move that stays down in the material. Change it in Properties.",
                None,
            ),
            wire_out(ENTRY_EXIT, "Linked cuts", out_of(readings, LINKING), "The cuts with the moves between them."),
        ],
        ENTRY_EXIT => {
            let a = &links.approach;
            let arc_on = *entry != crate::machining3d::Entry3D::Arc && a.arc_xy;
            let arc_note = "Turn on the horizontal arc entry in Properties (Lead in / Lead out tab). 0 is Auto.";
            vec![
                wire_in(LINKING, "Linked cuts", in_of(readings, LINKING, ENTRY_EXIT), "The cuts with the moves between them."),
                wire_in(HEIGHTS, "Safe heights", safe, "Clearance Z and Retract Z."),
                param("Entry type", format!("{entry:?}"), "How the tool first reaches the cut depth.", Some(Param::Entry)),
                param(
                    "Helix radius",
                    mm(*helix_radius),
                    "The radius of a helix entry. Used only with the Helix entry type.",
                    when(*entry == crate::machining3d::Entry3D::Helix, Param::HelixRadius),
                ),
                param(
                    "Arc radius",
                    if !arc_on { "off".to_owned() } else if a.arc_radius == 0.0 { "Auto (tool diameter)".to_owned() } else { mm(a.arc_radius) },
                    arc_note,
                    when(arc_on, Param::ArcRadius),
                ),
                param(
                    "Arc sweep",
                    if !arc_on { "off".to_owned() } else if a.arc_sweep == 0.0 { "Auto (90°)".to_owned() } else { format!("{}°", num_to(a.arc_sweep, 3)) },
                    arc_note,
                    when(arc_on, Param::ArcSweep),
                ),
                wire_out(TOOLPATH, "Toolpath", out_of(readings, ENTRY_EXIT), "The finished toolpath of the operation."),
            ]
        }
        _ => Vec::new(),
    }
}
