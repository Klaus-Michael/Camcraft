//! #7511: Rotary Flow's stepdown after an earlier milling operation of
//! its setup, through the document: the generate reads the cached path
//! and the tool of that operation, and the reader is Stale as soon as
//! what it read is no longer the program. The laid bar (`common::rotary_bar`)
//! stands in a blank 4 mm proud of its neck; a Face with a 10 mm end mill
//! takes one side of it down to 6 mm from the axis, upright or held on
//! its side (3+2). Pinned:
//! - after the Face the stepdown skips more moves than alone, and verify
//!   blocks nothing in it that it does not block alone;
//! - a Face that was never generated, a suppressed one, and one moved
//!   behind the stepdown leave the program that the stepdown has alone;
//! - the stepdown is Stale after the Face is generated to another depth,
//!   moved behind, suppressed, deleted, or has a tool of another flute
//!   length;
//! - neither one is read while it is in a pattern folder: the post writes
//!   the folder's copies elsewhere;
//! - while the Face is edited and not generated, the Face is
//!   Stale, and the post refuses either way.
//!
//! Gate map (#7511): covers app::rest, app::operation, motion::multiaxis.
//!
//! Provenance: our own fixtures and engines; nothing from vendor binaries.

mod common;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, DeleteEntity, DeleteTool, EditOperationParams, GenerateOperation, History, ImportModel, ReorderOperation, SetStock,
};
use camcraft_app::geometry::{quat_from_axis_angle, Mesh, Point3};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef, Tilt};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool, ToolKind};
use common::rotary_bar::{band_picks, laid_at, params, Kind};
use flecs_ecs::prelude::World;

fn end_mill() -> Tool {
    let fits = |t: &Tool| t.kind == ToolKind::EndMill && (t.diameter - 10.0).abs() < 1e-9;
    catalog().into_iter().map(|(_, t)| t).find(fits).expect("a 10 mm end mill")
}

/// A Face to 6 mm (`cut`) from the axis along the tool; `side`: the tool
/// lies on its side.
fn face(cut: f64, side: bool) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: side.then_some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] }),
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn flow() -> OpParams {
    let mut p = params(Kind::Flow);
    let OpParams::RotaryFlow { stepdown, .. } = &mut p else { unreachable!("Rotary Flow") };
    *stepdown = Some(1.0);
    p
}

/// The bar in its blank, the two tools, ROUGH (not generated) and OP.
fn document(rough: OpParams) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let ball = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", ball).expect("ball"));
    h.execute(&world, AddTool::new(&world, "MILL", end_mill()).expect("end mill"));
    let loc = Location { pos: Point3::new(2.0, 0.0, 0.0), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 18.0, height: 14.0 }, loc).expect("stock"));
    h.execute(&world, ImportModel::from_mesh("bar", Mesh::from_facets(laid_at(72))));
    h.execute(&world, CreateOperation::new(&world, "ROUGH", "MILL", SrcRef::Stock, rough).expect("rough"));
    h.execute(&world, CreateOperation::new(&world, "OP", "BN-0600", band_picks(&world), flow()).expect("flow"));
    world
}

fn generate(world: &World, name: &str) {
    History::default().execute(world, GenerateOperation::new(world, name).expect("generate"));
    assert_eq!(status(world, name), OpStatus::Ok, "{name} generates fresh");
}

fn both(rough: OpParams) -> World {
    let world = document(rough);
    generate(&world, "ROUGH");
    generate(&world, "OP");
    world
}

fn status(world: &World, name: &str) -> OpStatus {
    operation::status_of(world, &model::find_by_name(world, name).expect("op"))
}

fn cache(world: &World) -> camcraft_app::schema::Toolpath {
    model::find_by_name(world, "OP").and_then(|e| model::toolpath_of(world, &e)).expect("cached")
}

fn skipped(world: &World) -> usize {
    let count = |n: &String| n.split(" skipped ").nth(1)?.split(' ').next()?.parse::<usize>().ok();
    cache(world).path.notes.iter().filter_map(count).sum()
}

/// OP regenerated is the program it is with no earlier operation.
fn is_alone(tag: &str, world: &World) {
    let alone = document(face(6.0, false));
    generate(&alone, "OP");
    generate(world, "OP");
    let (a, b) = (cache(world).path, cache(&alone).path);
    assert_eq!(a.moves, b.moves, "{tag}");
    assert_eq!(a.notes, b.notes, "{tag}");
}

#[test]
fn the_stepdown_skips_what_an_earlier_face_cut_and_verifies_as_before() {
    let alone = document(face(6.0, false));
    generate(&alone, "OP");
    let blocking = |w: &World| cache(w).warnings.iter().filter(|x| x.blocks_post()).count();
    let fed = |w: &World| cache(w).path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    for side in [false, true] {
        let world = both(face(6.0, side));
        assert!(skipped(&world) > skipped(&alone) + 20, "side {side}: {} skipped, {} alone", skipped(&world), skipped(&alone));
        assert!(fed(&world) < fed(&alone), "side {side}");
        assert!(cache(&world).path.notes.iter().any(|n| n.contains("skips the air that 1 earlier operation(s)")), "{:?}", cache(&world).path.notes);
        assert!(blocking(&world) <= blocking(&alone), "side {side}: {:?}", cache(&world).warnings);
    }
}

#[test]
fn a_face_that_was_never_generated_is_not_read() {
    let world = document(face(6.0, false));
    is_alone("never generated", &world);
    generate(&world, "ROUGH");
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "its first path is news to the stepdown");
}

#[test]
fn an_edited_face_holds_the_post_until_both_are_generated_again() {
    let world = both(face(6.0, false));
    let deep = skipped(&world);
    let mut h = History::default();
    h.execute(&world, EditOperationParams::new(&world, "ROUGH", face(8.0, false)).expect("edit"));
    assert_eq!(status(&world, "ROUGH"), OpStatus::Stale);
    let why = posting::program_ops(&world).expect_err("the edited Face holds the post");
    assert!(why.starts_with("ROUGH: inputs moved"), "{why}");
    generate(&world, "ROUGH");
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "the Face cuts less now");
    let why = posting::program_ops(&world).expect_err("the stepdown holds the post");
    assert!(why.starts_with("OP: inputs moved"), "{why}");
    generate(&world, "OP");
    assert!(skipped(&world) < deep, "a shallower Face leaves less air: {} and {deep}", skipped(&world));
}

#[test]
fn a_moved_a_suppressed_and_a_deleted_face_make_the_stepdown_stale() {
    let world = both(face(6.0, false));
    History::default().execute(&world, ReorderOperation::new(&world, "ROUGH", "OP", true).expect("behind"));
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "moved behind");
    is_alone("moved behind", &world);

    let world = both(face(6.0, false));
    History::default().execute(&world, EditOperationParams::with_suppressed(&world, "ROUGH", true).expect("suppress"));
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "suppressed");
    is_alone("suppressed", &world);
    History::default().execute(&world, EditOperationParams::with_suppressed(&world, "ROUGH", false).expect("back"));
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "back in the program");

    let world = both(face(6.0, false));
    History::default().execute(&world, DeleteEntity::new(&world, "ROUGH").expect("delete"));
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "deleted");
    is_alone("deleted", &world);
}

#[test]
fn another_flute_length_of_the_earlier_tool_makes_the_stepdown_stale() {
    let world = both(face(6.0, false));
    let swap = |flute: f64| {
        let mut h = History::default();
        h.execute(&world, DeleteTool::new(&world, "MILL").expect("delete"));
        let tool = Tool { flute_len: flute, ..end_mill() };
        h.execute(&world, AddTool::new(&world, "MILL", tool).expect("again"));
        generate(&world, "ROUGH");
    };
    swap(end_mill().flute_len);
    assert_eq!(status(&world, "OP"), OpStatus::Ok, "the same tool and the same path");
    swap(end_mill().flute_len - 1.0);
    assert_eq!(status(&world, "OP"), OpStatus::Stale, "the path is the same, the cutting length is not");
}

#[test]
fn a_member_of_a_pattern_folder_neither_reads_nor_is_read() {
    // The copies of a folder are cut at other places than the cached path:
    // a Face there leaves other stock, and a stepdown there meets it.
    let kind = PatternKind::Linear { dir: [0.0, 1.0, 0.0], count: 2, spacing: 60.0 };
    for member in ["ROUGH", "OP"] {
        let world = both(face(6.0, false));
        let folder = CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &[member.to_owned()]).expect("folder");
        History::default().execute(&world, folder);
        assert_eq!(status(&world, "OP"), OpStatus::Stale, "{member} in a folder");
        is_alone(member, &world);
    }
}
