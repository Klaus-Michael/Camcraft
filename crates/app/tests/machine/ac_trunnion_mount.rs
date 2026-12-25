//! #1973 with a setup's trunnion mount (#5007): a setup that states where
//! the A pivot stands and which point G54 is set on. The pivot and the
//! datum move the whole trunnion and the posted X Y Z, never the work
//! against the A and C lines, so the track and the lines stay as they
//! are. The spindle nose is another matter: the file states its height
//! over the A line with the line at the file's own pivot, so a setup
//! pivot standing higher brings the work closer to the retracted tool.
//! A mount the setup cannot resolve is named not judged, never clear.
//! Provenance: our own tests over our own commands and the invented
//! trunnion of `ac_trunnion_swing` (round numbers, vendor "Camcraft");
//! rigid motion about fixed lines.
//!
//! Gate map (M4.4): covers app::fixture (turning_chain_of), app::posting (index_swing, swing_chain, verification_gate), app::setup_trunnion.

use camcraft_app::commands::{CreateSetup, History, SetSetupTrunnion};
use camcraft_app::machine::Machine;
use camcraft_app::posting::index_swing::MARGIN_MM;
use camcraft_app::posting::verification_gate;
use camcraft_app::setup_trunnion::WorkDatum;
use flecs_ecs::prelude::World;

use super::ac_trunnion_ops::{chain_of, doc as tilted_doc};
use super::ac_trunnion_swing::{doc as swing_doc, lines, machine, swept};

const OFFSET: Option<[f64; 3]> = Some([0.0, 0.0, -40.0]);
/// The test trunnion's own A pivot (machine mm).
const FILE_PIVOT: [f64; 3] = [0.0, 0.0, -200.0];

/// State the mount on the document's setup (made from the document on
/// the first call: a document with no setup becomes its first one).
fn mount(world: &World, pivot: Option<[f64; 3]>, datum: Option<WorkDatum>) {
    let mut h = History::default();
    if camcraft_app::setup::effective(world, None).is_none() {
        h.execute(world, CreateSetup::new(world, None, None).expect("the first setup"));
    }
    let setup = camcraft_app::setup::effective(world, None).expect("the document's setup");
    let cmd = SetSetupTrunnion::new(world, &setup, pivot, datum).expect("a mount the command takes");
    h.execute(world, cmd);
}

/// The test trunnion with no `A.pivot` in its file.
fn unpivoted() -> Machine {
    let mut m = machine(300.0, OFFSET);
    for a in m.axes.iter_mut().filter(|a| a.name == "A") {
        a.pivot = None;
    }
    m
}

#[test]
fn a_stated_pivot_and_datum_leave_the_track_and_the_lines_as_they_are() {
    let world = tilted_doc(machine(300.0, OFFSET), Some((-30.0, 0.0)));
    let before = chain_of(&world).2.expect("a chain");
    assert!(!before.track.is_empty(), "the tilted cut is tracked");
    // The trunnion bolted 50 mm along X, 30 mm toward -Y and 12 mm lower,
    // G54 set on the A pivot.
    mount(&world, Some([50.0, -30.0, -212.0]), Some(WorkDatum::APivot));
    let after = chain_of(&world).2.expect("a chain under the mount");
    assert_eq!(after.links, before.links, "the lines stand where they stood from the work");
    assert_eq!(after.track, before.track, "the post solves the same joints");
}

#[test]
fn a_mount_the_setup_cannot_resolve_leaves_the_track_not_judged() {
    // No pivot in the file or the setup: the datum cannot be placed.
    let world = tilted_doc(unpivoted(), Some((-30.0, 0.0)));
    assert!(chain_of(&world).2.is_some(), "without a mount the chain is judged");
    mount(&world, None, Some(WorkDatum::PartWcs));
    let e = camcraft_app::model::find_by_name(&world, "SLOT").expect("the op");
    let op = camcraft_app::model::operation_of(&world, &e).expect("an op");
    let path = camcraft_app::model::toolpath_of(&world, &e).expect("a path").path;
    let why = camcraft_app::fixture::turning_chain_of(&world, &e, &op, &path).expect_err("never read as clear");
    assert!(why.starts_with("the trunnion track is not judged: "), "{why}");
    assert!(why.contains("A pivot"), "{why}");
}

#[test]
fn a_setup_pivot_standing_higher_brings_the_work_to_the_retracted_tool() {
    let r = swept();
    // 4 mm outside the margin at the file's pivot: clear.
    let len = 200.0 - r - MARGIN_MM - 4.0;
    let world = swing_doc(machine(300.0, OFFSET), len);
    assert!(lines(&world, "index turns the work").is_empty(), "{:?}", verification_gate(&world));
    // The same pivot stated by the setup changes nothing.
    mount(&world, Some(FILE_PIVOT), None);
    assert!(lines(&world, "index turns the work").is_empty(), "{:?}", verification_gate(&world));
    // 8 mm higher: the line is 8 mm nearer the nose, the tool 4 mm inside the margin.
    mount(&world, Some([0.0, 0.0, -192.0]), None);
    let swing = lines(&world, "index turns the work");
    assert_eq!(swing.len(), 1, "{:?}", verification_gate(&world));
    assert!(swing[0].starts_with("SLOT: the A0.000 index turns the work under the tool"), "{}", swing[0]);
    // Moved along X and Y only: the height over the line is the file's.
    mount(&world, Some([60.0, 25.0, -200.0]), None);
    assert!(lines(&world, "index turns the work").is_empty(), "{:?}", verification_gate(&world));
}

#[test]
fn a_setup_pivot_standing_lower_never_loosens_the_machine_nose() {
    // 4 mm inside the margin at the file's pivot: refused.
    let len = 200.0 - swept() - MARGIN_MM + 4.0;
    let world = swing_doc(machine(300.0, OFFSET), len);
    assert_eq!(lines(&world, "index turns the work").len(), 1, "{:?}", verification_gate(&world));
    // 8 mm lower: still refused - a stated pivot never loosens the file's figure.
    mount(&world, Some([0.0, 0.0, -208.0]), None);
    assert_eq!(lines(&world, "index turns the work").len(), 1, "{:?}", verification_gate(&world));
}

#[test]
fn a_setup_pivot_on_a_file_that_states_none_is_named_not_judged() {
    let world = swing_doc(unpivoted(), 200.0 - swept() - MARGIN_MM - 4.0);
    assert!(lines(&world, "index turns the work").is_empty(), "{:?}", verification_gate(&world));
    mount(&world, Some([0.0, 0.0, -200.0]), None);
    let named = lines(&world, "states no A.pivot");
    assert_eq!(named.len(), 1, "{:?}", verification_gate(&world));
    assert!(named[0].starts_with("SLOT: the setup states the trunnion A pivot"), "{}", named[0]);
    assert!(named[0].ends_with("its index swing is not judged, so the post is refused"), "{}", named[0]);
}
