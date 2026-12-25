//! #1119: the machine editor window and the machines pane's file editor
//! carry an accessible name on each input, over every shipped machine and
//! each blank kind, with the axis chain's new-axis form filled.
//! Provenance: our own tests; the sweep helper is `unnamed_inputs`.
//! Structural only: no golden PNG.

use super::machines_edit::{new_blank, press, type_into};
use super::machines_pane::{harness_with_user_dir, open_machines};
use super::*;

/// The editor window over each shipped machine: every input has a name.
#[test]
fn the_machine_editor_window_names_every_input_of_each_shipped_machine() {
    let mut checked = 0;
    for entry in camcraft_app::machine::library::builtins() {
        let mut state = crate::state::State::new();
        state.pending.push_back(CommandKind::LoadBuiltinMachine(entry.name.clone()));
        state.drain_actions();
        let Some(m) = camcraft_app::machine::of(&state.world).1 else { continue };
        let h = super::machine_wire_edm::editor_harness(m, "sweep.mch");
        let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
        assert!(seen >= 1, "{}: only {seen} inputs found", entry.name);
        assert!(bad.is_empty(), "{}: unnamed inputs {bad:?}", entry.name);
        checked += 1;
    }
    assert!(checked >= 3, "only {checked} shipped machines were swept");
}

/// The file editor over a new blank of each kind, with an A axis added.
#[test]
fn the_machine_file_editor_names_every_input_of_each_blank_kind() {
    for kind in ["Mill", "Lathe", "Plasma", "Waterjet", "Laser"] {
        let dir = super::machines_edit::user_dir(&format!("names-{kind}"));
        let mut h = harness_with_user_dir(Some(dir));
        h.run_steps(10);
        open_machines(&mut h);
        new_blank(&mut h, kind);
        if kind == "Mill" {
            type_into(&mut h, "New axis", "a");
            press(&mut h, "Add axis");
        }
        let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
        assert!(seen >= 3, "{kind}: only {seen} inputs found");
        assert!(bad.is_empty(), "{kind}: unnamed inputs {bad:?}");
    }
}

/// #6595: the editor shows the stroke of each axis that a check judges, and
/// builds its text once, not on each frame.
#[test]
fn the_machine_editor_shows_the_picomax_strokes_and_builds_them_once() {
    let picomax = camcraft_app::machine::library::builtins()
        .into_iter()
        .find(|e| e.name.contains("Picomax"))
        .expect("the Picomax is shipped");
    let mut state = crate::state::State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine(picomax.name.clone()));
    state.drain_actions();
    let m = camcraft_app::machine::of(&state.world).1.expect("mounted");
    let before = crate::egui_app::machine_editor::machine_stroke_row::BUILDS.with(std::cell::Cell::get);
    let mut h = super::machine_wire_edm::editor_harness(m, "stroke.mch");
    for text in ["stroke 500 mm", "stroke 255 mm", "stroke 147 mm"] {
        assert!(h.query_by_label(text).is_some(), "the editor shows {text}");
    }
    let built = crate::egui_app::machine_editor::machine_stroke_row::BUILDS.with(std::cell::Cell::get);
    assert_eq!(built - before, 3, "one build for each stroke axis");
    h.run_steps(5);
    assert_eq!(crate::egui_app::machine_editor::machine_stroke_row::BUILDS.with(std::cell::Cell::get), built, "a still frame builds nothing");
}

/// #6595: a rotary or an axis that no check judges shows no stroke row.
#[test]
fn the_machine_editor_shows_no_stroke_for_a_rotary_or_a_w_axis() {
    let mut state = crate::state::State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Fehlmann Picomax 55 (iTNC 530)".into()));
    state.drain_actions();
    let mut m = camcraft_app::machine::of(&state.world).1.expect("mounted");
    m.axes[0].rotary = true;
    m.axes[2].name = "W".into();
    let h = super::machine_wire_edm::editor_harness(m, "stroke-none.mch");
    assert!(h.query_by_label("stroke 500 mm").is_none(), "a rotary X shows no stroke");
    assert!(h.query_by_label("stroke 147 mm").is_none(), "a W shows no stroke");
    assert!(h.query_by_label("stroke 255 mm").is_some(), "Y still does");
}
