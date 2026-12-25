//! #7436: with no part model, a Drill's source is the stock itself. Its R-plane law must still read that stock
//! through what the setup's earlier operations removed (#89's prior grid): a Face that cut the top below the R
//! plane makes the rapid down to R travel in air. Without the Face, or with a Face that stops above the R plane,
//! stock really stands there and the Drill is still refused by name. The flute law (#84) reads the same faced
//! surface: a hole too deep for the flute from the raw top fits it from the faced one.
//!
//! Provenance: our own synthetic fixture (a 60 x 60 x 35 block, faced, then drilled from an R plane
//! under the raw top); no vendor material.
//!
//! Gate map (#7436): covers app::operation (generate's drill arm, drill_reach, drill_top).
//! Lane shape: all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

const STOCK_TOP: f64 = 35.0;
const FACED: f64 = 32.0;
const R_PLANE: f64 = 33.0;
const FLOOR: f64 = FACED - 10.0;

fn bench() -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 60.0, dy: 60.0, dz: STOCK_TOP };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    for name in ["EM-0600-4FL", "DR-0600", "DR-0400"] {
        let (_, tool) = catalog().into_iter().find(|(n, _)| *n == name).expect("catalog");
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    // No ImportModel: the stock is the only material, the source of every operation.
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

fn drill(r_plane: f64) -> OpParams {
    let hole = |x: f64| Hole { xy: Point2::new(x, 0.0), radius: 3.0, entry_z: r_plane, floor_z: FLOOR, through: false, stepped: false };
    OpParams::Drill {
        clearance_z: Height::fixed(60.0),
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

/// Create `name` on the stock (the only material) and generate it: the generation error's text, if any.
fn add(world: &World, history: &mut History, name: &str, tool: &str, params: OpParams) -> Result<(), String> {
    let op = CreateOperation::new(world, name, tool, SrcRef::Stock, params).map_err(|e| format!("{e:?}"))?;
    history.execute(world, op);
    super::generate(world, history, name)
}

#[test]
fn a_drill_on_the_stock_under_the_raw_top_generates_after_a_face_took_that_stock_off() {
    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(FACED)).expect("the face generates");
    let r = add(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE));
    assert!(r.is_ok(), "the faced top Z{FACED} is under the R plane Z{R_PLANE}: the drill must generate: {r:?}");
    assert_eq!(super::status(&world, "Drill1"), OpStatus::Ok);
}

#[test]
fn with_no_face_the_raw_stock_still_refuses_the_r_plane() {
    let (world, mut history) = bench();
    let err = add(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE)).err().unwrap_or_default();
    assert!(err.contains("R plane Z") && err.contains("stock top Z"), "the raw top Z{STOCK_TOP} stands over R: {err}");
}

#[test]
fn a_face_that_stops_above_the_r_plane_still_refuses_it() {
    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(R_PLANE + 1.0)).expect("the face generates");
    let err = add(&world, &mut history, "Drill1", "DR-0600", drill(R_PLANE)).err().unwrap_or_default();
    assert!(err.contains("R plane Z") && err.contains("stock top Z"), "the faced top Z{} stands over R: {err}", R_PLANE + 1.0);
}

/// DR-0400 (12 mm of flute) on a hole from Z 30 to Z 20, R over the raw top: only the flute law can refuse it.
fn deep_drill() -> OpParams {
    let OpParams::Drill { clearance_z, cycle, peck, dwell, feed, plunge_feed, cross, break_through, break_through_from, picks, .. } =
        drill(STOCK_TOP + 1.0)
    else {
        unreachable!()
    };
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.0, entry_z: 30.0, floor_z: 20.0, through: false, stepped: false };
    OpParams::Drill {
        clearance_z,
        retract_z: Some(Height::fixed(STOCK_TOP + 1.0)),
        top_z: Height::fixed(STOCK_TOP + 1.0),
        bottom_z: None,
        cycle,
        peck,
        dwell,
        feed,
        plunge_feed,
        holes: vec![hole],
        cross,
        break_through,
        break_through_from,
        picks, deep_peck: None,
    }
}

#[test]
fn the_flute_reaches_from_the_faced_top_of_a_stock_source() {
    let (world, mut history) = bench();
    add(&world, &mut history, "Face1", "EM-0600-4FL", face(30.0)).expect("the face generates");
    let r = add(&world, &mut history, "Drill1", "DR-0400", deep_drill());
    assert!(r.is_ok(), "10 mm from the faced top Z30 fits a 12 mm flute: the drill must generate: {r:?}");
}

#[test]
fn with_no_face_the_flute_is_still_short_of_the_raw_top() {
    let (world, mut history) = bench();
    let err = add(&world, &mut history, "Drill1", "DR-0400", deep_drill()).err().unwrap_or_default();
    assert!(err.contains("deep from the stock surface") && err.contains("flute"), "15 mm from the raw top Z{STOCK_TOP}: {err}");
}
