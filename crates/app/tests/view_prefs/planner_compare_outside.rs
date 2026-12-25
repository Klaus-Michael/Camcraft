//! #7775: an outside 2D Contour on both planners. A round boss on a round floor,
//! roughed round by a 2D Pocket of the floor that leaves 0.2 on the boss;
//! the contour of the boss's outside then reads no gouge and no rest on
//! the old planner and on V2, and the stock simulation finds no gouge in
//! the V2 path.
//! Provenance: our own tests, specced from the issue's "Done means".

use super::{FACETS, FLOOR, OP, TOOL, cached, floor_cuts, to_segment, wall_point};
use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const BOSS_R: f64 = 12.0;
const TOP: f64 = 8.0;
const PLATE_R: f64 = 30.0;

/// A round plate of radius [`PLATE_R`] cut down to [`FLOOR`] round a
/// round boss to [`TOP`]. Round all through: the corner of a square
/// roughing is a gap of its own (#7776). The plate is wider than the round
/// stock, so that the Pocket of its floor clears the whole band round the
/// boss inside the stock (its rings outside the stock are air).
fn boss_block() -> Mesh {
    let outer = |i: usize, z: f64| wall_point(PLATE_R, i, z);
    let boss = |i: usize, z: f64| wall_point(BOSS_R, i, z);
    let mut f = Vec::new();
    for i in 0..FACETS {
        let j = i + 1;
        let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| {
            f.push(Triangle::new(a, b, c));
            f.push(Triangle::new(a, c, d));
        };
        quad(boss(j, FLOOR), boss(i, FLOOR), outer(i, FLOOR), outer(j, FLOOR));
        quad(boss(j, TOP), boss(i, TOP), boss(i, FLOOR), boss(j, FLOOR));
        quad(outer(j, FLOOR), outer(i, FLOOR), outer(i, 0.0), outer(j, 0.0));
        f.push(Triangle::new(Point3::new(0.0, 0.0, TOP), boss(i, TOP), boss(j, TOP)));
        f.push(Triangle::new(Point3::new(0.0, 0.0, 0.0), outer(j, 0.0), outer(i, 0.0)));
    }
    Mesh::from_facets(f)
}

/// The upward planar face of the part at `z`.
fn face_at(world: &World, z: f64) -> SrcRef {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = f
        .faces
        .iter()
        .find(|fa| matches!(fa.kind, FaceKind::Planar) && fa.normal[2] > 0.5 && (fa.offset - z).abs() < 1e-6)
        .map(|fa| fa.id)
        .expect("the face");
    SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(id) }])
}

/// The boss in its stock, the floor round it roughed to 0.2 by a 2D
/// Pocket, and a 2D Contour of the outside of the boss's top face, climb
/// or conventional (#7775).
fn boss_job(climb_milling: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", boss_block()));
    let round = StockShape::Cylinder { diameter: 40.0, height: TOP };
    h.execute(&world, SetStock::new(&world, round, Location::default()).expect("stock"));
    let mut p = operation::seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepdown, stock_to_leave, stepover, climb, .. } = &mut p {
        // V2 refuses a conventional pocket (#7795), so this path of the old
        // planner stays current when V2 is chosen (#8181, #7793).
        *climb = false;
        (*clearance_z, *top_z, *bottom_z) = (Height::fixed(20.0), Height::fixed(TOP), Height::fixed(FLOOR));
        *retract_z = Some(Height::fixed(10.0));
        (*stepdown, *stock_to_leave, *stepover) = (5.0, 0.2, 2.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Op0", TOOL, face_at(&world, FLOOR), p).expect("rough"));
    h.execute(&world, GenerateOperation::new(&world, "Op0").expect("generate the roughing"));
    let mut p = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, climb, .. } = &mut p {
        *climb = climb_milling;
        (*clearance_z, *retract_z) = (Height::fixed(20.0), Height::fixed(10.0));
        (*top_z, *bottom_z, *stepdown) = (Height::fixed(TOP), Height::fixed(FLOOR), 5.0);
        (*side, *lead) = (Side::Outside, Lead::Arc { radius: 3.0 });
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, face_at(&world, TOP), p).expect("contour"));
    (world, h)
}

/// No gouge and no rest on the boss wall at the floor: the tool centre
/// keeps its radius from each facet, and comes within it of each point.
fn judged(path: &Toolpath, planner: &str) {
    let cuts = floor_cuts(path);
    let wall = |i: usize| (wall_point(BOSS_R, i, FLOOR), wall_point(BOSS_R, i + 1, FLOOR));
    let r_tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t.diameter * 0.5).expect("catalog");
    let nearest = cuts
        .iter()
        .map(|&p| (0..FACETS).map(|i| to_segment(p, wall(i).0, wall(i).1)).fold(f64::INFINITY, f64::min))
        .fold(f64::INFINITY, f64::min);
    assert!(nearest >= r_tool - 0.005, "{planner}: gouge: {nearest}");
    for i in 0..FACETS * 2 {
        let (a, b) = wall(i / 2);
        let t = (i % 2) as f64 * 0.5;
        let w = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
        let near = cuts.iter().map(|p| (p.0 - w.0).hypot(p.1 - w.1)).fold(f64::INFINITY, f64::min);
        assert!(near <= r_tool + 0.01, "{planner}: rest at {w:?}: {near}");
    }
}

#[test]
fn an_outside_contour_of_a_roughed_boss_neither_gouges_nor_leaves_rest_on_both_planners() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    for climb in [true, false] {
        outside_contour_judged(climb);
    }
}

fn outside_contour_judged(climb: bool) {
    let (world, mut h) = boss_job(climb);
    set_planner_choice(&world, false);
    let e = model::find_by_name(&world, OP).expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    let (old, _) = operation::generate(&world, &op, OP).expect("v1 generates");
    judged(&old, if climb { "v1" } else { "v1 conventional" });
    set_planner_choice(&world, true);
    h.execute(&world, GenerateOperation::new(&world, OP).expect("v2 generates"));
    let path = cached(&world).expect("path");
    judged(&path, if climb { "v2" } else { "v2 conventional" });
    let sim = simulate_document(&world).expect("the simulation judges the V2 path");
    assert_eq!(sim.dev.gouge_cells, 0, "the simulation finds a gouge of the V2 path");
}
