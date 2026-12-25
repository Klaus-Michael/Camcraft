//! Rotary Flow's tangential lead in the file (#6762 part 1b): the
//! `pass_lead` key (`{"tangential": {"radius": r}}`, Rotary Guided's
//! shape) rides the `rotary_flow` arm only when a lead is on, so a
//! lead-off op - every older file - writes no key and resaves byte
//! for byte; a lead round-trips; the loader refuses a radius not above
//! 0 by name.
//!
//! Provenance: our own file format; nothing of vendor binaries.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::multiaxis::{RotaryLead, RotaryLinkStyle};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn flow(lead: RotaryLead) -> OpParams {
    OpParams::RotaryFlow {
        tolerance: 0.02,
        stepover: None,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        feed: 700.0,
        plunge_feed: 150.0,
        climb: true,
        link_style: RotaryLinkStyle::Lift,
        lateral_shift: 0.0,
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 45.0,
        pass_lead: lead,
        stated_axis: None,
    }
}

fn doc(lead: RotaryLead) -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let part = cube(Point3::new(-20.0, -5.0, -5.0), Point3::new(20.0, 5.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    h.execute(&world, CreateOperation::new(&world, "RF", "BN-0600", SrcRef::Entity("part".into()), flow(lead)).expect("create"));
    world
}

fn params(world: &World) -> OpParams {
    let e = model::find_by_name(world, "RF").expect("op");
    model::operation_of(world, &e).expect("operation").params
}

fn round_trip(lead: RotaryLead) -> String {
    let first = project::save_text(&doc(lead)).expect("save");
    let world2 = new_world();
    project::open(&world2, &first).expect("the rotary_flow arm reads");
    assert_eq!(params(&world2), flow(lead), "the lead reads back");
    assert_eq!(project::save_text(&world2).expect("resave"), first, "the arm round-trips byte-identically");
    first
}

#[test]
fn the_lead_off_writes_no_key_and_resaves_byte_identically() {
    let off = round_trip(RotaryLead::None);
    assert_eq!(off.matches("\"rotary_flow\"").count(), 1, "{off}");
    assert!(!off.contains("pass_lead"), "the lead off adds no key: {off}");
}

#[test]
fn the_lead_round_trips_as_its_key_and_the_loader_refuses_a_bad_radius() {
    let on = round_trip(RotaryLead::Tangential { radius: 2.25 });
    let key = on.find("\"pass_lead\"").unwrap_or_else(|| panic!("the lead rides the file: {on}"));
    let tail: String = on[key..].chars().filter(|c| !c.is_whitespace()).take(48).collect();
    assert!(tail.starts_with("\"pass_lead\":{\"tangential\":{\"radius\":2.25}}"), "Rotary Guided's key shape: {tail}");
    let bad = on.replacen("2.25", "0.0", 1);
    assert_ne!(bad, on, "the fixture states the lead radius");
    let Err(ProjectError::Corrupt(why)) = project::open(&new_world(), &bad) else {
        panic!("a 0 mm lead radius must not load");
    };
    assert!(why.contains("Rotary Flow") && why.contains("tangential lead radius"), "{why}");
}
