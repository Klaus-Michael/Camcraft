//! Gate map: ui::path_overlay and ui::setup_display.
//! Provenance: CamCraft's path visibility and program-order rules.

use std::sync::Arc;
use camcraft_app::commands::{ActivateSetup, CreateSetup, SelectEntity};
use camcraft_app::model;
use super::{Entity, State, shown_paths};

const OP: &str = "Contour1";

fn document() -> (State, Entity) {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.show_all_paths = false;
    let e = model::find_by_name(&state.world, OP).expect("generated operation");
    (state, e)
}

// Each change below requires exactly one new list, even when both the
// overlay and the viewport key ask for it in the same frame.
fn shown(state: &State, expected: &[Entity]) {
    let (paths, costs) = crate::frame_cost::record(|| {
        let paths = shown_paths(state);
        assert!(Arc::ptr_eq(&paths, &shown_paths(state)));
        paths
    });
    let count: u32 = costs.iter().filter(|c| c.name == "view/paths.build").map(|c| c.count).sum();
    assert_eq!(count, 1);
    assert_eq!(paths.as_slice(), expected);
    assert!(Arc::ptr_eq(&paths, &shown_paths(state)));
}

#[test]
fn the_selection_itself_can_change_without_the_window_counter_moving() {
    let (mut state, e) = document();
    let version = state.selection_version;
    shown(&state, &[e]);
    state.selection.clear();
    shown(&state, &[]);
    assert!(SelectEntity::new(Some(OP)).add_to(&state.world, &mut state.selection));
    shown(&state, &[e]);
    assert_eq!(state.selection_version, version);
}

#[test]
fn show_all_includes_unselected_operations() {
    let (mut state, e) = document();
    state.selection.clear();
    shown(&state, &[]);
    state.show_all_paths = true;
    shown(&state, &[e]);
}

#[test]
fn the_operation_eye_can_hide_the_selected_path() {
    let (mut state, e) = document();
    shown(&state, &[e]);
    state.hidden_paths.push(OP.into());
    shown(&state, &[]);
    state.hidden_paths.clear();
    shown(&state, &[e]);
}

#[test]
fn the_setup_eye_and_active_setup_both_change_which_paths_draw() {
    let (mut state, e) = document();
    let w = &state.world;
    for name in ["Setup1", "Setup2"] {
        state.history.execute(w, CreateSetup::new(w, Some(name), None).expect("setup"));
    }
    state.history.execute(w, ActivateSetup::new(w, Some("Setup2")).expect("other setup"));
    shown(&state, &[]);
    state.shown_setups.push("Setup1".into());
    shown(&state, &[e]);
    state.shown_setups.clear();
    shown(&state, &[]);
    state.history.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("home setup"));
    shown(&state, &[e]);
}

#[test]
fn a_new_history_never_reuses_ids_from_an_earlier_document() {
    let (mut state, e) = document();
    shown(&state, &[e]);
    state.history.clear();
    shown(&state, &[e]);
}

#[test]
fn the_display_revision_keeps_both_paths_in_program_order() {
    let (mut state, first) = document();
    state.show_all_paths = true;
    let w = &state.world;
    let second = camcraft_app::testkit::model(w, "Contour2");
    let op = model::operation_of(w, &first).expect("operation");
    let tp = model::toolpath_of(w, &first).expect("path");
    second.entity_view(w).set(op).set(tp);
    let set_order = |entity: Entity, n| {
        let mut meta = model::operation_meta_of(w, &entity);
        meta.order = Some(n);
        entity.entity_view(w).set(meta);
    };
    set_order(first, 1);
    set_order(second, 2);
    shown(&state, &[first, second]);
    set_order(second, 0);
    shown(&state, &[second, first]);
}

// Simulate and Deviate share a single walk. Hiding a path changes the
// drawing but leaves the program intact.
fn check_gate(state: &State, has_paths: bool, builds: u32) {
    let (_, costs) = crate::frame_cost::record(|| {
        assert_eq!(state.has_toolpaths(), has_paths);
        assert_eq!(state.has_toolpaths(), has_paths);
    });
    let count: u32 = costs.iter().filter(|c| c.name == "view/has_paths.build").map(|c| c.count).sum();
    assert_eq!(count, builds);
}

#[test]
fn the_program_gate_ignores_the_eye_and_selection_but_observes_history() {
    let (mut state, _) = document();
    state.history.clear();
    check_gate(&state, true, 1);
    state.selection.clear();
    state.hidden_paths.push(OP.into());
    check_gate(&state, true, 0);
    state.history.clear();
    check_gate(&state, true, 1);
}

#[test]
fn removing_and_restoring_the_last_path_works_without_a_history_step() {
    use camcraft_app::schema::Toolpath;
    use flecs_ecs::prelude::ComponentId;

    let (state, e) = document();
    let w = &state.world;
    let path = model::toolpath_of(w, &e).expect("path");
    check_gate(&state, true, 1);
    e.entity_view(w).remove(Toolpath::entity_id(w));
    check_gate(&state, false, 1);
    e.entity_view(w).set(path);
    check_gate(&state, true, 1);
}
