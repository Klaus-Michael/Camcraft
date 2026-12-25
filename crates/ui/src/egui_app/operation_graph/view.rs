//! #7534: the node editor of the Operation graph pane. One snarl node for
//! each stage-trace node (title, one `label: value` row and pin for each
//! port, and a status line) and one snarl wire for each trace wire, from
//! the Out row that names the target to the In row that names the source.
//! The editor moves, selects, pans and zooms; it cannot add, remove, join
//! or cut a node or a wire. A row that the operation sets, and that the
//! Properties panel edits now, draws the panel's field ([`super::edit`]);
//! every other row, each stage output and each wire is read-only.
//! Provenance: egui-snarl SnarlViewer, pattern as in the maintainer's
//! SheetMetalEditor_v1 (our own fresh code; no code or asset copied).

use egui::emath::TSTransform;
use egui::{Color32, Pos2, RichText, Ui, vec2};
use egui_snarl::ui::{BackgroundPattern, Grid, PinInfo, SnarlPin, SnarlStyle, SnarlViewer, SnarlWidget};
use egui_snarl::{InPin, InPinId, NodeId, OutPin, OutPinId, Snarl};

use camcraft_app::operation::stage_ports::{Port, PortDir};
use camcraft_app::operation::stage_trace::{StageNode, StageResult, StageRole, StageTrace};

use super::Layout;
use super::edit::{self, EditCx};

/// The id salt of the editor (its pan, zoom and selection live in egui
/// memory under it).
pub(crate) const EDITOR: &str = "op-graph-snarl";

/// The widest row text in a node, in points at scale 1. A node puts its In
/// rows and its Out rows side by side, so it is about twice this wide
/// (the column step of the first layout keeps nodes apart).
const TEXT_WIDTH: f32 = 260.0;

/// The viewer of a stage trace. It keeps the view transform that the
/// editor reports (graph units to screen points) and, when the pane can
/// edit, the operation that its editable rows read and the edit that the
/// user committed. Without `edit` every row is read-only.
#[derive(Default)]
pub(crate) struct StageView<'a> {
    pub(crate) to_global: Option<TSTransform>,
    pub(crate) edit: Option<EditCx<'a>>,
}

/// The `i`-th port of `node` in direction `dir` (a pin index).
pub(crate) fn port(node: &StageNode, dir: PortDir, i: usize) -> Option<&Port> {
    node.ports.iter().filter(|p| p.dir == dir).nth(i)
}

fn pins(node: &StageNode, dir: PortDir) -> usize {
    node.ports.iter().filter(|p| p.dir == dir).count()
}

/// The pin pairs of the wire `source` -> `target`: each wired Out row of
/// the source that names the target, joined to the wired In row of the
/// target that names the source and carries the same data.
fn pin_pairs(source: &StageNode, target: &StageNode) -> Vec<(usize, usize)> {
    let ins: Vec<&Port> = ports_in(target, PortDir::In);
    ports_in(source, PortDir::Out)
        .iter()
        .enumerate()
        .filter(|(_, p)| p.wired && p.peer == target.name)
        .filter_map(|(o, p)| ins.iter().position(|q| q.wired && q.peer == source.name && q.name == p.name).map(|i| (o, i)))
        .collect()
}

/// The ports of `node` in `dir`, in pin order.
fn ports_in(node: &StageNode, dir: PortDir) -> Vec<&Port> {
    node.ports.iter().filter(|p| p.dir == dir).collect()
}

/// The snarl graph of `trace` at `pos` (one position for each node; a
/// missing one is the origin). Node `i` of the trace is the `i`-th id of
/// the returned list. A trace wire joins each Out row of the source that
/// names the target to the In row of the target that names the source and
/// the same data (one snarl wire for each such pair). A wire without such
/// rows, onto itself, or to an index outside the trace, is left out: a bad
/// trace draws less, never more.
pub(crate) fn snarl_of(trace: &StageTrace, pos: &[Pos2]) -> (Snarl<StageNode>, Vec<NodeId>) {
    let mut snarl = Snarl::new();
    let ids: Vec<NodeId> = trace
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| snarl.insert_node(pos.get(i).copied().unwrap_or(Pos2::ZERO), node.clone()))
        .collect();
    for &(from, to) in &trace.wires {
        let (Some(&a), Some(&b), Some(source), Some(target)) = (ids.get(from), ids.get(to), trace.nodes.get(from), trace.nodes.get(to)) else {
            continue;
        };
        if from == to {
            continue;
        }
        for (output, input) in pin_pairs(source, target) {
            snarl.connect(OutPinId { node: a, output }, InPinId { node: b, input });
        }
    }
    (snarl, ids)
}

/// The editor style: grid background, fit on the first frame, no collapse
/// (the layout keeps positions only).
fn style() -> SnarlStyle {
    SnarlStyle {
        collapsible: Some(false),
        centering: Some(true),
        bg_pattern: Some(BackgroundPattern::Grid(Grid::new(vec2(40.0, 40.0), 0.0))),
        wire_width: Some(2.0),
        pin_size: Some(9.0),
        min_scale: Some(0.2),
        max_scale: Some(2.0),
        ..SnarlStyle::new()
    }
}

/// Draw `trace` in the editor at the positions of `layout`, and write the
/// positions back (a dragged node keeps its place in the next frame).
/// Returns the parameters of the edit that the user committed in this
/// frame (already checked by the panel's command), if any.
pub(crate) fn show(ui: &mut Ui, trace: &StageTrace, layout: &mut Layout, edit: Option<EditCx<'_>>) -> Option<camcraft_app::operation::OpParams> {
    let (mut snarl, ids) = snarl_of(trace, layout.for_trace(trace));
    let mut view = StageView { to_global: None, edit };
    SnarlWidget::new().id_salt(EDITOR).style(style()).show(&mut snarl, &mut view, ui);
    layout.to_global = view.to_global;
    for (slot, id) in layout.pos.iter_mut().zip(&ids) {
        if let Some(info) = snarl.get_node_info(*id)
            && info.pos.x.is_finite()
            && info.pos.y.is_finite()
        {
            *slot = info.pos;
        }
    }
    view.edit.and_then(|cx| cx.commit)
}

/// The colour of a node's status line: red for a refusal, dim for "not
/// available", the normal text colour for a stage that ran.
fn status_ink(ui: &Ui, result: &StageResult) -> Color32 {
    match result {
        StageResult::Refused(_) => ui.visuals().error_fg_color,
        StageResult::NotAvailable => crate::egui_app::theme::current().text_dim,
        StageResult::Ran => ui.visuals().text_color(),
    }
}

/// A wired row has a round pin in the node's status colour; a row that
/// the stage reads from the operation (no wire) has a square pin.
fn pin_info(ui: &Ui, result: &StageResult, port: &Port) -> PinInfo {
    let shape = if port.wired { PinInfo::circle() } else { PinInfo::square() };
    shape.with_fill(status_ink(ui, result))
}

/// One read-only row: `label: value`, cut to the node width; the hover
/// shows the whole line, where it comes from and what it means.
fn row(ui: &mut Ui, port: &Port) {
    let line = port.line();
    ui.set_max_width(TEXT_WIDTH);
    ui.add(egui::Label::new(line.clone()).truncate().selectable(false)).on_hover_text(format!("{line}\n{}", port.tip()));
}

impl SnarlViewer<StageNode> for StageView<'_> {
    fn title(&mut self, node: &StageNode) -> String {
        node.name.to_owned()
    }

    fn show_header(&mut self, node: NodeId, _inputs: &[InPin], _outputs: &[OutPin], ui: &mut Ui, snarl: &mut Snarl<StageNode>) {
        let Some(n) = snarl.get_node(node) else { return };
        // Labels do not take the pointer: a drag on any text moves the node.
        ui.add(egui::Label::new(RichText::new(n.name).strong()).selectable(false));
        let tag = if n.role == StageRole::Input { "input" } else { "stage" };
        ui.add(egui::Label::new(RichText::new(tag).small().weak()).selectable(false));
    }

    fn inputs(&mut self, node: &StageNode) -> usize {
        pins(node, PortDir::In)
    }

    fn outputs(&mut self, node: &StageNode) -> usize {
        pins(node, PortDir::Out)
    }

    fn show_input(&mut self, pin: &InPin, ui: &mut Ui, snarl: &mut Snarl<StageNode>) -> impl SnarlPin + 'static {
        let Some(n) = snarl.get_node(pin.id.node) else { return PinInfo::circle() };
        let Some(p) = port(n, PortDir::In, pin.id.input) else { return PinInfo::circle() };
        let editable = match (p.param, self.edit.as_mut()) {
            (Some(k), Some(cx)) => {
                // An editable row keeps the node width of a text row.
                ui.set_max_width(TEXT_WIDTH);
                edit::row(ui, cx, p, k)
            }
            _ => false,
        };
        if !editable {
            row(ui, p);
        }
        pin_info(ui, &n.result, p)
    }

    fn show_output(&mut self, pin: &OutPin, ui: &mut Ui, snarl: &mut Snarl<StageNode>) -> impl SnarlPin + 'static {
        let Some(n) = snarl.get_node(pin.id.node) else { return PinInfo::circle() };
        let Some(p) = port(n, PortDir::Out, pin.id.output) else { return PinInfo::circle() };
        row(ui, p);
        pin_info(ui, &n.result, p)
    }

    fn has_footer(&mut self, _node: &StageNode) -> bool {
        true
    }

    fn show_footer(&mut self, node: NodeId, _inputs: &[InPin], _outputs: &[OutPin], ui: &mut Ui, snarl: &mut Snarl<StageNode>) {
        let Some(n) = snarl.get_node(node) else { return };
        let line = n.result.line();
        let ink = status_ink(ui, &n.result);
        ui.set_max_width(TEXT_WIDTH);
        ui.add(egui::Label::new(RichText::new(line.clone()).color(ink)).truncate().selectable(false)).on_hover_text(line);
    }

    fn current_transform(&mut self, to_global: &mut TSTransform, _snarl: &mut Snarl<StageNode>) {
        self.to_global = Some(*to_global);
    }

    // Wires are read-only: the editor never joins, cuts or drops a wire. The trace is
    // the record; a drag of a wire end changes nothing.
    fn connect(&mut self, _from: &OutPin, _to: &InPin, _snarl: &mut Snarl<StageNode>) {}

    fn disconnect(&mut self, _from: &OutPin, _to: &InPin, _snarl: &mut Snarl<StageNode>) {}

    fn drop_outputs(&mut self, _pin: &OutPin, _snarl: &mut Snarl<StageNode>) {}

    fn drop_inputs(&mut self, _pin: &InPin, _snarl: &mut Snarl<StageNode>) {}
}
