//! #5766: a Drill's hole-to-hole rapid rides at its R (retract) plane. When
//! an earlier Face cut the stock down under that plane, the rapid travels
//! through air and Verify must not hold the post; where stock really stands
//! (no Face ahead, a Face that stops above the plane, an R plane under the
//! faced top, a Face that left stock at the holes' XY) it must still hold.
//!
//! Provenance: our own synthetic fixture (a 60 x 60 x 35 block, the shop
//! rule "never traverse through uncut stock"); no vendor material.
//!
//! Gate map (#5766): covers app::operation (clearance_stock's re-read),
//! sim::verify (prior_traverse), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

const STOCK_TOP: f64 = 35.0;
const FACED: f64 = 32.0;
const R_PLANE: f64 = 34.0;
const FLOOR: f64 = FACED - 10.0;

fn bench() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: STOCK_TOP };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    for name in ["EM-0600-4FL", "DR-0600"] {
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == name).expect("catalog");
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    // The part ends at the hole floors: the drills cut stock above it.
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, FLOOR))));
    (world, history)
}

fn face(cut: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 4.0,
        clearance_z: Height::fixed(60.0),
        cut_z: Height::fixed(cut),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn hole(x: f64) -> Hole {
    Hole { xy: Point2::new(x, 0.0), radius: 3.0, entry_z: FACED, floor_z: FLOOR, through: false, stepped: false }
}

fn drill(r_plane: f64) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(60.0),
        // The rapid between holes rides at Retract; the R plane of the
        // cycle is Top of Part. The issue sets both to one height.
        retract_z: Some(Height::fixed(r_plane)),
        top_z: Height::fixed(r_plane),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-15.0), hole(15.0)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(), deep_peck: None,
    }
}

fn create(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) -> Result<(), String> {
    let src = if name.starts_with("Face") { SrcRef::Stock } else { SrcRef::Entity("part".into()) };
    let op = CreateOperation::new(world, name, tool, src, params).map_err(|e| format!("{e:?}"))?;
    history.execute(world, op);
    history.execute(world, GenerateOperation::new(world, name).map_err(|e| format!("{e:?}"))?);
    Ok(())
}

fn add(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) {
    create(world, history, name, tool, params).expect(name);
}

/// The cached drill's lateral rapids that are convicted.
fn held_links(world: &World) -> Vec<usize> {
    let e = model::find_by_name(world, "Drill1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("path");
    let links: Vec<usize> = tp
        .path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6)
        .map(|(i, _)| i)
        .collect();
    assert!(!links.is_empty(), "the drill must link its holes by a lateral rapid: {:?}", tp.path.moves);
    tp.warnings.iter().filter_map(|w| match *w { Warning::RapidInStock { at } if links.contains(&at) => Some(at), _ => None }).collect()
}

#[test]
fn a_hole_to_hole_rapid_at_the_r_plane_over_a_faced_top_is_air() {
    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(FACED));
    add(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE));
    let e = model::find_by_name(&world, "Drill1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("path");
    assert!(
        tp.path.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.from.z == R_PLANE && m.to.z == R_PLANE && m.from.x != m.to.x),
        "the link rides at R: {:?}",
        tp.path.moves
    );
    assert!(held_links(&world).is_empty(), "the faced top is Z{FACED}, R is Z{R_PLANE}: {:?}", tp.warnings);
    let posted = posting::post_setup_unwritten(&world).map(|_| ());
    assert!(posted.is_ok(), "the program posts once the rapid is air: {posted:?}");
}

/// The door of the drill refuses an R plane that the stock the program
/// ahead leaves still stands over: raw stock, a Face that stops above R,
/// an R under the faced top. Nothing is generated, nothing can post.
#[test]
fn an_r_plane_that_stock_still_stands_over_is_refused() {
    let (world, mut history) = bench();
    let err = create(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE)).expect_err("no face ahead");
    assert!(err.contains("R plane"), "{err}");

    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(R_PLANE + 0.5));
    let err = create(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE)).expect_err("a face above R");
    assert!(err.contains("R plane"), "{err}");

    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(FACED));
    let err = create(&world, &mut history, "Drill1", "DR-0600", drill(FACED - 1.0)).expect_err("R under the faced top");
    assert!(err.contains("R plane"), "{err}");
}
