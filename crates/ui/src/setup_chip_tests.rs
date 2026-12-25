//! #329 in the viewport: a plane's Z and the Heights key value both
//! use the shown operation's setup and its work offset. #7909: the key's
//! value is the program Z in that work offset, and its title names it.
//!
//! Provenance: our own test over RS-274 work-offset semantics.

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::egui_app::heights_key;
use crate::interact::height_planes;
use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false, blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::WorkOffset, 25.0),
        cut_z: Height::of(HeightReference::WorkOffset, 19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Place the active setup's one WCS (#342).
fn place(state: &mut State, z: f64) {
    let k = CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 };
    run(state, k);
}

/// A box stock for the ACTIVE setup.
fn stock(state: &mut State) {
    let shape = StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 };
    run(state, CommandKind::SetStock { shape, pos: [0.0; 3], yaw_deg: 0.0 });
}

fn create_in(state: &mut State, setup: &str, name: &str) {
    run(state, CommandKind::ActivateSetup(Some(setup.into())));
    let op = CreateOperation::new(&state.world, name, TOOL, SrcRef::Stock, face());
    state.history.execute(&state.world, op.expect("operation"));
}

/// Setup1 posts at G54 (origin), Setup2 picked G55 placed 2 mm low; one
/// face op in each, every height measured from the work offset.
fn two_setups() -> State {
    let mut state = State::new();
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, TOOL, em).expect("tool"));
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    let names = camcraft_app::setup::names(&state.world);
    assert_eq!(names, ["Setup1", "Setup2"], "two setups");
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    stock(&mut state);
    place(&mut state, 0.0);
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    stock(&mut state);
    place(&mut state, -2.0);
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(1) });
    create_in(&mut state, "Setup1", "F1");
    create_in(&mut state, "Setup2", "F2");
    // Leave the OTHER setup active, so a chip reading the active (or the
    // first) setup instead of the op's own would show the wrong word.
    run(&mut state, CommandKind::ActivateSetup(Some("Setup1".into())));
    state
}

fn show(state: &mut State, name: &str) {
    state.op_ui.name = name.into();
    state.op_ui.tool = TOOL.into();
    state.op_ui.params = face();
    run(state, CommandKind::Select(Some(name.into())));
}

fn clearance_value(state: &State) -> Option<String> {
    heights_key::rows(state).into_iter().find(|row| row.name == "Clearance").map(|row| row.value)
}

fn frame(state: &State) -> Option<String> {
    heights_key::frame_name(state)
}

fn clearance_z(state: &State) -> Option<f64> {
    height_planes(state).into_iter().find(|p| p.name == "Clearance").map(|p| p.z)
}

#[test]
fn the_key_and_planes_read_the_shown_operations_setup() {
    let mut state = two_setups();
    show(&mut state, "F2");
    assert_eq!(clearance_value(&state).as_deref(), Some("25.00 mm"), "25 above G55");
    assert_eq!(frame(&state).as_deref(), Some("G55"));
    assert_eq!(clearance_z(&state), Some(23.0), "the plane stands on Setup2's G55");

    show(&mut state, "F1");
    assert_eq!(clearance_value(&state).as_deref(), Some("25.00 mm"));
    assert_eq!(frame(&state).as_deref(), Some("G54"));
    assert_eq!(clearance_z(&state), Some(25.0), "the plane stands on Setup1's G54");

    // The shown operation still uses Setup1 when Setup2 becomes active.
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    assert_eq!(frame(&state).as_deref(), Some("G54"), "F1 stays at G54");
    assert_eq!(clearance_z(&state), Some(25.0), "F1's plane stays on G54");
}

#[test]
fn a_draft_name_reads_the_active_setup() {
    let mut state = two_setups();
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    state.op_ui.name = "Draft".into();
    assert_eq!(crate::interact::shown_setup(&state).as_deref(), Some("Setup2"), "the active setup");
}
