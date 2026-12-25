//! #1195: the ribbon's machine modes. Every machine kind with a shipped
//! built-in machine has a mode row, every row mounts the shipped machine
//! of its own kind, Plasma cutting puts the plasma section on the ribbon,
//! and switching modes rides undo.
//! Provenance: our own tests over our own ribbon; no vendor material consulted.

use camcraft_app::machine::{self, Kind, library};
use camcraft_app::operation::{OpType, Section};

use super::panes::{self, Cmd, ribbon_plan};
use crate::machine_modes::{self, MACHINE_MODES};
use crate::state::{CommandKind, State};

fn run(state: &mut State, kind: CommandKind) {
    state.pending.push_back(kind);
    state.drain_actions();
}

#[test]
fn every_kind_with_a_shipped_machine_has_a_mode() {
    let shipped: Vec<Kind> = library::builtins().iter().filter_map(|e| e.kind).collect();
    assert!(shipped.contains(&Kind::Plasma), "the Tormach 1300PL ships");
    assert!(shipped.contains(&Kind::SinkerEdm), "the sinker EDM template ships (#1135)");
    for kind in shipped {
        assert!(
            MACHINE_MODES.iter().any(|(k, _, _)| *k == kind),
            "{kind:?} has a shipped machine but no ribbon mode row"
        );
    }
}

#[test]
fn every_mode_mounts_a_shipped_machine_of_its_own_kind() {
    let shipped = library::builtins();
    for (kind, caption, name) in MACHINE_MODES {
        let entry = shipped.iter().find(|e| e.name == name);
        assert_eq!(
            entry.and_then(|e| e.kind),
            Some(kind),
            "'{caption}' must mount the built-in '{name}' of its own kind"
        );
    }
}

#[test]
fn the_sinker_template_has_its_own_mode_row() {
    assert!(
        MACHINE_MODES.contains(&(Kind::SinkerEdm, "Sinker EDM", "Sinker EDM 3-axis (template)")),
        "the sinker mode mounts the shipped template (#1135)"
    );
}

#[test]
fn laser_cutting_mode_mounts_the_laser_template_and_shows_the_laser_profile() {
    // #4081: the row, its shipped machine, and the ribbon section it opens.
    assert!(MACHINE_MODES.contains(&(Kind::Laser, "Laser cutting", "Grbl laser cutter (template)")));
    let laser = OpType::LaserProfile.ordinal();
    let mut state = State::new();
    assert!(!panes::enabled(Cmd::Create(laser), &state), "no laser cell on a mill");
    machine_modes::set_machine_mode(&mut state, Kind::Laser);
    state.drain_actions();
    assert_eq!(machine::kind_of(&state.world), Kind::Laser);
    let sections: Vec<Section> = ribbon_plan(Kind::Laser, &[]).into_iter().filter_map(|g| g.section).collect();
    assert_eq!(sections, vec![Section::Laser], "the laser section shows");
    run(&mut state, CommandKind::Undo);
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "one undo: back to the mill");
}

#[test]
fn a_mode_switch_over_operations_asks_flags_the_misfits_and_undoes() {
    // #5489: the seeded Contour1 (a milling op on the default mill).
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    let contour = camcraft_app::setup::operation_order(&state.world)
        .into_iter()
        .find_map(|(n, e)| (n == "Contour1").then_some(e))
        .expect("the seed makes Contour1");
    assert!(!crate::operation_state::OperationState::of(&state.world, &contour).misfit);

    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    assert!(state.pending.is_empty(), "nothing mounts before the answer");
    let held = state.mode_prompt.clone().expect("the tab asks first");
    assert_eq!(held.facts.unfit, vec!["Contour1".to_owned()]);
    assert_eq!(held.facts.post.as_deref(), Some("Fanuc"));
    assert_eq!(held.question(), "Switch the document to Wire EDM (Sodick ALC400G)?");
    assert_eq!(
        held.findings(),
        vec![
            "1 operation does not fit this machine: Contour1".to_owned(),
            "The post Fanuc does not serve a wire EDM machine".to_owned(),
        ]
    );

    run(&mut state, CommandKind::ResolveMachineMode(false));
    assert!(state.mode_prompt.is_none());
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "Cancel keeps the machine");

    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    run(&mut state, CommandKind::ResolveMachineMode(true));
    assert_eq!(machine::kind_of(&state.world), Kind::WireEdm, "Switch mounts it");
    let os = crate::operation_state::OperationState::of(&state.world, &contour);
    assert!(os.misfit, "the Browser flags the milling op");
    assert_eq!(os.word, crate::operation_state::Word::Blocked);
    assert!(os.blocked.as_deref().is_some_and(|w| w.contains("wire EDM")), "{:?}", os.blocked);
    assert_eq!(machine_modes::post_mismatch(&state.world).map(|(p, _)| p).as_deref(), Some("Fanuc"));

    run(&mut state, CommandKind::Undo);
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "one undo: the old machine");
    assert!(!crate::operation_state::OperationState::of(&state.world, &contour).misfit);
    assert!(machine_modes::post_mismatch(&state.world).is_none());
}

#[test]
fn a_mode_switch_on_one_setup_ignores_unrelated_setups_and_part_in_spindle() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    let contour = camcraft_app::setup::operation_order(&state.world)
        .into_iter()
        .find_map(|(n, e)| (n == "Contour1").then_some(e))
        .expect("the seed makes Contour1");

    // Materialize Setup1 for Contour1, then add an empty Setup2: switching Setup2
    // mounts at once without prompting over Setup1.
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: Some("Setup2".into()), datum_from: Some("Setup1".into()) });
    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    assert!(state.mode_prompt.is_none(), "empty Setup2 switches without asking over Setup1");
    state.drain_actions();
    assert_eq!(machine::kind_of_setup(&state.world, Some("Setup2")), Kind::WireEdm);
    assert_eq!(machine::kind_of_setup(&state.world, Some("Setup1")), Kind::Mill);
    assert!(!crate::operation_state::OperationState::of(&state.world, &contour).misfit);

    // Add an axial Drill operation on Setup2; switching Setup2 to WireEdm asks for Setup2 only.
    run(&mut state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    let (drill_name, drill_tool) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Drill)
        .expect("catalog has a drill");
    run(&mut state, CommandKind::AddTool { name: drill_name.to_owned(), tool: drill_tool });
    crate::actions::add_operation(&mut state, OpType::Drill.ordinal());
    state.drain_actions();
    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    let held = state.mode_prompt.clone().expect("Setup2 now has an op, so it asks");
    assert_eq!(held.question(), "Switch Setup2 to Wire EDM (Sodick ALC400G)?");
    assert_eq!(held.facts.unfit, vec!["Drill1".to_owned()]);
    run(&mut state, CommandKind::ResolveMachineMode(false));

    // A part-in-spindle setup answers through its own door and is not flagged as unfit.
    let holding = camcraft_app::part_in_spindle::Holding { h_register: 255, stick_out: 40.0, collet_od: 30.0 };
    let pis = camcraft_app::commands::SetPartInSpindle::new(&state.world, "Setup2", Some(holding)).expect("part-in-spindle on");
    state.history.execute(&state.world, pis);
    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    let held = state.mode_prompt.clone().expect("Setup2 still asks over its operation");
    assert!(held.facts.unfit.is_empty(), "part-in-spindle setup is not flagged in unfit: {:?}", held.facts.unfit);
    run(&mut state, CommandKind::ResolveMachineMode(false));

    // Setup1 becomes active again: Contour1 misfits WireEdm, and Feeds warning skips a misfit.
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    machine_modes::set_machine_mode(&mut state, Kind::WireEdm);
    run(&mut state, CommandKind::ResolveMachineMode(true));
    let os = crate::operation_state::OperationState::of(&state.world, &contour);
    assert!(os.misfit);
    assert!(super::op_page::feeds_warn(Some(&os)).is_none(), "a machine misfit is not a tool problem");
}

#[test]
fn plasma_cutting_mode_shows_the_plasma_profile_and_switching_back_restores_the_mill() {
    let plasma = OpType::PlasmaProfile.ordinal();
    let mut state = State::new();
    run(&mut state, CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    run(&mut state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    run(&mut state, CommandKind::AddTool {
        name: "PT-KERF-150".into(),
        tool: camcraft_app::tools::torch_tool(1.5),
    });
    assert_eq!(machine::kind_of(&state.world), Kind::Mill);
    assert!(!panes::enabled(Cmd::Create(plasma), &state), "no plasma cell on a mill");

    machine_modes::set_machine_mode(&mut state, Kind::Plasma);
    state.drain_actions();
    assert_eq!(machine::kind_of(&state.world), Kind::Plasma);
    let sections: Vec<Section> = ribbon_plan(Kind::Plasma, &[]).into_iter().filter_map(|g| g.section).collect();
    assert_eq!(sections, vec![Section::Plasma], "the plasma section shows");
    assert!(panes::enabled(Cmd::Create(plasma), &state), "Plasma Profile can be created");

    machine_modes::set_machine_mode(&mut state, Kind::Plasma);
    assert!(state.pending.is_empty(), "the mode already running mounts nothing");

    machine_modes::set_machine_mode(&mut state, Kind::Mill);
    state.drain_actions();
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "the mill sections come back");
    assert!(!panes::enabled(Cmd::Create(plasma), &state));

    run(&mut state, CommandKind::Undo);
    assert_eq!(machine::kind_of(&state.world), Kind::Plasma, "one undo: back to plasma");
    run(&mut state, CommandKind::Undo);
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "two undos: back to the mill");
}

#[test]
fn a_kind_with_no_mode_row_says_so_in_the_status_line() {
    // #6885: no mode switches to a waterjet, so the reading is `None`. The tab
    // used to do nothing at all; it now names the gap and mounts nothing - a
    // click that silently changes nothing is the failure this pins.
    let mut state = State::new();
    machine_modes::set_machine_mode(&mut state, Kind::Waterjet);
    assert!(state.mode_prompt.is_none(), "there is no machine to ask about");
    assert!(state.pending.is_empty(), "nothing mounts");
    let status = state.status.to_string();
    assert!(
        status.contains("waterjet cutting") && status.contains("no built-in machine ships"),
        "the status line names the gap: {status}"
    );
    assert_eq!(machine::kind_of(&state.world), Kind::Mill, "the mill stays");
}
