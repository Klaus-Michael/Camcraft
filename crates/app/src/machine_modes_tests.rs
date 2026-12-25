//! #6885: the mode table and the mode-switch findings are app law. Every
//! kind with a shipped machine names its mode row, the findings name each
//! operation that the new machine does not run and the post that does not
//! serve it, and the findings agree with the law the post itself refuses
//! on - so the ribbon's prompt and MCP `load_machine` never report two
//! different answers.
//!
//! Provenance: our own tests over our own mode table and command layer; no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use crate::commands::{AddTool, CreateOperation, CreateSetup, History, ImportModel, LoadMachine, SelectPost, SetPartInSpindle, SetSetupPost, SetStock};
use crate::geometry::{Point3, cube};
use crate::machine::Kind;
use crate::machine::library;
use crate::operation::{Carried, Height, OpType, SrcRef};
use crate::schema::PostRef;
use crate::stock::StockShape;
use crate::tools::{ToolKind, catalog};

use super::{MACHINE_MODES, SwitchFindings, mode_row, post_mismatch, switch_findings};

/// The heights and feeds a seeded operation needs; the findings law reads
/// only the operation's kind, so the numbers are plain defaults.
fn carried() -> Carried {
    Carried {
        feed: 400.0,
        plunge: 100.0,
        climb: true,
        clearance: Height::fixed(25.0),
        stepover: 2.0,
        stepdown: 1.0,
        top: Height::fixed(10.0),
        bottom: Height::fixed(0.0),
        retract: Height::fixed(20.0),
        tilt: None,
    }
}

/// A document with Setup1, a box stock, one catalog tool of `tool` and one
/// seeded operation of `ty` on that stock - the smallest document a mode
/// switch can leave unfit. Returns the history too, so a test can mount a
/// machine.
fn document_with(ty: OpType, tool: ToolKind) -> (World, History) {
    let world = crate::world::new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(60.0, 60.0, 30.0))));
    history.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, Default::default()).expect("a box stock"),
    );
    let (tool_name, tool) = catalog().into_iter().find(|(_, t)| t.kind == tool).expect("a catalog tool of that kind");
    history.execute(&world, AddTool::new(&world, tool_name, tool).expect("the tool"));
    let params = (ty.info().seed)(&carried());
    let name = format!("{}1", ty.info().label);
    history.execute(&world, CreateOperation::new(&world, &name, tool_name, SrcRef::Stock, params).expect("an operation"));
    (world, history)
}

/// The Face document the findings tests read.
fn document_with_a_face() -> (World, History) {
    document_with(OpType::Face, ToolKind::EndMill)
}

fn operation_entity(world: &World, name: &str) -> flecs_ecs::prelude::Entity {
    crate::setup::operation_order(world)
        .into_iter()
        .find_map(|(n, e)| (n == name).then_some(e))
        .expect("the operation is in the program")
}

/// #6885: a kind whose machine ships has a mode row - the table is the one
/// home of the ribbon's modes, so a shipped machine that no mode reaches is
/// a user-visible gap, never a quiet absence.
#[test]
fn every_kind_with_a_shipped_machine_has_a_mode_row() {
    let shipped: Vec<Kind> = library::builtins().iter().filter_map(|e| e.kind).collect();
    assert!(shipped.contains(&Kind::Plasma), "the Tormach 1300PL ships");
    assert!(shipped.contains(&Kind::SinkerEdm), "the sinker EDM template ships (#1135)");
    for kind in shipped {
        assert!(mode_row(kind).is_some(), "{kind:?} has a shipped machine but no mode row");
    }
}

/// #6885: every row mounts a shipped machine of its own kind, so a mode
/// switch can never mount a machine the library does not have.
#[test]
fn every_mode_row_mounts_a_shipped_machine_of_its_own_kind() {
    let shipped = library::builtins();
    for (kind, caption, name) in MACHINE_MODES {
        let entry = shipped.iter().find(|e| e.name == name);
        assert_eq!(entry.and_then(|e| e.kind), Some(kind), "'{caption}' must mount the built-in '{name}' of its own kind");
    }
}

/// #6885: no mode row for a kind with no shipped machine. The waterjet kind
/// has none, so a caller reads `None` instead of guessing a caption and a
/// machine that do not exist.
#[test]
fn a_kind_with_no_shipped_machine_has_no_mode_row() {
    assert!(mode_row(Kind::Waterjet).is_none(), "no waterjet machine ships, so no mode mounts one");
    assert_eq!(
        mode_row(Kind::WireEdm).map(|(_, caption, machine)| (caption, machine)),
        Some(("Wire EDM", "Sodick ALC400G"))
    );
}

/// #6885: the central reading. A Face operation on a mill cannot run on a
/// turning machine, and the default mill post does not serve one - both land
/// in the findings, from the one function that the prompt and MCP read.
#[test]
fn switch_findings_names_each_operation_the_new_machine_cannot_run() {
    let (world, _history) = document_with_a_face();
    let findings = switch_findings(&world, Kind::Lathe, None);
    assert_eq!(findings.affected, 1, "the switch moves the one Face operation");
    assert_eq!(findings.unfit, vec!["Face1".to_owned()], "a Face operation does not run on a lathe");
    assert_eq!(findings.post.as_deref(), Some("Fanuc"), "the default mill post does not serve a lathe");
    assert_eq!(findings.target, None);
    assert_eq!(findings.kind, Kind::Lathe);
    assert!(!findings.fits(), "an unfit operation is never a fit");
}

/// #6885: a machine that runs the operation and a post that serves it report
/// nothing - the findings must not warn on a good switch, or a user learns to
/// click through the prompt.
#[test]
fn switch_findings_is_empty_when_the_machine_and_post_fit() {
    let (world, _history) = document_with_a_face();
    let findings = switch_findings(&world, Kind::Mill, None);
    assert_eq!(findings.affected, 1, "the switch still moves the operation");
    assert!(findings.unfit.is_empty(), "{:?}", findings.unfit);
    assert_eq!(findings.post, None);
    assert!(findings.fits());
    assert!(findings.lines().is_empty(), "{:?}", findings.lines());
}

/// #6885: the words are app law too. The prompt and the MCP reply show these
/// exact lines, so a copy that drifts is a failure here.
#[test]
fn switch_findings_lists_the_findings_in_words() {
    let (world, _history) = document_with_a_face();
    assert_eq!(
        switch_findings(&world, Kind::Lathe, None).lines(),
        vec![
            "1 operation does not fit this machine: Face1".to_owned(),
            "The post Fanuc does not serve a turning machine".to_owned(),
        ]
    );
    // More than one operation reads "N operations", not the singular twice.
    let two = SwitchFindings {
        kind: Kind::Lathe,
        target: None,
        affected: 2,
        unfit: vec!["A".to_owned(), "B".to_owned()],
        post: None,
    };
    assert_eq!(two.lines(), vec!["2 operations do not fit this machine: A, B".to_owned()]);
}

/// #6885: the switch reads only the operations of its target. A setup with
/// no operations is never asked about, and the operations of another setup
/// are none of its business (#5489's scope law).
#[test]
fn switch_findings_counts_only_the_operations_its_target_moves() {
    let (world, mut history) = document_with_a_face();
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let own = crate::model::operation_of(&world, &operation_entity(&world, "Face1")).and_then(|op| op.setup);
    assert_eq!(own.as_deref(), Some("Setup1"), "the Face operation joined Setup1");

    let elsewhere = switch_findings(&world, Kind::Lathe, Some("Setup2"));
    assert_eq!(elsewhere.affected, 0, "the Face operation is not Setup2's");
    assert!(elsewhere.unfit.is_empty(), "{:?}", elsewhere.unfit);
    assert_eq!(elsewhere.target.as_deref(), Some("Setup2"));

    let own_setup = switch_findings(&world, Kind::Lathe, Some("Setup1"));
    assert_eq!(own_setup.affected, 1, "the Face operation is the switch's when its own setup is");
    assert_eq!(own_setup.unfit, vec!["Face1".to_owned()]);
}

/// #6885: a part-in-spindle setup answers through its own door
/// (`part_in_spindle`), so the findings do not flag its operations - the same
/// reading that `posting_family::misfit` takes (#3406).
#[test]
fn a_part_in_spindle_setup_is_not_flagged_unfit() {
    // A part-in-spindle setup runs turning work and an on-centre Drill, so a
    // seeded Drill is the operation that this law can hold either way.
    let (world, mut history) = document_with(OpType::Drill, ToolKind::Drill);
    assert_eq!(switch_findings(&world, Kind::WireEdm, Some("Setup1")).unfit, vec!["Drill1".to_owned()]);

    let holding = crate::part_in_spindle::Holding { h_register: 255, stick_out: 40.0, collet_od: 30.0 };
    let on = SetPartInSpindle::new(&world, "Setup1", Some(holding)).expect("part-in-spindle on");
    history.execute(&world, on);
    let findings = switch_findings(&world, Kind::WireEdm, Some("Setup1"));
    assert_eq!(findings.affected, 1, "the operation still moves with its setup");
    assert!(findings.unfit.is_empty(), "a part-in-spindle setup answers through its own door: {:?}", findings.unfit);
}

/// #6885: the findings and the post must not disagree. Once the machine is
/// mounted, the post's own law refuses exactly the operation that the
/// findings named - the audit's assumption ("the post refuses misfit
/// operations, so no unsafe program follows") is pinned here, not assumed.
#[test]
fn the_findings_name_the_operations_the_post_refuses() {
    let (world, mut history) = document_with_a_face();
    let predicted = switch_findings(&world, Kind::Lathe, None);
    assert_eq!(predicted.unfit, vec!["Face1".to_owned()]);

    history.execute(&world, LoadMachine::builtin(&world, "Lathe").expect("the shipped lathe"));
    assert_eq!(crate::machine::kind_of(&world), Kind::Lathe, "the switch mounted a lathe");
    let mut refused: Vec<String> = Vec::new();
    for (name, entity) in crate::setup::operation_order(&world) {
        if let Some(why) = crate::posting_family::misfit(&world, &entity) {
            refused.push(format!("{name}: {why}"));
        }
    }
    assert_eq!(refused.len(), 1, "the post's own law refuses the same one operation: {refused:?}");
    assert!(refused[0].contains("a Face operation cannot run on its setup's turning machine"), "{refused:?}");
    // The status chip's reading agrees: the mill post still does not serve a lathe.
    assert_eq!(post_mismatch(&world).map(|(p, _)| p).as_deref(), Some("Fanuc"));
}

/// #7917: the post in the findings is the post of the setup that the switch
/// edits. Setup1 posts with a mill post and Setup2 (active) with a lathe post,
/// so the active setup's post gives the wrong answer for Setup1 in each
/// direction: a miss on a lathe, a false warning on a mill. Setup3 has no post
/// of its own, so it is judged by the document's.
#[test]
fn switch_findings_judges_the_post_of_the_setup_it_edits() {
    let (world, mut history) = document_with_a_face();
    let document_post = PostRef::Named("Tormach PathPilot".to_owned());
    history.execute(&world, SelectPost::new(&world, document_post).expect("a shipped post"));
    history.execute(&world, CreateSetup::new(&world, Some("Setup3"), None).expect("Setup3"));
    history.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    for (setup, post) in [("Setup1", "Haas"), ("Setup2", "Fanuc Lathe")] {
        let pick = SetSetupPost::new(&world, setup, Some(PostRef::Named(post.to_owned()))).expect("a shipped post");
        history.execute(&world, pick);
    }
    assert_eq!(crate::setup::active(&world).as_deref(), Some("Setup2"), "the switch names a setup that is not active");

    let post = |kind, target| switch_findings(&world, kind, target).post;
    assert_eq!(post(Kind::Lathe, Some("Setup1")).as_deref(), Some("Haas"), "Setup1's mill post does not serve a lathe");
    assert_eq!(post(Kind::Mill, Some("Setup1")), None, "Setup1's mill post serves a mill");
    assert_eq!(post(Kind::Lathe, Some("Setup2")), None, "Setup2's lathe post serves a lathe");
    assert_eq!(post(Kind::Mill, Some("Setup2")).as_deref(), Some("Fanuc Lathe"), "Setup2's lathe post does not serve a mill");
    assert_eq!(crate::setup_mount::own_post(&world, Some("Setup3")), None, "Setup3 follows the document's post");
    assert_eq!(post(Kind::Lathe, Some("Setup3")).as_deref(), Some("Tormach PathPilot"), "the document's mill post does not serve a lathe");
    assert_eq!(post(Kind::Mill, Some("Setup3")), None, "the document's mill post serves a mill");
    // A switch that names no setup, and the status chip, still read the active setup.
    assert_eq!(post(Kind::Mill, None).as_deref(), Some("Fanuc Lathe"));
    assert_eq!(post_mismatch(&world), Some(("Fanuc Lathe".to_owned(), Kind::Mill)));
}
