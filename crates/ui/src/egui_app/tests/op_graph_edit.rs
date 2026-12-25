//! #7534: the Operation graph edits the operation (the maintainer's order
//! "we need to make the inputs editable now so it affects the operation
//! generation correctly"). A value typed into a row's field commits on
//! Enter and queues the panel's own `EditOperationParams` command: after
//! the drain the operation holds the value, reads changed (no stamp), has
//! one more undo step, and the Properties draft follows. A bad value is
//! refused at the field in the panel's words and queues nothing. A panel
//! edit shows in the graph at once.
//! Provenance: our own tests over our own pane; no vendor material.

use camcraft_app::operation::stage_trace::NoStages;
use camcraft_app::operation::{Height, OpParams};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::operation_graph;
use crate::state::CommandKind;

fn graph(state: crate::state::State) -> Harness<'static, crate::state::State> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1800.0, 900.0))
        .build_ui_state(|ui, st: &mut crate::state::State| operation_graph::body(ui, st, &NoStages), state);
    h.run_steps(3);
    h
}

fn state() -> crate::state::State {
    let mut s = opened(pocket(camcraft_app::machining3d::Entry3D::Plunge));
    s.debug_op_graph = true;
    s
}

fn live(state: &crate::state::State) -> camcraft_app::schema::Operation {
    let e = camcraft_app::model::find_by_name(&state.world, "Op").expect("Op");
    camcraft_app::model::operation_of(&state.world, &e).expect("operation")
}

/// Click the field of the row `label` (a real pointer click: the editor's
/// accessibility rects are in graph units, its transform maps them to the
/// screen), type `text` over the selected number and press Enter.
fn type_into(h: &mut Harness<'static, crate::state::State>, label: &str, text: &str) {
    use egui::{Event, Modifiers, PointerButton};
    let to_screen = h.state().op_graph_layout.to_global.expect("the editor reported its view");
    let at = to_screen * h.get_by_role_and_label(Role::SpinButton, label).rect().center();
    h.event(Event::PointerMoved(at));
    h.run();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    h.event(Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    h.run();
    h.event(Event::Text(text.to_owned()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// The queued graph edit's parameters, if any.
fn queued(h: &Harness<'static, crate::state::State>) -> Option<OpParams> {
    h.state().pending.iter().find_map(|c| match c {
        CommandKind::EditOperationParams { name, params } if name == "Op" => Some(params.clone()),
        _ => None,
    })
}

fn pocket_field(p: &OpParams, f: &str) -> f64 {
    let OpParams::Pocket { stepover, stepdown, stock_to_leave, floor_stock, feed, plunge_feed, top_z, bottom_z, clearance_z, .. } = p else {
        return f64::NAN;
    };
    match f {
        "Stepover" => *stepover,
        "Stepdown" => *stepdown,
        "Stock to leave" => *stock_to_leave,
        "Floor stock" => *floor_stock,
        "Feed" => *feed,
        "Plunge feed" => *plunge_feed,
        "Top Z" => top_z.offset,
        "Bottom Z" => bottom_z.offset,
        "Clearance Z" => clearance_z.offset,
        _ => f64::NAN,
    }
}

#[test]
fn a_good_value_rides_the_panel_command_as_one_undo_step_and_the_panel_follows() {
    // Each field: typed text, the stored value it gives.
    for (label, text, want) in [
        ("Stepover", "0.8", 0.8),
        ("Stepdown", "0.5", 0.5),
        ("Stock to leave", "0.2", 0.2),
        ("Floor stock", "0.1", 0.1),
        ("Feed", "650", 650.0),
        ("Plunge feed", "120", 120.0),
        ("Top Z", "11.5", 11.5),
        ("Bottom Z", "9.5", 9.5),
        ("Clearance Z", "30", 30.0),
    ] {
        let mut h = graph(state());
        let before = live(h.state());
        type_into(&mut h, label, text);
        let q = queued(&h).unwrap_or_else(|| panic!("{label}: the edit is queued as the panel's command"));
        assert_eq!(pocket_field(&q, label), want, "{label}");
        assert_eq!(live(h.state()).params, before.params, "{label}: the pane itself never writes the world");
        h.state_mut().drain_actions();
        h.state_mut().sync_ops_ui();
        h.run_steps(2);
        let after = live(h.state());
        assert_eq!(pocket_field(&after.params, label), want, "{label}: stored");
        assert!(after.stamp.is_none(), "{label}: the operation reads changed, as after a panel edit");
        assert_eq!(pocket_field(&h.state().op_ui.params, label), want, "{label}: the Properties draft follows");
        assert!(h.state().pending.is_empty(), "{label}: one edit, no more");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world), "{label}: undo");
        // One undo step: the first undo puts the whole old operation back.
        assert_eq!(live(h.state()).params, before.params, "{label}: undo puts the old value back");
    }
}

#[test]
fn text_that_is_no_number_is_refused_at_the_field_and_queues_nothing() {
    let mut h = graph(state());
    type_into(&mut h, "Stepover", "abc");
    assert!(queued(&h).is_none(), "nothing is queued");
    assert!(h.query_by_label("Enter a finite number; previous value kept.").is_some(), "the panel's refusal, at the field");
}

#[test]
fn a_value_the_panel_refuses_is_refused_here_in_its_words_and_changes_nothing() {
    for (label, text) in [("Stepover", "-1"), ("Stepdown", "0"), ("Feed", "0"), ("Stock to leave", "-0.5")] {
        let mut h = graph(state());
        let before = camcraft_app::project::save_text(&h.state().world).expect("project");
        type_into(&mut h, label, text);
        assert!(queued(&h).is_none(), "{label} = {text}: nothing is queued");
        let shown = h.query_all_by_label_contains("parameters not updated: ").count();
        assert!(shown >= 1, "{label} = {text}: the refusal shows at the field");
        h.state_mut().drain_actions();
        assert_eq!(camcraft_app::project::save_text(&h.state().world).expect("project"), before, "{label}: unchanged");
    }
}

#[test]
fn a_panel_edit_shows_in_the_graph_and_the_graph_never_writes_on_its_own() {
    let mut h = graph(state());
    let mut params = live(h.state()).params;
    if let OpParams::Pocket { stepover, top_z, .. } = &mut params {
        *stepover = 0.75;
        *top_z = Height::fixed(11.0);
    }
    h.state_mut().pending.push_back(CommandKind::EditOperationParams { name: "Op".into(), params });
    h.state_mut().drain_actions();
    h.run_steps(3);
    let value = |h: &Harness<'static, crate::state::State>, label: &str| {
        h.get_by_role_and_label(Role::SpinButton, label).value().unwrap_or_default()
    };
    assert!(value(&h, "Stepover").starts_with("0.75"), "the graph shows the panel's value: {}", value(&h, "Stepover"));
    assert!(value(&h, "Top Z").starts_with("11"), "{}", value(&h, "Top Z"));
    h.run_steps(5);
    assert!(h.state().pending.is_empty(), "a still frame queues nothing");
}

#[test]
fn stage_outputs_and_wires_stay_read_only_rows() {
    let h = graph(state());
    for out in ["Passes: not available", "Ordered passes: not available", "Toolpath: not available", "Depth range: 12.0 mm to 9.0 mm"] {
        assert!(h.query_all_by_label(out).count() >= 1, "{out} is a read-only row");
    }
    assert!(h.query_by_role_and_label(Role::SpinButton, "Depth range").is_none(), "no field on a wire");
    assert!(h.query_by_role_and_label(Role::SpinButton, "Tool").is_none(), "tool choice is not in this slice");
}
