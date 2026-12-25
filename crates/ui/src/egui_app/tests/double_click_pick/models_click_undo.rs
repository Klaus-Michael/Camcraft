//! #6934: in an open operation with the pick on Models, a click selects the
//! whole model and makes no undo step (selection is not on the timeline).
//! One Ctrl+Z after it undoes that click only; the operation stays.
//! Provenance: our own undo-law test over our own shell; no vendor material.

use super::*;

fn ctrl_z(h: &mut Harness<'static, ShellUi>) {
    let ctrl = egui::Modifiers::COMMAND;
    h.input_mut().events.push(egui::Event::ModifiersChanged(ctrl));
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: ctrl });
    h.run_steps(2);
    h.state_mut().state.drain_actions();
    h.run();
}

fn models_click(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.geo_pick = GeoPick::Model;
    let p = px_of(h.state(), top());
    click_viewport(h, egui::pos2(p[0], p[1]));
}

#[test]
fn one_ctrl_z_after_a_models_click_undoes_the_click_and_keeps_the_operation() {
    let (mut h, name) = harness();
    let before = h.state().state.selected_names();
    models_click(&mut h);
    assert_eq!(h.state().state.status.as_str(), "selected plate", "the click selects the model");
    assert!(picks(&h, &name).is_empty(), "a Models click adds nothing to the operation");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_some(), "one Ctrl+Z keeps the operation");
    assert_eq!(h.state().state.selected_names(), before, "one Ctrl+Z undoes the click");
}

#[test]
fn a_second_ctrl_z_after_a_models_click_still_undoes_the_real_step() {
    let (mut h, name) = harness();
    models_click(&mut h);
    ctrl_z(&mut h);
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_none(), "the next Ctrl+Z undoes the operation's creation");
}

#[test]
fn a_real_step_after_a_models_click_is_undone_first() {
    let (mut h, name) = harness();
    models_click(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::DeleteByName(name.clone()));
    st.drain_actions();
    assert!(model::find_by_name(&st.world, &name).is_none(), "the operation is deleted");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_some(), "Ctrl+Z restores the deleted operation, not the click");
}

fn selected(h: &Harness<'static, ShellUi>) -> Vec<String> {
    h.state().state.selected_names()
}

fn close_editor(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    st.close_property_editor();
    st.drain_actions();
    h.run();
}

#[test]
fn with_no_operation_open_ctrl_z_after_a_models_click_undoes_the_real_step() {
    let (mut h, name) = harness();
    close_editor(&mut h);
    models_click(&mut h);
    assert_eq!(selected(&h), ["plate"], "the click selects the model");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_none(), "no operation open: Ctrl+Z is the plain undo");
}

#[test]
fn a_click_on_the_model_that_is_selected_keeps_the_older_memory() {
    let (mut h, name) = harness();
    let before = selected(&h);
    models_click(&mut h);
    models_click(&mut h);
    ctrl_z(&mut h);
    assert_eq!(selected(&h), before, "one Ctrl+Z returns to the selection before the first click");
    assert!(model::find_by_name(&h.state().state.world, &name).is_some(), "the operation stays");
}

#[test]
fn a_selection_that_changed_after_the_click_is_not_undone() {
    let (mut h, name) = harness();
    models_click(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Select(Some("Block".to_owned())));
    st.drain_actions();
    ctrl_z(&mut h);
    assert_eq!(selected(&h), ["Block"], "Ctrl+Z does not move the selection");
    assert!(model::find_by_name(&h.state().state.world, &name).is_none(), "it runs the real undo");
}

#[test]
fn another_open_operation_drops_the_memory() {
    let (mut h, _) = harness();
    models_click(&mut h);
    let st = &mut h.state_mut().state;
    st.op_ui.name = "OpB".to_owned();
    assert!(!st.undo_selection_click(), "the memory belongs to the operation that was open");
    assert_eq!(st.selection_undo, None, "the stale memory is dropped");
}

#[test]
fn redo_after_a_selection_undo_has_nothing_to_redo() {
    let (mut h, name) = harness();
    models_click(&mut h);
    ctrl_z(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Redo);
    st.drain_actions();
    assert_eq!(st.status.as_str(), "nothing to redo", "the click was never a history step");
    assert!(model::find_by_name(&st.world, &name).is_some());
}

#[test]
fn an_undo_that_removes_the_operation_takes_the_models_click_with_it() {
    // #6929: a step after the click is undone first, and the click stays;
    // the next Ctrl+Z removes the operation and must not leave the model
    // selected (its body tint lit) by a click made inside it.
    let (mut h, name) = harness();
    models_click(&mut h);
    assert_eq!(selected(&h), ["plate"], "the click selects the model");
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, ImportModel::from_mesh("plate2", plate()));
    ctrl_z(&mut h);
    let world = &h.state().state.world;
    assert!(model::find_by_name(world, "plate2").is_none(), "the later step is undone first");
    assert!(model::find_by_name(world, &name).is_some(), "the operation stays");
    assert_eq!(selected(&h), ["plate"], "undo granularity unchanged: the click is not undone with the step");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_none(), "the next Ctrl+Z removes the operation");
    assert!(!selected(&h).contains(&"plate".to_owned()), "the model is not left selected: {:?}", selected(&h));
}

/// A Models click on `Block`, by the same route as `pick_model`.
fn click_block(h: &mut Harness<'static, ShellUi>) {
    let st = &mut h.state_mut().state;
    st.remember_selection_for_undo(Some("Block"));
    st.pending.push_back(CommandKind::Select(Some("Block".to_owned())));
    st.drain_actions();
}

fn later_step(h: &mut Harness<'static, ShellUi>, model: &str) {
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, ImportModel::from_mesh(model, plate()));
}

fn op_gone(h: &Harness<'static, ShellUi>, name: &str) -> bool {
    model::find_by_name(&h.state().state.world, name).is_none()
}

#[test]
fn after_two_models_clicks_one_ctrl_z_undoes_the_last_and_the_operation_undo_both() {
    // #6934 keeps one Ctrl+Z to the last click; #6929: the Undo that removes
    // the operation then goes back to the selection before the FIRST click.
    let (mut h, name) = harness();
    let before = selected(&h);
    models_click(&mut h);
    click_block(&mut h);
    assert_eq!(selected(&h), ["Block"], "the second click selects Block");
    ctrl_z(&mut h);
    assert_eq!(selected(&h), ["plate"], "one Ctrl+Z undoes the second click only");
    ctrl_z(&mut h);
    assert!(op_gone(&h, &name), "the next Ctrl+Z removes the operation");
    assert_eq!(selected(&h), before, "no click of the removed operation stays selected");
}

#[test]
fn two_models_clicks_and_a_later_step_leave_no_model_selected_when_the_operation_goes() {
    // Review probe D of #8340.
    let (mut h, name) = harness();
    let before = selected(&h);
    models_click(&mut h);
    click_block(&mut h);
    later_step(&mut h, "plate2");
    ctrl_z(&mut h);
    assert!(!op_gone(&h, &name) && op_gone(&h, "plate2"), "the later step is undone first");
    assert_eq!(selected(&h), ["Block"], "the clicks are not undone with the step");
    ctrl_z(&mut h);
    assert!(op_gone(&h, &name), "the next Ctrl+Z removes the operation");
    assert_eq!(selected(&h), before, "neither model stays selected");
    // Review probe B: redo both steps and undo them again; the selection stays.
    for _ in 0..2 {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::Redo);
        st.drain_actions();
    }
    assert!(!op_gone(&h, &name) && !op_gone(&h, "plate2"), "both steps are redone");
    assert_eq!(selected(&h), before, "redo does not bring a click back");
    ctrl_z(&mut h);
    ctrl_z(&mut h);
    assert!(op_gone(&h, &name), "the operation is removed again");
    assert_eq!(selected(&h), before, "no stale memory moves the selection");
}

#[test]
fn a_selection_made_after_the_retired_click_is_kept_when_the_operation_goes() {
    // Pins the guard `selection == set` of `drop_click_of_removed_op`.
    let (mut h, name) = harness();
    models_click(&mut h);
    later_step(&mut h, "plate2");
    ctrl_z(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::Select(Some("Block".to_owned())));
    st.drain_actions();
    ctrl_z(&mut h);
    assert!(op_gone(&h, &name), "the Ctrl+Z removes the operation");
    assert_eq!(selected(&h), ["Block"], "a selection that is not the click's is not moved");
}

#[test]
fn an_undo_that_does_not_remove_the_operation_keeps_the_click() {
    // Pins the guard `had_op`: the operation was deleted before, and this
    // Undo only takes back an unrelated step.
    let (mut h, name) = harness();
    models_click(&mut h);
    later_step(&mut h, "plate2");
    ctrl_z(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::DeleteByName(name.clone()));
    st.drain_actions();
    later_step(&mut h, "plate3");
    ctrl_z(&mut h);
    assert!(op_gone(&h, &name) && op_gone(&h, "plate3"), "the Ctrl+Z takes back the import only");
    assert_eq!(selected(&h), ["plate"], "the selection does not move");
}
