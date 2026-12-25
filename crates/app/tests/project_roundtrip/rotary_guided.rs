//! Rotary Guided's file grammar (#6462): the `rotary_guided` arm
//! round-trips byte-identically, its optional keys (stepover, retract
//! radius, lateral shift, axial window, stated axis, tangential lead)
//! ride the file only when stated, a file without the kind reads as it
//! always did, and the sane door refuses an inverted window and a lead
//! radius not above 0 at the loader.
//! #7471: the radial stepdown and its cap are additive keys - unset
//! writes neither (an older file opens and resaves byte for byte),
//! stated values read back, and a stepdown that is not above 0, a cap
//! below 1 or a cap with no stepdown in a file is refused at the loader.
//!
//! Provenance: our own file format; nothing of vendor binaries.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::multiaxis::RotaryLead;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn guided(stated: bool) -> OpParams {
    OpParams::RotaryGuided {
        tolerance: 0.02,
        stepover: stated.then_some(0.8),
        clearance_z: Height::fixed(30.0),
        retract_z: stated.then(|| Height::fixed(18.0)),
        feed: 700.0,
        plunge_feed: 150.0,
        climb: !stated,
        lateral_shift: if stated { 1.5 } else { 0.0 },
        axial_window: stated.then_some([-12.5, 40.0]),
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 45.0,
        pass_lead: if stated { RotaryLead::Tangential { radius: 2.25 } } else { RotaryLead::None },
        stated_axis: stated.then_some([1.0, 0.0, 0.0]),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    }
}

fn doc() -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let part = cube(Point3::new(-20.0, -5.0, -5.0), Point3::new(20.0, 5.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    for (name, stated) in [("RG1", true), ("RG2", false)] {
        let op = CreateOperation::new(&world, name, "BN-0600", SrcRef::Entity("part".into()), guided(stated));
        h.execute(&world, op.expect("create"));
    }
    world
}

fn params(world: &World, name: &str) -> OpParams {
    let e = model::find_by_name(world, name).expect("op");
    model::operation_of(world, &e).expect("operation").params
}

#[test]
fn the_rotary_guided_arm_round_trips_and_writes_only_what_is_stated() {
    let world = doc();
    let first = project::save_text(&world).expect("save");
    let world2 = new_world();
    project::open(&world2, &first).expect("the rotary_guided arm reads");
    assert_eq!(params(&world2, "RG1"), guided(true), "every stated number reads back");
    assert_eq!(params(&world2, "RG2"), guided(false), "every default reads back");
    let second = project::save_text(&world2).expect("resave");
    assert_eq!(first, second, "the arm round-trips byte-identically");
    assert_eq!(first.matches("\"rotary_guided\"").count(), 2, "{first}");
    for key in ["\"stepover\"", "\"retract_z\"", "\"lateral_shift\"", "\"axial_window\"", "\"stated_axis\"", "\"pass_lead\""] {
        assert_eq!(first.matches(key).count(), 1, "{key} rides only where stated: {first}");
    }
    // The sane door at the loader: a window whose start is past its
    // end is refused by name, never machined as an empty area.
    let bad = first.replacen("-12.5", "60.0", 1);
    assert_ne!(bad, first, "the fixture states the window start");
    assert!(matches!(project::open(&new_world(), &bad), Err(ProjectError::Corrupt(_))), "an inverted window must not load");
    // #6762 part 2: a lead radius not above 0 is refused by name.
    let bad = first.replacen("2.25", "0.0", 1);
    assert_ne!(bad, first, "the fixture states the lead radius");
    let Err(ProjectError::Corrupt(why)) = project::open(&new_world(), &bad) else {
        panic!("a 0 mm lead radius must not load");
    };
    assert!(why.contains("tangential lead radius"), "{why}");
}

fn with_ladder(world: &World, name: &str, stepdown: Option<f64>, max: Option<u32>) {
    let mut p = params(world, name);
    let OpParams::RotaryGuided { stepdown: s, max_passes: m, .. } = &mut p else { unreachable!("Rotary Guided") };
    (*s, *m) = (stepdown, max);
    let mut h = History::default();
    h.execute(world, camcraft_app::commands::EditOperationParams::new(world, name, p).expect("edit"));
}

fn ladder_of(world: &World, name: &str) -> (Option<f64>, Option<u32>) {
    match params(world, name) {
        OpParams::RotaryGuided { stepdown, max_passes, .. } => (stepdown, max_passes),
        other => panic!("Rotary Guided, got {other:?}"),
    }
}

#[test]
fn no_stepdown_writes_no_key_and_a_stated_one_reads_back() {
    let bare = project::save_text(&doc()).expect("save");
    assert!(!bare.contains("\"stepdown\"") && !bare.contains("\"max_passes\""), "unset writes no key: {bare}");
    let world = doc();
    with_ladder(&world, "RG1", Some(1.25), Some(6));
    with_ladder(&world, "RG2", Some(0.5), None);
    let set = project::save_text(&world).expect("save");
    assert!(set.contains("\"stepdown\": 1.25") && set.contains("\"max_passes\": 6"), "{set}");
    assert_eq!(set.matches("\"max_passes\"").count(), 1, "an unset cap writes no key: {set}");
    let w = new_world();
    project::open(&w, &set).expect("open");
    assert_eq!(ladder_of(&w, "RG1"), (Some(1.25), Some(6)));
    assert_eq!(ladder_of(&w, "RG2"), (Some(0.5), None));
    assert_eq!(project::save_text(&w).expect("resave"), set, "byte for byte");
    for bad in [
        set.replacen("\"stepdown\": 1.25", "\"stepdown\": -1.25", 1),
        set.replacen("\"stepdown\": 1.25", "\"stepdown\": 0.0", 1),
        set.replacen("\"max_passes\": 6", "\"max_passes\": 0", 1),
        // A cap with no stepdown caps nothing: refused, never kept silent.
        set.replacen("\"stepdown\": 1.25,", "", 1),
    ] {
        assert_ne!(bad, set, "the fixture states the value the case changes");
        assert!(matches!(project::open(&new_world(), &bad), Err(ProjectError::Corrupt(_))), "must not load: {bad}");
    }
}

#[test]
fn a_file_from_before_the_stepdown_opens_with_none_and_resaves_without_the_keys() {
    // The pre-#7409 Rotary Guided project (written before the keys
    // existed): it opens with no stepdown and no cap, its resave names
    // neither key, and that resave opens and saves again byte for byte.
    let old = include_str!("../fixtures/rotary_guided_pre_7409.camproj");
    let w = new_world();
    project::open(&w, old).expect("the older file opens");
    assert_eq!(ladder_of(&w, "OP"), (None, None), "an older file has no stepdown");
    let resaved = project::save_text(&w).expect("resave");
    assert!(!resaved.contains("\"stepdown\"") && !resaved.contains("\"max_passes\""), "{resaved}");
    // The op's own keys resave as the older build wrote them, key for
    // key and number for number (the layout is the saver's, so the
    // values are compared, not the bytes).
    let arm = |text: &str| -> serde_json::Value {
        let v: serde_json::Value = serde_json::from_str(text).expect("json");
        let op = v["entities"].as_array().expect("entities").iter().find(|e| e["name"] == "OP").expect("OP").clone();
        op["operation"]["params"]["rotary_guided"].clone()
    };
    assert!(arm(old).is_object(), "the fixture's arm: {}", arm(old));
    assert_eq!(arm(&resaved), arm(old), "the rotary_guided keys resave unchanged");
    let w2 = new_world();
    project::open(&w2, &resaved).expect("reopen");
    assert_eq!(project::save_text(&w2).expect("resave again"), resaved, "byte for byte");
}
