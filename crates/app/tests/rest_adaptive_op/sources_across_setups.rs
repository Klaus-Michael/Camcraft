//! #6386: the earlier operations named for a rest reading follow the rest
//! chain across setups: an earlier setup's cutting operation is named when
//! its body is carried into the consumer's setup, never when the consumer
//! starts from its own block, and a carry that is refused is a refusal.
//! Provenance: our own fixtures; no vendor material consulted.
//!
//! Gate map (#6386): covers app::rest (rest_sources, rest::sources).
//! Joins the `rest_adaptive_op` suite (rest_across_setups.rs would pass 400 lines).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupMachine,
    SetSetupRelative, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::rest::{REST_CARRY_REFUSAL, rest_sources};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn face(world: &World, h: &mut History, name: &str, generate: bool) {
    let p = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(16.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, name, "EM-0400-2FL", SrcRef::Entity("plate".into()), p).expect("create"));
    if generate {
        h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    }
}

/// Setup1 holds "Cut1" (generated) and "Idle1" (never generated); Setup2
/// holds the consumer "Rest2". `second` places Setup2 ("link" carries the
/// body, "turn" carries it through 30 degrees (#5435), "machine" turns it
/// so and puts Setup2 on another machine, which refuses the carry (#404),
/// anything else clips).
fn program(second: &str) -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    face(&world, &mut h, "Idle1", false);
    face(&world, &mut h, "Cut1", true);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    match second {
        "link" => h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as")),
        "turn" => h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 30.0]).expect("30 degrees")),
        "machine" => {
            h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [0.0, 0.0, 30.0]).expect("30 degrees"));
            h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("Setup2's own machine"));
        }
        _ => {}
    }
    face(&world, &mut h, "Rest2", false);
    world
}

#[test]
fn a_carried_setup_names_the_cutting_operations_of_the_earlier_setup_only() {
    let world = program("link");
    let got = rest_sources(&world, "Rest2", Some("Setup2")).expect("a carried chain reads");
    assert_eq!(got, ["Cut1"], "the cutting op of Setup1 is a source, the never generated one is not");
}

#[test]
fn a_setup_with_its_own_block_names_nothing_of_the_earlier_setup() {
    let world = program("clip");
    assert_eq!(rest_sources(&world, "Rest2", Some("Setup2")), Ok(Vec::new()), "the clip starts from its own block");
}

#[test]
fn a_refused_carry_is_a_refusal_not_a_list() {
    let turned = program("turn");
    assert_eq!(rest_sources(&turned, "Rest2", Some("Setup2")), Ok(vec!["Cut1".to_owned()]), "a 30 degree turn carries");
    let world = program("machine");
    let why = rest_sources(&world, "Rest2", Some("Setup2")).expect_err("the carry is refused");
    assert!(why.starts_with(REST_CARRY_REFUSAL), "{why}");
    assert_eq!(camcraft_app::rest::carry_refusal(&world, "Rest2", Some("Setup2")), Some(why), "the generator's own refusal");
}
