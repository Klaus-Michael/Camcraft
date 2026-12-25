//! #7534: the Operation graph pane is an egui-snarl node editor. The editor
//! has one node for each stage-trace node and one wire for each trace wire;
//! a node drag moves only the pane's layout (kept across frames); the
//! viewer cannot join, cut or drop a wire, and the document stays the same.
//! Provenance: our own tests over our own pane; no vendor material.

use camcraft_app::operation::stage_trace::{NoStages, POCKET_NODES, StageTrace, stage_trace};
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use egui_snarl::ui::SnarlViewer;
use egui_snarl::{InPinId, OutPinId};

use super::*;
use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::operation_graph::{self, Layout, StageView, snarl_of};

fn pocket_state() -> crate::state::State {
    let mut state = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    state.debug_op_graph = true;
    state
}

fn trace_of(state: &crate::state::State) -> StageTrace {
    stage_trace(&state.world, "Op", &NoStages).expect("pocket graph")
}

/// The snarl wires of the 2D Pocket graph: eight trace wires, and the
/// Boundary -> Passes wire carries two rows.
const GOOD_WIRES: usize = 9;

fn graph_harness(state: crate::state::State) -> Harness<'static, crate::state::State> {
    Harness::builder()
        .with_size(Vec2::new(1400.0, 600.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &NoStages), state)
}

#[test]
fn the_editor_has_one_node_for_each_trace_node_and_one_wire_for_each_trace_wire() {
    let trace = trace_of(&pocket_state());
    let pos = operation_graph::first_layout(&trace);
    let (snarl, ids) = snarl_of(&trace, &pos);
    assert_eq!(ids.len(), trace.nodes.len());
    assert_eq!(snarl.nodes().count(), POCKET_NODES.len());
    for (i, id) in ids.iter().enumerate() {
        let info = snarl.get_node_info(*id).expect("node");
        assert_eq!(info.value, trace.nodes[i], "node {i} carries its stage data unchanged");
        assert_eq!(info.pos, pos[i], "node {i} stands at its layout position");
    }
    let mut wires: Vec<(usize, usize)> = snarl
        .wires()
        .map(|(o, i)| {
            let from = ids.iter().position(|id| *id == o.node).expect("from");
            let to = ids.iter().position(|id| *id == i.node).expect("to");
            (from, to)
        })
        .collect();
    let mut want = trace.wires.clone();
    wires.sort_unstable();
    wires.dedup();
    want.sort_unstable();
    assert_eq!(wires, want, "each trace wire is drawn (one snarl wire for each row pair), and no other");
    assert_eq!(snarl.wires().count(), GOOD_WIRES, "Boundary -> Passes carries two rows (boundary, outlines)");
}

#[test]
fn a_bad_wire_is_left_out_not_drawn() {
    let mut trace = trace_of(&pocket_state());
    trace.wires.extend([(2, 0), (3, 99), (4, 4)]); // into an input node, outside, onto itself
    let (snarl, _) = snarl_of(&trace, &[]);
    assert_eq!(snarl.wires().count(), GOOD_WIRES, "only the good wires");
}

#[test]
fn the_viewer_cannot_join_cut_or_drop_a_wire() {
    let trace = trace_of(&pocket_state());
    let (mut snarl, ids) = snarl_of(&trace, &operation_graph::first_layout(&trace));
    let before: Vec<_> = snarl.wires().collect();
    let out = snarl.out_pin(OutPinId { node: ids[0], output: 0 });
    let inp = snarl.in_pin(InPinId { node: ids[2], input: 0 });
    let new_in = snarl.in_pin(InPinId { node: ids[6], input: 0 });
    let mut view = StageView::default();
    view.disconnect(&out, &inp, &mut snarl);
    view.drop_outputs(&out, &mut snarl);
    view.drop_inputs(&inp, &mut snarl);
    view.connect(&out, &new_in, &mut snarl);
    assert_eq!(snarl.wires().collect::<Vec<_>>(), before, "the wires stay as the trace says");
}

#[test]
fn the_layout_is_kept_across_frames_and_reset_for_another_operation() {
    let mut h = graph_harness(pocket_state());
    h.run_steps(3);
    let trace = trace_of(h.state());
    assert_eq!(h.state().op_graph_layout.operation, "Op");
    assert_eq!(h.state().op_graph_layout.pos, operation_graph::first_layout(&trace), "first layout");
    // A moved node (as a drag leaves it) stays where it is.
    let moved = Pos2::new(-333.0, 777.0);
    h.state_mut().op_graph_layout.pos[3] = moved;
    h.run_steps(3);
    assert_eq!(h.state().op_graph_layout.pos[3], moved, "the position persists across frames");
    // Positions of another operation (or a broken list) start again.
    let mut other = Layout { operation: "Other".into(), pos: vec![moved; trace.nodes.len()], to_global: None };
    assert_eq!(other.for_trace(&trace), operation_graph::first_layout(&trace).as_slice());
    let mut broken = Layout { operation: "Op".into(), pos: vec![Pos2::new(f32::NAN, 0.0); trace.nodes.len()], to_global: None };
    assert_eq!(broken.for_trace(&trace), operation_graph::first_layout(&trace).as_slice());
}

/// The box of each node in graph units: the union of the rects of its title
/// and of its rows (a row that stands in two nodes is left out).
fn node_boxes(h: &Harness<'static, crate::state::State>, trace: &StageTrace) -> Vec<egui::Rect> {
    trace
        .nodes
        .iter()
        .map(|n| {
            let mut r = h.get_by_label(n.name).rect();
            for p in &n.ports {
                let line = p.line();
                if h.query_all_by_label(&line).count() == 1 {
                    r = r.union(h.get_by_label(&line).rect());
                }
            }
            r
        })
        .collect()
}

#[test]
fn the_first_layout_puts_no_node_over_another() {
    // An overlap lets a press on one node grab the node drawn over it.
    let state = pocket_state();
    let trace = trace_of(&state);
    let mut h = graph_harness(state);
    h.run_steps(4);
    let boxes = node_boxes(&h, &trace);
    for (i, a) in boxes.iter().enumerate() {
        for (j, b) in boxes.iter().enumerate().skip(i + 1) {
            assert!(!a.intersects(*b), "{} {a:?} overlaps {} {b:?}", trace.nodes[i].name, trace.nodes[j].name);
        }
    }
}

#[test]
fn a_node_drag_moves_the_node_and_changes_only_the_layout() {
    let state = pocket_state();
    let project = camcraft_app::project::save_text(&state.world).expect("project text");
    let mut h = graph_harness(state);
    h.run_steps(4);
    let before = h.state().op_graph_layout.pos.clone();
    // The accessibility rects are in graph units; the editor's transform
    // maps them to the screen.
    let to_screen = h.state().op_graph_layout.to_global.expect("the editor reported its view");
    let grip = to_screen * h.get_by_label("Cut order").rect().center();
    let to = grip + Vec2::new(120.0, 60.0);
    h.event(Event::PointerMoved(grip));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: grip, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for k in 1..=6 {
        h.event(Event::PointerMoved(grip + (to - grip) * (k as f32 / 6.0)));
        h.run_steps(1);
        }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
    let after = h.state().op_graph_layout.pos.clone();
    assert_ne!(after[3], before[3], "the Order node moved: {:?} -> {:?}", before[3], after[3]);
    assert!(after[3].x > before[3].x && after[3].y > before[3].y, "it moved with the pointer");
    for i in (0..after.len()).filter(|&i| i != 3) {
        assert_eq!(after[i], before[i], "node {i} stays");
    }
    h.run_steps(3);
    assert_eq!(h.state().op_graph_layout.pos[3], after[3], "the new place is kept");
    assert_eq!(camcraft_app::project::save_text(&h.state().world).expect("project text"), project, "read-only");
    assert!(h.state().pending.is_empty(), "the pane queues no command");
}

#[test]
fn each_node_shows_its_title_a_row_for_each_port_and_a_status_line() {
    let state = pocket_state();
    let trace = trace_of(&state);
    let mut h = graph_harness(state);
    h.run_steps(3);
    for (name, _) in POCKET_NODES {
        assert!(h.query_by_label(name).is_some(), "node {name} has its title");
    }
    let mut rows = 0;
    for n in &trace.nodes {
        assert!(!n.ports.is_empty(), "{} has rows", n.name);
        for p in &n.ports {
            // An editable row shows its short label beside the panel's
            // field; a read-only row shows `label: value`. A row can stand
            // in two nodes (the tool goes into Passes and Tool load).
            let text = if p.param.is_some() { p.label().to_owned() } else { p.line() };
            assert!(h.query_all_by_label(&text).count() >= 1, "{}: row {text:?} is drawn", n.name);
            rows += 1;
        }
    }
    assert!(rows >= 2 * POCKET_NODES.len());
    assert_eq!(h.query_all_by_label("Boundary: stock outline").count(), 2, "the input node holds its data, and Passes reads it");
    assert!(h.query_all_by_label("Passes: not available").count() == 2, "an Out row and the wired In row of the next node");
    assert_eq!(h.query_all_by_label_contains("Tool: EM-0400").count(), 2, "Passes and Tool load read the tool");
    assert_eq!(h.query_all_by_label("not available").count(), POCKET_NODES.len(), "and a status line");
}

#[test]
fn each_wire_joins_the_out_row_that_names_the_target_to_the_in_row_that_names_the_source() {
    use camcraft_app::operation::stage_ports::PortDir;
    let trace = trace_of(&pocket_state());
    let (snarl, ids) = snarl_of(&trace, &[]);
    for (o, i) in snarl.wires() {
        let from = ids.iter().position(|id| *id == o.node).expect("from");
        let to = ids.iter().position(|id| *id == i.node).expect("to");
        let out = operation_graph::port_of(&trace.nodes[from], PortDir::Out, o.output).expect("out row");
        let inp = operation_graph::port_of(&trace.nodes[to], PortDir::In, i.input).expect("in row");
        assert_eq!(out.peer, trace.nodes[to].name, "the Out row names its target");
        assert_eq!(inp.peer, trace.nodes[from].name, "the In row names its source");
        assert_eq!(out.name, inp.name, "the wire carries one datum");
        assert!(out.wired && inp.wired);
    }
    // The node's pins are its rows: one In pin for each In row, one Out pin for each Out row.
    let mut view = StageView::default();
    for n in &trace.nodes {
        assert_eq!(view.inputs(n), n.ports.iter().filter(|p| p.dir == PortDir::In).count(), "{}", n.name);
        assert_eq!(view.outputs(n), n.ports.iter().filter(|p| p.dir == PortDir::Out).count(), "{}", n.name);
    }
}
