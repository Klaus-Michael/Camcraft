//! Provenance: issue #3020 and machine-tool handbook cone geometry on an original synthetic blind bore.
//! #5448: a spot on the floor of a recess whose walls stand above the setup's stock (our own synthetic
//! block): the shank law reads the stock's top under the tool, not the part's highest point.
//! Gate map: covers app::operation::generate, app::operation::stock_top_law, app::posting,
//! sim::verify::section, sim::verify::kerf_stock_top.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

// #897: the spot drill kind, spot to a stated diameter, and the chamfer with the same head.
#[path = "spot_drill_verify/spot_kinds_897.rs"]
mod spot_kinds_897;

const TOP: f64 = 12.0;
const FLOOR: f64 = 2.0;
const BORE: f64 = 2.5;
const SEGS: usize = 64;
const FANUC: &str = include_str!("../../../assets/posts/fanuc.cps");

/// Revolve an outward-wound meridian into a closed solid with a blind bore.
fn bored_blank() -> Mesh {
    let meridian = [(0.0, 0.0), (10.0, 0.0), (10.0, TOP), (BORE, TOP), (BORE, FLOOR), (0.0, FLOOR)];
    let point = |j: usize, radius: f64, z: f64| {
        let angle = std::f64::consts::TAU * j as f64 / SEGS as f64;
        Point3::new(radius * angle.cos(), radius * angle.sin(), z)
    };
    let mut facets = Vec::new();
    for segment in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (segment[0], segment[1]);
        for j in 0..SEGS {
            let (a1, a2, b1, b2) = (point(j, ra, za), point(j + 1, ra, za), point(j, rb, zb), point(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(facets)
}

fn generated_spot(depth: f64) -> (World, History) {
    configured_spot(depth, TOP, 6.0, 120.0)
}

fn configured_spot(depth: f64, stock_top: f64, diameter: f64, tip_angle: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("blank", bored_blank()));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: stock_top }, Location::default()).expect("stock"),
    );
    let mut tool = catalog().into_iter().find(|(name, _)| *name == "DR-0600").map(|(_, tool)| tool).expect("catalog drill");
    tool.diameter = diameter;
    tool.tip_angle = tip_angle;
    history.execute(&world, AddTool::new(&world, "Spot6", tool).expect("spot tool"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(TOP + 15.0),
        retract_z: None,
        // Raw stock needs an R plane at 13; the part top stays 12 and the safe tip ends at 10.
        top_z: Height::fixed(stock_top),
        bottom_z: Some(Height::fixed(TOP - depth)),
        cycle: CycleChoice::Spot,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: BORE, entry_z: TOP, floor_z: FLOOR, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Spot", "Spot6", SrcRef::Entity("blank".into()), params).expect("create spot"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Spot").expect("generate spot"));
    (world, history)
}

fn nc_path(tag: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("camcraft-spot-3020-{tag}-{}.nc", std::process::id()))
}

#[test]
fn shallow_spot_cone_inside_pilot_verifies_and_posts() {
    // At 1 mm depth, the 120-degree cone reaches radius tan(60) = 1.732 mm.
    // The nominal 3 mm radius remains above the top of the 2.5 mm bore.
    let (world, _history) = generated_spot(1.0);
    let entity = model::find_by_name(&world, "Spot").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "the shallow cone clears the bore: {:?}", cached.warnings);
    assert!(cached.warnings.is_empty(), "the shallow cone clears the bore: {:?}", cached.warnings);
    assert!((cached.path.cycles[0].bottom_z - 11.0).abs() < 1e-9, "the test cuts only 1 mm deep");
    let nc = nc_path("safe");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    let posted = posted.expect("the shallow spot posts");
    assert!(posted.program.contains("G81") || posted.program.contains("G82"), "the spot cycle posts: {}", posted.program);
}

#[test]
fn spot_cone_that_enlarges_pilot_still_blocks_post() {
    // At 2 mm depth the full 3 mm drill radius enters the 2.5 mm bore.
    let (world, _history) = generated_spot(2.0);
    let entity = model::find_by_name(&world, "Spot").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    assert!(cached.warnings.iter().any(|warning| matches!(warning, Warning::Gouge { .. })), "a real wall cut must have a gouge warning: {:?}", cached.warnings);
    let nc = nc_path("gouge");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    let error = posted.expect_err("the enlarging spot must not post");
    assert!(error.contains("gouge") && error.contains("cuts below the model"), "the refusal names the model gouge: {error}");
}

#[test]
fn spot_cone_below_extra_stock_clears_the_part_and_posts() {
    // The cone radius is 2 mm at the part top, but 3 mm at the stock top.
    let (world, _history) = configured_spot(2.0, TOP + 1.0, 8.0, 90.0);
    let entity = model::find_by_name(&world, "Spot").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "the cone clears the finished bore: {:?}", cached.warnings);
    assert!(!cached.warnings.iter().any(|warning| matches!(warning, Warning::Gouge { .. })), "the stock above the part is not a finished wall: {:?}", cached.warnings);
    assert!((cached.path.cycles[0].bottom_z - 10.0).abs() < 1e-9, "the spot is 2 mm deep");
    let nc = nc_path("extra-stock-safe");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    let posted = posted.expect("the spot below extra stock posts");
    assert!(posted.program.contains("G81") || posted.program.contains("G82"), "the spot cycle posts: {}", posted.program);
}

#[test]
fn spot_cone_below_extra_stock_that_cuts_the_part_blocks_post() {
    // At 3 mm depth, the cone radius is 3 mm at the part top.
    let (world, _history) = configured_spot(3.0, TOP + 1.0, 8.0, 90.0);
    let entity = model::find_by_name(&world, "Spot").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    assert!(cached.warnings.iter().any(|warning| matches!(warning, Warning::Gouge { .. })), "the cone cuts the finished wall: {:?}", cached.warnings);
    let nc = nc_path("extra-stock-gouge");
    let posted = posting::post_script(&world, &nc, FANUC);
    let _ = std::fs::remove_file(&nc);
    let error = posted.expect_err("the cone that cuts the finished wall must not post");
    assert!(error.contains("gouge"), "the refusal names the gouge: {error}");
}

/// A made-up block as one closed, outward shell: 100 x 60, Z -4 to 16,
/// with a 60 x 30 recess from its top down to Z 8 and a 2.5 mm square
/// pilot 5 deep in the recess floor at the origin.
fn recessed_block() -> Mesh {
    fn ring(o: [(f64, f64); 4], i: [(f64, f64); 4], z: f64, f: &mut Vec<Triangle>) {
        let p = |(x, y): (f64, f64)| Point3::new(x, y, z);
        for k in 0..4 {
            let n = (k + 1) % 4;
            f.push(Triangle::new(p(o[k]), p(o[n]), p(i[n])));
            f.push(Triangle::new(p(o[k]), p(i[n]), p(i[k])));
        }
    }
    let rect = |hx: f64, hy: f64| [(-hx, -hy), (hx, -hy), (hx, hy), (-hx, hy)];
    let flip = |t: &Triangle| Triangle::new(t.a, t.c, t.b);
    let outer = cube(Point3::new(-50.0, -30.0, -4.0), Point3::new(50.0, 30.0, 16.0));
    let recess = cube(Point3::new(-30.0, -15.0, 8.0), Point3::new(30.0, 15.0, 16.0));
    let pilot = cube(Point3::new(-1.25, -1.25, 3.0), Point3::new(1.25, 1.25, 8.0));
    let mut f: Vec<Triangle> = outer.facets[0..2].to_vec(); // bottom
    f.extend(outer.facets[4..12].iter().cloned()); // sides
    ring(rect(50.0, 30.0), rect(30.0, 15.0), 16.0, &mut f); // the top, round the recess
    f.extend(recess.facets[4..12].iter().map(flip)); // the recess's walls
    ring(rect(30.0, 15.0), rect(1.25, 1.25), 8.0, &mut f); // its floor, round the pilot
    f.extend(pilot.facets[4..12].iter().map(flip)); // the pilot's walls
    f.extend(pilot.facets[0..2].iter().map(flip)); // and its floor
    Mesh::from_facets(f)
}

/// A D10 90-degree spot (4.5 mm of flute, a D10 shank) 1 mm into the
/// recess floor at the origin, its plunge from Z 10. The setup's stock
/// is a 60 x 30 box under the recess, Z 0 to 8: the floor is its top.
fn recess_spot_warnings() -> Vec<Warning> {
    let world = new_world();
    let mut history = History::default();
    history.execute(&world, ImportModel::from_mesh("block", recessed_block()));
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 30.0, dz: 8.0 }, Location::default()).expect("stock"),
    );
    let mut tool = catalog().into_iter().find(|(name, _)| *name == "DR-0600").map(|(_, tool)| tool).expect("catalog drill");
    tool.diameter = 10.0;
    tool.tip_angle = 90.0;
    tool.flute_len = 4.5;
    tool.shank_d = 10.0;
    tool.shank_len = 40.5;
    tool.holder_d = 50.0;
    tool.holder_len = 40.0;
    history.execute(&world, AddTool::new(&world, "Spot10", tool).expect("spot tool"));
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(45.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Some(Height::fixed(7.0)),
        cycle: CycleChoice::Spot,
        peck: 0.0,
        dwell: 0.0,
        feed: 533.0,
        plunge_feed: 533.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 5.0, entry_z: 8.0, floor_z: 7.0, through: false, stepped: false }],
        cross: vec![],
        picks: Default::default(), deep_peck: None,
    };
    history.execute(
        &world,
        CreateOperation::new(&world, "Spot", "Spot10", SrcRef::Entity("block".into()), params).expect("create spot"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Spot").expect("generate spot"));
    let entity = model::find_by_name(&world, "Spot").expect("spot entity");
    let cached = model::toolpath_of(&world, &entity).expect("spot toolpath");
    let plunge = cached.path.cycles.first().map(|c| c.first_move).and_then(|i| cached.path.moves.get(i)).expect("the cycle's plunge");
    assert!((plunge.from.z - 10.0).abs() < 1e-9 && (plunge.to.z - 7.0).abs() < 1e-9, "the plunge runs Z 10 to Z 7: {plunge:?}");
    cached.warnings.clone()
}

#[test]
fn spot_on_a_recess_floor_under_higher_walls_gets_no_shank_finding() {
    // The stock stands to the recess floor (Z 8); the part's walls stand 8 mm over it. The shank
    // starts 4.5 mm over the tip, never under Z 11.5, and 10 mm from the nearest wall.
    let warnings = recess_spot_warnings();
    assert!(!warnings.iter().any(|w| matches!(w, Warning::ShankHit { .. })), "nothing stands near the shank: {warnings:?}");
}
