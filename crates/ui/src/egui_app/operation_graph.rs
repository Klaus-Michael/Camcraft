//! The "Operation graph" panel (#7534): the selected operation as a graph
//! of its stages. A normal dock panel (dock, resize, float, tab
//! like the other panels), toggled from View > Panels. Its row is listed and
//! the panel is built only while the "DEBUG Operation graph" setting is on;
//! it is closed on a fresh State.
//!
//! It draws the [`StageTrace`] that the app crate builds from a
//! [`StageProvider`] in an egui-snarl node editor (the maintainer's word on
//! #7534): the nodes move, select, pan and zoom, but a move changes only
//! [`Layout`], the pane's own node positions. The pane never runs a stage
//! and never changes, hides or reorders a result, a toolpath or a post. A
//! node that no provider read says "not available", never a pass. Each
//! node shows one `label: value` row for each of its ports: the value
//! comes from the operation, from the provider, or reads "not available".
//! A row that the operation sets, and that the Properties panel edits now,
//! is a field (the maintainer's order "we need to make the inputs editable
//! now"): its commit queues the panel's own `EditOperationParams` command
//! ([`edit`]), so the check, the refusal, the undo step and the stale mark
//! are the panel's. Stage outputs and wires stay read-only.
//! Provenance: our own pane over egui-snarl (MIT OR Apache-2.0); the first
//! layout puts each node one column after its deepest source (general
//! layered-graph practice). No code copied, no vendor material.

pub(crate) mod edit;
mod view;

use egui::{Pos2, RichText, Ui, Vec2};

use camcraft_app::operation::stage_trace::{NoStages, StageProvider, StageTrace, stage_trace};

use crate::state::{CommandKind, State};

/// The pane's first line: what an edit does and what stays read-only.
pub(crate) const NOTE: &str = "Edit a value to change the operation, as in Properties. Results and wires are read-only.";

#[cfg(test)]
pub(crate) use view::{StageView, port as port_of, snarl_of};

/// The exact label of the View > Panels row and the panel's card title.
pub(crate) const ROW: &str = "Operation graph";

/// The step between two columns and two rows of the first layout, in graph
/// units. A node has its In rows and its Out rows side by side, so it is up
/// to about 480 wide at scale 1; the two nodes that share a column (the
/// inputs) have two rows each. No node stands over another.
const STEP: Vec2 = Vec2::new(560.0, 180.0);

/// The node positions of the pane, in graph units: layout only. A move of
/// a node in the editor writes here and nowhere else; the stage data and
/// the document never change. The positions stay while the same operation
/// with the same nodes is shown; a different operation starts from the
/// first layout again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The operation that the positions are for.
    pub operation: String,
    /// One position for each node of the trace, in trace order.
    pub pos: Vec<Pos2>,
    /// The editor's last view transform (graph units to screen points), as
    /// the editor reported it; `None` before the first frame. View state
    /// only (pan and zoom live in egui memory under the editor's id).
    pub to_global: Option<egui::emath::TSTransform>,
}

impl Layout {
    /// The positions for `trace`: the kept ones when they belong to the
    /// same operation and node count, else the first layout (which is then
    /// kept).
    pub(crate) fn for_trace(&mut self, trace: &StageTrace) -> &[Pos2] {
        let fits = self.operation == trace.operation
            && self.pos.len() == trace.nodes.len()
            && self.pos.iter().all(|p| p.x.is_finite() && p.y.is_finite());
        if !fits {
            self.operation = trace.operation.clone();
            self.pos = first_layout(trace);
        }
        &self.pos
    }
}

/// Whether the panel is built: the setting is on and the panel is open.
/// With the setting off the workspace closes the panel, so nothing below
/// this runs.
pub(crate) fn built(state: &State) -> bool {
    state.debug_op_graph && state.panels_open.operation_graph
}

/// The panel body (called by the shell's dock bridge while the panel is
/// shown). It draws nothing while the setting is off.
pub(crate) fn draw(ui: &mut Ui, state: &mut State) {
    if !built(state) {
        return;
    }
    let _s = crate::frame_cost::span("ui/op-graph");
    body(ui, state, &NoStages);
}

/// The pane body for one provider (the seam a test or a later wiring uses).
/// It writes `state.op_graph_layout`, and a committed edit queues the
/// panel's `EditOperationParams` command; nothing else.
pub(crate) fn body(ui: &mut Ui, state: &mut State, provider: &dyn StageProvider) {
    ui.label(NOTE);
    let Some(name) = state.selected_operation() else {
        ui.label("Select a 2D Pocket in the browser.");
        return;
    };
    let Some(trace) = stage_trace(&state.world, &name, provider) else {
        ui.label(format!("{name}: no stage graph for this kind of operation yet."));
        return;
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("Operation: {}", trace.operation)).strong());
        ui.label(RichText::new("Drag a node to move it; drag the background to pan, scroll to zoom, double-click to fit.").weak());
    });
    let op = camcraft_app::model::find_by_name(&state.world, &name).and_then(|e| camcraft_app::model::operation_of(&state.world, &e));
    let Some(op) = op else { return };
    let unit = camcraft_app::units::of(&state.world);
    let world = &state.world;
    let check = |p: &camcraft_app::operation::OpParams| {
        camcraft_app::commands::EditOperationParams::new(world, &name, p.clone()).map(|_| ()).map_err(|e| edit::refusal_text(&e))
    };
    let cx = edit::EditCx { check: &check, operation: &name, params: &op.params, unit, commit: None };
    // #8935: a number belongs to the operation that it was typed for.
    let id = super::pages::page_id::named(state, &name);
    let layout = &mut state.op_graph_layout;
    if let Some(params) = super::fields::owner::owned(ui, &id, &name, |ui| view::show(ui, &trace, layout, Some(cx))) {
        state.pending.push_back(CommandKind::EditOperationParams { name, params });
    }
}

/// The layer (column) and row of each node: a layer is one more than the
/// deepest node that wires into it. A wire that points backward is ignored,
/// so a bad trace cannot loop.
pub(crate) fn grid(trace: &StageTrace) -> Vec<(usize, usize)> {
    let n = trace.nodes.len();
    let mut layer = vec![0usize; n];
    for _ in 0..n {
        for &(from, to) in &trace.wires {
            if from < to && to < n {
                layer[to] = layer[to].max(layer[from].saturating_add(1));
            }
        }
    }
    let mut rows = vec![0usize; n.max(1)];
    layer
        .iter()
        .map(|&l| {
            let row = rows.get(l).copied().unwrap_or(0);
            if let Some(r) = rows.get_mut(l) {
                *r = r.saturating_add(1);
            }
            (l, row)
        })
        .collect()
}

/// The first position of each node: its grid cell times [`STEP`].
pub(crate) fn first_layout(trace: &StageTrace) -> Vec<Pos2> {
    grid(trace).into_iter().map(|(c, r)| Pos2::new(c as f32 * STEP.x, r as f32 * STEP.y)).collect()
}
