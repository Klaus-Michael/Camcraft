//! A setup that holds the part turned by any angle starts from what the
//! setup before it left (#5435): the machined body is read again along
//! the new tool axis, by the sim and by verify's prior plan, a gouge cut
//! before the turn still reads, and the verdict says the stock was turned.
//! A module of the `setup_carry_side` binary (#3187), whose Gate map names
//! what it covers.
//! Provenance: our own made-up plate over our own commands; no vendor
//! material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    SetSetupStockSource, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{CARRIED_OUTSIDE_DECLARED, CARRIED_OUTSIDE_NOTED};
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::parts_facets_in;
use camcraft_app::setup_relative::carry_point;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::rest::prior_plan;
use camcraft_app::stock_sim::{Dexel, incoming_body, simulate_document};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(cut_z + 30.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn add_face(world: &World, h: &mut History, name: &str, src: SrcRef, cut: f64) {
    let op = CreateOperation::new(world, name, TOOL, src, face(cut)).expect("create");
    h.execute(world, op);
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
}

/// A 60 x 60 x 16 part on `stock`, Setup1 faced to `cut1`, and Setup2
/// holding the part turned `deg` about X.
fn document(stock: StockShape, at: Location, cut1: f64, deg: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))));
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    add_face(&world, &mut h, "Face1", SrcRef::Stock, cut1);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [deg, 0.0, 0.0]).expect("lean it"));
    (world, h)
}

/// The top of the part as Setup2 holds it.
fn part_top(world: &World) -> f64 {
    let tris = parts_facets_in(world, Some("Setup2"));
    tris.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

fn sub(a: Point3, b: Point3) -> [f64; 3] {
    [a.x - b.x, a.y - b.y, a.z - b.z]
}

/// The column over the block's middle tops out at Setup1's faced top
/// (old Z 17) turned into Setup2 - not the block's old top, 1 / cos 30
/// above it: never below the faced top, and at most the exact read's
/// 0.0001 step (RAY_EPS) above it, as an unproven sliver stays material.
fn tops_out_at_the_faced_top(world: &World, dex: &Dexel) {
    let carried = |x: f64, y: f64, z: f64| carry_point(world, "Setup1", "Setup2", Point3::new(x, y, z)).expect("carried");
    let p = carried(0.0, 0.0, 17.0);
    let (u, v) = (sub(carried(10.0, 0.0, 17.0), p), sub(carried(0.0, 10.0, 17.0), p));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let mid = carried(0.0, 0.0, 7.5);
    let k = dex.col(Point2::new(mid.x, mid.y)).expect("a column over the block");
    let c = dex.center(k % dex.nx, k / dex.nx);
    let want = p.z - (n[0] * (c.x - p.x) + n[1] * (c.y - p.y)) / n[2];
    let top = dex.top_at(k);
    assert!(top >= want - 1e-9 && top <= want + 1e-4, "the column over the middle tops out at {top}, the faced top at {want}");
}

#[test]
fn a_tilted_setup_takes_what_the_last_left() {
    // The block Z -2..18 round the part, faced 1 off its top in Setup1.
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let (world, mut h) = document(block, at, 17.0, 30.0);
    assert_eq!(setup_stock::carry_refusal(&world, "Setup2"), None, "a 30 degree turn carries");
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    // Setup2 faces the part's top, so the program enters it.
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let body = incoming_body(&world, "Setup2").expect("the carried body");
    tops_out_at_the_faced_top(&world, &body.dex);
    // The verdict says the stock was turned and read again.
    let clause = camcraft_app::posting::sim_clause(&world);
    let line = clause.not_judged.unwrap_or_default();
    assert!(
        line.contains("'Setup1' into setup 'Setup2' is turned X 30°, Y 0°, Z 0° and read again along the new tool axis"),
        "{line} / {:?}",
        clause.problem
    );
}

#[test]
fn a_gouge_cut_before_a_tilt_still_reads_in_the_verdict() {
    // Setup1 faces 1 mm into the part. Leaned 120 degrees that face looks
    // down, where the new tool axis cannot see it: the verdict taken
    // before the turn keeps it.
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let (world, mut h) = document(block, at, 15.0, 120.0);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let sim = simulate_document(&world).expect("judged");
    assert!(sim.dev.gouge_cells > 0 && (sim.dev.max_gouge - 1.0).abs() < 1e-6, "worst {}", sim.dev.max_gouge);
}

#[test]
fn the_prior_plan_reads_the_carried_stock_through_a_tilt() {
    // Verify's prior plan - what the rapid, reach and entry acquittals
    // read - crosses the tilt too: Setup2's op is judged against the
    // faced body, never the raw block.
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let (world, mut h) = document(block, at, 17.0, 30.0);
    add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world));
    let plan = prior_plan(&world, "Face2", Some("Setup2"), 3.0).expect("readable").expect("a plan across the tilt");
    tops_out_at_the_faced_top(&world, &plan.simulate().expect("the program ahead, simulated"));
}

/// A wedge 60 long in X, its YZ section the triangle (-30, 40), (30, 40),
/// (30, 0): a full top and a sloped underside, so its box's corner at
/// (-30, 0) holds no material. Each face wound outward.
fn wedge() -> Vec<Triangle> {
    let p = Point3::new;
    let (a0, b0, c0) = (p(-30.0, -30.0, 40.0), p(-30.0, 30.0, 40.0), p(-30.0, 30.0, 0.0));
    let (a1, b1, c1) = (p(30.0, -30.0, 40.0), p(30.0, 30.0, 40.0), p(30.0, 30.0, 0.0));
    vec![
        Triangle::new(a0, b0, c0),
        Triangle::new(a1, c1, b1),
        Triangle::new(a0, a1, b1),
        Triangle::new(a0, b1, b0),
        Triangle::new(b0, b1, c1),
        Triangle::new(b0, c1, c0),
        Triangle::new(a0, c0, c1),
        Triangle::new(a0, c1, a1),
    ]
}

/// A from-model stock leaned off the quarter is entered with what the
/// setup before left, and that body never stands outside the stock's own
/// turned box. Here the stock is the part itself, so Setup2's declared
/// stock is the same solid turned: a face cut 4 under the leaned top must
/// read no carried stock beside it. Turned, the empty corner of the
/// wedge's box stands 20 past the wedge on one side; a clamp to that box
/// let the grid's cells (the carry reads to whole cells) through.
#[test]
fn a_leaned_mesh_stock_never_stands_beside_itself() {
    for deg in [30.0, -30.0] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(wedge())));
        let stock = SetStock::new(&world, StockShape::FromModel { source: "part".into() }, Location::default()).expect("stock");
        h.execute(&world, stock);
        let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
        h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
        add_face(&world, &mut h, "Face1", SrcRef::Stock, 40.0);
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [deg, 0.0, 0.0]).expect("lean it"));
        // Setup2 declares the same solid (#7741: a copied datum declares nothing) and starts from what Setup1 left.
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "part".into() }, Location::default()).expect("Setup2 stock"));
        assert!(setup_stock::has_declared_stock(&world, Some("Setup2")));
        assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
        add_face(&world, &mut h, "Face2", SrcRef::Entity("part".into()), part_top(&world) - 4.0);
        let path = model::find_by_name(&world, "Face2").and_then(|e| model::toolpath_of(&world, &e)).expect("Face2 generated");
        let beside: Vec<_> = path
            .path
            .notes
            .iter()
            .filter(|n| n.starts_with(CARRIED_OUTSIDE_DECLARED) || n.starts_with(CARRIED_OUTSIDE_NOTED))
            .collect();
        assert!(beside.is_empty(), "leaned {deg}: {beside:?}");
    }
}

/// A drill at the middle of the block as Setup2 holds it: R plane `r`, 6
/// deep under the faced top `top`.
fn drill(r: f64, at: Point3) -> OpParams {
    let hole = Hole { xy: Point2::new(at.x, at.y), radius: 3.0, entry_z: r, floor_z: at.z - 6.0, through: false, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(r + 40.0),
        retract_z: Some(Height::fixed(r)),
        top_z: Height::fixed(r),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// The issue's probe (#5435): the 60 x 60 x 20 block faced 1 mm in
/// Setup1, held turned 30 degrees about X in Setup2. Over a D6 drill's
/// disk the faced top stands at most 3 tan 30 = 1.73 over the middle, the
/// raw top 1 / cos 30 = 1.15 higher still: an R plane 2.3 over the middle
/// is in air on the carried stock and is generated, and on a raw block of
/// its own it would cross uncut stock and is refused.
#[test]
fn a_drill_over_a_tilted_carry_reads_the_faced_top_not_the_raw_block() {
    const DRILL: &str = "DR-0600";
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    let (world, mut h) = document(block, at, 17.0, 30.0);
    let tool = catalog().into_iter().find(|(n, _)| *n == DRILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, DRILL, tool).expect("add tool"));
    assert_eq!(setup_stock::carry_refusal(&world, "Setup2"), None, "a 30 degree turn carries");
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    let mid = carry_point(&world, "Setup1", "Setup2", Point3::new(0.0, 0.0, 17.0)).expect("carried");
    let r = mid.z + 2.3;
    let op = CreateOperation::new(&world, "Drill2", DRILL, SrcRef::Stock, drill(r, mid)).expect("create");
    h.execute(&world, op);
    let made = GenerateOperation::new(&world, "Drill2").map(|g| h.execute(&world, g));
    assert!(made.is_ok(), "{made:?}");
    let e = model::find_by_name(&world, "Drill2").expect("Drill2");
    let why = |world: &World| model::operation_of(world, &e).and_then(|op| operation::generate(world, &op, "Drill2").err()).map(|e| e.to_string());
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok, "{:?}", why(&world));
    // The same drill on a raw block of its own reads the raw top.
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own block"));
    let err = why(&world).unwrap_or_default();
    assert!(err.contains("R plane Z") && err.contains("stock top Z"), "the raw block stands over R: {err}");
}
