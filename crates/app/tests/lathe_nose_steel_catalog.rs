//! Issue #8352 on the catalog's groove-part-off job: the part-off
//! blade's cutting footprint against a 3-jaw chuck, judged at the post,
//! and a blade whose footprint cannot be built refused at generation.
//!
//! Gate map (M4.4): covers camcraft_app::operation::turning_pick_steel
//! (`footprint_hits`) and camcraft_app::operation::generate (the
//! footprint's refusal).
//! Lane shape (M4.4): all tests here run in seconds.
//!
//! Provenance: our own catalog job (examples/catalog/turning); no vendor
//! material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::accessory::chuck::Grip;
use camcraft_app::accessory::{Accessory, JawChuck};
use camcraft_app::commands::{AccessoryPlacement, GenerateOperation, History, InsertAccessory};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::model;
use camcraft_app::posting;
use camcraft_app::schema::{Location, ToolDef};
use camcraft_app::world::new_world;

const UNJUDGED: &str = "the turning tool's cutting footprint cannot be judged against the fixtures";

fn post(world: &World, tag: &str) -> Result<(), String> {
    let out = std::env::temp_dir().join(format!("camcraft-nose-8352-{tag}-{}.nc", std::process::id()));
    let r = posting::post_setup(world, &out).map(|_| ());
    let _ = std::fs::remove_file(&out);
    r
}

/// The catalog's groove-part-off job with a 3-jaw chuck gripping its
/// 30 mm bar, the jaws ending `gap` mm below the part's end face z 15
/// (the part-off plane), every op regenerated, then posted.
fn part_off_with_jaws(gap: f64) -> Result<(), String> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/turning/groove-part-off");
    let world = new_world();
    camcraft_app::project::load_noted(&world, &dir.join("groove-part-off.camproj")).expect("the catalog job opens");
    insert_part_off_jaws(&world, gap);
    let mut history = History::default();
    for (name, _) in camcraft_app::setup::operation_order(&world) {
        history.execute(&world, GenerateOperation::new(&world, &name).expect("regenerate"));
    }
    post(&world, &format!("part-off-{}", (gap * 10.0).round()))
}

/// A 3-jaw chuck gripping the groove-part-off job's 30 mm bar, its jaws
/// ending `gap` mm below the part's end face z 15.
fn insert_part_off_jaws(world: &World, gap: f64) {
    let part = model::find_by_name(world, "groove-part-off").expect("part");
    let face = model::entity_world_aabb(world, &part).expect("box").min.z;
    assert!((face - 15.0).abs() < 1e-6, "the part's end face: {face}");
    let mut history = History::default();
    let chuck = Accessory::ThreeJawChuck(JawChuck {
        body_diameter: 106.0,
        body_length: 30.0,
        bore_diameter: 13.5,
        grip_diameter: 30.0,
        jaw_length: 12.0,
        jaw_width: 10.0,
        jaw_height: 6.0,
        grip: Grip::Outside,
        step_height: 0.0,
        step_depth: 0.0,
    });
    let at = Location { pos: Point3::new(0.0, 0.0, face - gap - 6.0), rot: IDENTITY_Q };
    history.execute(world, InsertAccessory::new(world, &chuck, None, AccessoryPlacement::At(at)).expect("a sane chuck"));
}

#[test]
fn a_part_off_blade_that_runs_into_the_jaws_blocks_the_post() {
    // The 3 mm blade's kerf runs z 12..15: jaws ending 1.5 mm below the
    // part-off plane are cut into; 5 mm below they are clear.
    let e = part_off_with_jaws(1.5).expect_err("the part-off blade ran into the jaws and posted");
    assert!(e.contains("post blocked") && e.contains("strikes a fixture"), "{e}");
    part_off_with_jaws(5.0).expect("jaws 5 mm below the part-off plane post");
}

#[test]
fn a_footprint_that_cannot_be_judged_is_refused_at_generation() {
    // The catalog groove-part-off job, opened unchanged, then its GT-0300
    // blade's corner set in the world from 0 to 2, more than half the
    // 3 mm blade. No door sees that record (the doors' own blade rule is
    // #8424's), so it stands for a rack rule and the field's profile that
    // drift apart. With no steel every op generates. With jaws 5 mm below
    // the part-off plane, the blade's footprint cannot be built, so
    // generation refuses each op by name, never as clear.
    let open = || {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/catalog/turning/groove-part-off");
        let world = new_world();
        camcraft_app::project::load_noted(&world, &dir.join("groove-part-off.camproj")).expect("the catalog job opens");
        let e = model::find_by_name(&world, "GT-0300").expect("the blade");
        let mut tool = model::tool_of(&world, &e).expect("the blade's record");
        assert_eq!(tool.corner_r, 0.0, "the catalog blade's corner");
        tool.corner_r = 2.0;
        let number = model::tool_number_of(&world, &e);
        e.entity_view(&world).set(ToolDef { tool, number });
        world
    };
    let world = open();
    let ops: Vec<String> = camcraft_app::setup::operation_order(&world).into_iter().map(|(name, _)| name).collect();
    assert_eq!(ops.len(), 3, "{ops:?}");
    for name in &ops {
        GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name} with no steel: {e:?}"));
    }
    let world = open();
    insert_part_off_jaws(&world, 5.0);
    for name in &ops {
        let Err(e) = GenerateOperation::new(&world, name) else { panic!("{name}: a footprint that cannot be built generated") };
        let e = format!("{e:?}");
        assert!(e.contains(UNJUDGED) && e.contains("blade corner 2"), "{name}: {e}");
    }
    post(&world, "corner-unjudged").expect_err("an op whose footprint cannot be judged posted");
}
