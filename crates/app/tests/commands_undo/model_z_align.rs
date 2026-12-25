//! #4565: `AlignModelToZPlane` - the one undoable command behind the
//! Model page's "Align to Z plane" and the MCP `align_model_to_z_plane`
//! tool. It owns the solved pose and writes it through `MoveModel`, so
//! only the picked model moves, the stock follows by the `MoveModel`
//! law, the operations that read the model become stale, and the
//! fixture-clash warning runs. Undo and redo are exact.
//! Provenance: our own fixtures over plain datum-face practice; no vendor
//! material consulted.
//!
//! Part of the `commands_undo` suite; its Gate map is in
//! `tests/commands_undo.rs`. All tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignModelToZPlane, AlignPartToSetup, CreateSetup, History, ImportModel, MoveModel, SetStock, TagFixture,
};
use camcraft_app::geometry::{Point3, cube, feature, quat_from_euler, transform_point};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::path_picks::PathPicks;
use camcraft_app::pick::{FaceDir, ModelLay, align_model_to_z};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const DOWN: ModelLay = ModelLay { dir: FaceDir::Down, place: true };

fn tilted() -> Location {
    let [x, y, z] = [20.0_f64, -35.0, 50.0].map(f64::to_radians);
    Location { pos: Point3::new(45.0, 25.0, 60.0), rot: quat_from_euler(x, y, z) }
}

/// Model "a" (20 x 20 x 10, tilted, high over the table), model "b"
/// (a 10 mm cube far to the side) and Setup1.
fn doc() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("a", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0))));
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::new(200.0, 0.0, 0.0), Point3::new(210.0, 10.0, 10.0))));
    h.execute(&world, MoveModel::new(&world, "a", tilted()).expect("place a"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    (world, h)
}

/// The top face of "a" (local z = 10).
fn top(world: &World) -> GeoSel {
    let e = model::find_by_name(world, "a").expect("a");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|f| f.kind == feature::FaceKind::Planar && f.normal[2].abs() > 0.999 && (f.offset.abs() - 10.0).abs() < 1e-9)
        .map(|f| f.id)
        .expect("the top face");
    GeoSel { entity: "a".into(), feature: FeatureSel::Face(id) }
}

fn loc(world: &World, name: &str) -> Location {
    let e = model::find_by_name(world, name).expect("entity");
    model::transform_of(world, &e).unwrap_or_default()
}

fn bits(l: Location) -> [u64; 7] {
    [l.pos.x, l.pos.y, l.pos.z, l.rot[0], l.rot[1], l.rot[2], l.rot[3]].map(f64::to_bits)
}

fn stock_name(world: &World) -> String {
    camcraft_app::setup::stock_entity_name(world, Some("Setup1"))
}

fn align(world: &World) -> AlignModelToZPlane {
    AlignModelToZPlane::new(world, "a", None, &[top(world)], DOWN).expect("the alignment is built")
}

#[test]
fn only_the_selected_model_moves_and_undo_and_redo_are_exact() {
    let (world, mut h) = doc();
    let (a0, b0) = (loc(&world, "a"), loc(&world, "b"));
    let solved = align_model_to_z(&world, "a", None, &[top(&world)], DOWN).expect("solved");
    let c = align(&world);
    assert_eq!(bits(c.pose()), bits(solved.pose), "the command owns the solver's pose");
    assert_eq!(c.setup(), Some("Setup1"));
    assert_eq!(c.target_normal(), [0.0, 0.0, -1.0]);
    assert_eq!(bits(loc(&world, "a")), bits(a0), "building the command writes nothing");
    h.execute(&world, c);
    assert_eq!(bits(loc(&world, "a")), bits(solved.pose), "the solved pose is stored");
    assert_eq!(bits(loc(&world, "b")), bits(b0), "the other model keeps its pose bit for bit");
    assert!(AlignPartToSetup::new(&world, "Setup1", None).is_err(), "the setup's part alignment is still 'as modelled'");
    // The face is on setup Z 0, looking down.
    let p = transform_point(Point3::new(10.0, 10.0, 10.0), solved.pose.pos, solved.pose.rot);
    assert!(p.z.abs() <= 1e-9, "{p:?}");
    assert!(h.undo(&world), "one step to undo");
    assert_eq!(bits(loc(&world, "a")), bits(a0), "undo restores the exact previous pose");
    assert_eq!(bits(loc(&world, "b")), bits(b0));
    assert!(h.redo(&world));
    assert_eq!(bits(loc(&world, "a")), bits(solved.pose), "redo replays the exact solved pose");
    assert_eq!(bits(loc(&world, "b")), bits(b0));
    assert!(h.undo(&world));
    assert_eq!(bits(loc(&world, "a")), bits(a0), "ONE history step held the alignment");
}

#[test]
fn a_refused_alignment_builds_no_command() {
    let (world, mut h) = doc();
    h.execute(&world, align(&world));
    let again = AlignModelToZPlane::new(&world, "a", None, &[top(&world)], DOWN).err().expect("already there");
    assert!(again.to_string().contains("already"), "{again}");
    let none = AlignModelToZPlane::new(&world, "a", None, &[], DOWN).err().expect("no pick");
    assert!(none.to_string().contains("no face is picked"), "{none}");
    let gone = AlignModelToZPlane::new(&world, "ghost", None, &[top(&world)], DOWN).err().expect("no model");
    assert!(gone.to_string().contains("ghost"), "{gone}");
}

#[test]
fn shared_stock_stays_in_a_document_with_several_parts() {
    let (world, mut h) = doc();
    let at = Location { pos: Point3::new(100.0, 10.0, -1.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 100.0, dz: 12.0 }, at).expect("sheet"));
    let stock = stock_name(&world);
    let s0 = loc(&world, &stock);
    let c = align(&world);
    assert_eq!(c.following_stock().count(), 0, "shared stock does not follow one of two parts");
    h.execute(&world, c);
    assert_eq!(bits(loc(&world, &stock)), bits(s0), "the shared stock keeps its place bit for bit");
}

#[test]
fn stock_copied_from_the_model_follows_by_the_move_model_law() {
    // Twin documents: the alignment in one, a plain `MoveModel` to the
    // same pose in the other. The stock must land the same in both.
    let build = || {
        let (world, mut h) = doc();
        let shape = StockShape::FromModel { source: "a".into() };
        h.execute(&world, SetStock::new(&world, shape, loc(&world, "a")).expect("stock from a"));
        (world, h)
    };
    let (w1, mut h1) = build();
    let (w2, mut h2) = build();
    let stock = stock_name(&w1);
    let s0 = loc(&w1, &stock);
    let c = align(&w1);
    let pose = c.pose();
    assert_eq!(c.following_stock().collect::<Vec<_>>(), vec![stock.as_str()], "the copied stock follows");
    h1.execute(&w1, c);
    h2.execute(&w2, MoveModel::new(&w2, "a", pose).expect("the same move by hand"));
    assert_ne!(bits(loc(&w1, &stock)), bits(s0), "the stock moved with its model");
    assert_eq!(bits(loc(&w1, &stock)), bits(loc(&w2, &stock)), "exactly as MoveModel carries it");
    assert!(h1.undo(&w1));
    assert_eq!(bits(loc(&w1, &stock)), bits(s0), "undo puts the stock back");
}

fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 10.0),
        retract_z: Height::of(HeightReference::TopOfStock, 5.0),
        top_z: Height::of(HeightReference::TopOfStock, 0.0),
        bottom_z: Height::of(HeightReference::TopOfStock, -4.0),
        stepdown: 2.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Perpendicular { length: 5.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: PathPicks { start: Vec::new(), exit: Vec::new(), tabs: Vec::new() },
    }
}

#[test]
fn an_operation_that_reads_the_model_becomes_stale() {
    let (world, mut h) = doc();
    let at = Location { pos: Point3::new(100.0, 10.0, -1.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 300.0, dy: 100.0, dz: 12.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
    let stamp = || operation::current_stamp(&world, "T", &SrcRef::Entity("a".into()), &contour(), "Op", Some("Setup1"));
    let before = stamp();
    assert!(before.is_some(), "the operation stamps");
    h.execute(&world, align(&world));
    assert_ne!(stamp(), before, "the stamp a generated path carried no longer matches: it is stale");
    assert!(h.undo(&world));
    assert_eq!(stamp(), before, "undo makes the old path current again");
}

#[test]
fn the_fixture_clash_warning_names_the_model_and_the_fixture() {
    let (world, mut h) = doc();
    // A plate whose top is at Z 5 under where the part lands on Z 0.
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(0.0, 0.0, -10.0), Point3::new(100.0, 100.0, 5.0))));
    h.execute(&world, TagFixture::new(&world, "plate", None).expect("workholding"));
    let c = align(&world);
    let w = c.warning().expect("the part lands 5 mm inside the plate").to_owned();
    assert!(w.contains("'a' would sit inside the fixture 'plate'"), "{w}");
    h.execute(&world, c);
    assert!(h.undo(&world), "a warning is not a refusal: the step is in history");
}

#[test]
fn a_clear_landing_warns_nothing() {
    let (world, _h) = doc();
    assert_eq!(align(&world).warning(), None, "no fixtures, no warning");
}
