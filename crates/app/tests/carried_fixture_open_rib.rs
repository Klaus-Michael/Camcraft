//! #8503: a tilted rib one or two columns wide on a carried stock with no
//! continuous history. Its neighbour columns are the channel floor or air,
//! so the grid has no slope to read across it, and its high edge stands
//! above its column centres by part of a cell. A plate in that edge is
//! named as not judged; a plate 1 mm clear of it posts.
//!
//! Gate map (#8503): covers app::fixture_carried (gate::slope_pads past a
//! rim), sim::stock_sim (Body::lean, carry_tilted).
//! Provenance: our own fixtures, a rib contoured out of a faced block; no
//! vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, SetStock, TagFixture,
};
use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::incoming_body;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

use super::f0_carried_fixture_shape::{contour, face, mesh_of};

/// A 12 mm mill: its cell is 0.75 mm, so a 1 mm rib is one column wide.
const MILL: &str = "EM-1200-2FL";
/// The part centre in Z: the turn goes about it.
const PIVOT_Z: f64 = 9.5;

/// A 60 x 60 x 20 block faced to Z 19. Setup1 contours a rib out of it
/// along X, 40 mm long and `width` wide, Z 10 to 19. Setup2 takes the
/// stock over turned `deg` about X.
fn tilted_rib(width: f64, deg: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let (lo, hi) = (Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 19.0));
    h.execute(&world, ImportModel::from_mesh("part", cube(lo, hi)));
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, MILL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    let generate = |h: &mut History, name: &str, src: SrcRef, p: OpParams| {
        h.execute(&world, CreateOperation::new(&world, name, MILL, src, p).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    };
    generate(&mut h, "Top", SrcRef::Stock, face(19.0));
    let half = 0.5 * width;
    let rib = cube(Point3::new(-20.0, -half, 0.0), Point3::new(20.0, half, 19.0));
    h.execute(&world, ImportModel::from_mesh("rib", rib));
    let mut round = contour();
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, .. } = &mut round {
        *clearance_z = Height::fixed(30.0);
        *retract_z = Height::fixed(25.0);
        *top_z = Height::fixed(19.0);
        *bottom_z = Height::fixed(10.0);
    }
    generate(&mut h, "Rib", SrcRef::Entity("rib".into()), round);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [deg, 0.0, 0.0]).expect("tilt"));
    // The turned block stays under Z 32: the next face starts above it.
    let mut above = face(32.0);
    if let OpParams::Face { clearance_z, .. } = &mut above {
        *clearance_z = Height::fixed(60.0);
    }
    generate(&mut h, "Next", SrcRef::Stock, above);
    (world, h)
}

/// The high edge of the turned rib: its Y middle and its Z.
fn high_edge(width: f64, deg: f64) -> (f64, f64) {
    let (s, c) = deg.to_radians().sin_cos();
    (-PIVOT_Z * s, PIVOT_Z + 0.5 * width * s + (19.0 - PIVOT_Z) * c)
}

/// What the post gate says of flat plates over the rib only, one for
/// each depth in its high edge (negative: clear of it).
fn verdicts(width: f64, deg: f64, depths: &[f64]) -> Vec<(f64, &'static str)> {
    let (world, mut h) = tilted_rib(width, deg);
    let body = incoming_body(&world, "Setup2").expect("carried");
    assert!(!body.has_continuous_history(), "a tilted turn keeps no continuous history");
    assert!((body.dex.cell - 0.75).abs() < 1e-6, "the cell is 0.75 mm: {}", body.dex.cell);
    let (y, top) = high_edge(width, deg);
    let name = |into: f64| format!("Plate {into}");
    for &into in depths {
        let z = top - into;
        let plate = mesh_of(&[(Point3::new(-15.0, y - 2.0, z), Point3::new(15.0, y + 2.0, z + 4.0))]);
        h.execute(&world, ImportModel::from_mesh(&name(into), plate));
        h.execute(&world, TagFixture::new(&world, &name(into), Some("Setup2")).expect("tag"));
    }
    let gate = posting::verification_gate(&world);
    let verdict = |into: f64| {
        let key = format!("fixture '{}'", name(into));
        let lines: Vec<&String> = gate.iter().filter(|l| l.contains(&key)).collect();
        if lines.iter().any(|l| l.contains(FIXTURE_IN_CARRIED)) {
            "depth"
        } else if lines.iter().any(|l| l.contains(FIXTURE_HOLD_NOT_JUDGED)) {
            "not judged"
        } else {
            "posts"
        }
    };
    depths.iter().map(|&into| (into, verdict(into))).collect()
}

/// #8503: a 1 mm rib has one column across, so no neighbour gives its
/// slope: a plate 0.02 or 0.05 mm in its high edge posted in silence.
#[test]
fn a_plate_in_the_high_edge_of_a_tilted_one_column_rib_is_held_and_one_millimetre_clear_posts() {
    let got = verdicts(1.0, 5.0, &[0.05, 0.02, -1.0]);
    assert_eq!(got, [(0.05, "not judged"), (0.02, "not judged"), (-1.0, "posts")]);
}
