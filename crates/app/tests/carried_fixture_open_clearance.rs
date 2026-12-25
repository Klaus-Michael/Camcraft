//! #8503: on a carried stock with no continuous history, a fixture is
//! named as not judged only within one grid cell of material in X and Y,
//! and within the slope to the next columns in Z (at most four cells).
//! That slope is the step along X plus the step along Y. A fixture that
//! spans the part (two jaws in one mesh, the built-in vise, four walls)
//! always holds column centres in its box, so the box alone cannot say
//! how near its steel is: its mesh does. Two stocks have no such history:
//! a stock model that is not a closed mesh, and each stock that a setup
//! takes over through a tilted turn, a plain box included.
//!
//! Gate map (#8503): covers app::fixture_carried (carried_fixture_problems,
//! fixture_depth's one-cell rule on the mesh), sim::stock_sim (carry_tilted).
//! Provenance: our own fixtures over the hat of `carried_fixture_shape` and
//! a faced block; no vendor material consulted.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, InsertVise, SetSetupStockSource, SetStock, VisePlacement,
};
use camcraft_app::fixture_carried::{FIXTURE_HOLD_NOT_JUDGED, FIXTURE_IN_CARRIED};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::incoming_body;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{posting, vise};

use super::f0_carried_fixture_shape::{
    TOOL, add_jaws, assert_open_carried, face, mesh_of, open_mesh_hat, refusals, soft_jaws,
};

/// The lines of the post gate that name a hold on the carried stock.
fn hold_lines(world: &World) -> Vec<String> {
    posting::verification_gate(world)
        .into_iter()
        .filter(|l| l.contains(FIXTURE_HOLD_NOT_JUDGED) || l.contains(FIXTURE_IN_CARRIED))
        .collect()
}

fn assert_not_judged(world: &World, what: &str) {
    let r = hold_lines(world);
    assert!(
        r.len() == 1 && r[0].contains(FIXTURE_HOLD_NOT_JUDGED),
        "{what} is held as not judged: {r:?}"
    );
}

fn assert_posts(world: &World, what: &str) {
    let r = hold_lines(world);
    assert!(r.is_empty(), "{what} posts: {r:?}");
}

/// Two jaws in one mesh, `clear` from the 50 mm section on each side.
fn two_jaws(clear: f64) -> Mesh {
    let y = 25.0 + clear;
    mesh_of(&[
        (
            Point3::new(-20.0, -y - 15.0, 0.0),
            Point3::new(20.0, -y, 5.0),
        ),
        (Point3::new(-20.0, y, 0.0), Point3::new(20.0, y + 15.0, 5.0)),
    ])
}

#[test]
fn two_jaws_in_one_mesh_are_held_within_one_cell_and_post_beyond_it() {
    for (clear, held) in [(-0.15, true), (0.05, true), (0.5, false), (2.0, false)] {
        let (world, mut h) = open_mesh_hat();
        assert_open_carried(&world);
        add_jaws(&world, &mut h, two_jaws(clear));
        let what = format!("a pair of jaws {clear} mm clear");
        if held {
            assert_not_judged(&world, &what);
        } else {
            assert_posts(&world, &what);
        }
    }
}

#[test]
fn a_builtin_vise_on_open_mesh_stock_is_held_at_contact_and_posts_one_millimetre_clear() {
    for (clear, held) in [(0.0, true), (1.0, false)] {
        let (world, mut h) = open_mesh_hat();
        assert_open_carried(&world);
        let mut p = vise::size("5 in").expect("5 in").params(50.0 + 2.0 * clear);
        p.jaw_height = 5.0;
        let at = VisePlacement::At(Location {
            pos: Point3::new(0.0, 25.0 + clear, 0.0),
            ..Default::default()
        });
        let cmd = InsertVise::new(&world, &p, Some("Setup2"), at).expect("vise");
        h.execute(&world, cmd);
        let what = format!("a vise {clear} mm clear");
        if held {
            assert_not_judged(&world, &what);
        } else {
            assert_posts(&world, &what);
        }
    }
}

/// A 60 x 60 x 20 box stock faced to Z 19 in Setup1; Setup2 takes it over
/// turned 30 degrees about X.
fn tilted_block() -> (World, History) {
    tilted_about([30.0, 0.0, 0.0])
}

/// [`tilted_block`] turned by `deg` (about X, then Y, then Z).
fn tilted_about(deg: [f64; 3]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(
        Point3::new(-30.0, -30.0, 0.0),
        Point3::new(30.0, 30.0, 19.0),
    );
    h.execute(&world, ImportModel::from_mesh("part", part));
    let block = StockShape::Box {
        dx: 60.0,
        dy: 60.0,
        dz: 20.0,
    };
    let stock = SetStock::new(&world, block, Location::default()).expect("stock");
    h.execute(&world, stock);
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    let first = CreateSetup::new(&world, None, None).expect("materialize Setup1");
    h.execute(&world, first);
    let top = CreateOperation::new(&world, "Top", TOOL, SrcRef::Stock, face(19.0)).expect("create");
    h.execute(&world, top);
    h.execute(
        &world,
        GenerateOperation::new(&world, "Top").expect("generate"),
    );
    let second = CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2");
    h.execute(&world, second);
    let turn = AlignPartToSetup::angles(&world, "Setup2", deg).expect("tilt");
    h.execute(&world, turn);
    // The turned block reaches about Z 33: the next face starts above it.
    let mut above = face(32.0);
    if let OpParams::Face { clearance_z, .. } = &mut above {
        *clearance_z = Height::fixed(60.0);
    }
    let next = CreateOperation::new(&world, "Next", TOOL, SrcRef::Stock, above).expect("create");
    h.execute(&world, next);
    h.execute(
        &world,
        GenerateOperation::new(&world, "Next").expect("generate"),
    );
    (world, h)
}

/// Four walls round the box of Setup2's carried body, `clear` from it.
fn walls(world: &World, clear: f64) -> Mesh {
    let body = incoming_body(world, "Setup2").expect("carried");
    assert!(
        !body.has_continuous_history(),
        "a tilted turn keeps no continuous history"
    );
    assert!(
        body.dex.cell < 1.0,
        "1 mm is over one cell: {}",
        body.dex.cell
    );
    let (lo, hi) = body.bounds().expect("material");
    let (x0, x1, y0, y1) = (lo.x - clear, hi.x + clear, lo.y - clear, hi.y + clear);
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let (z0, z1) = (lo.z, hi.z);
    mesh_of(&[
        (p(x0 - 10.0, y0 - 10.0, z0), p(x0, y1 + 10.0, z1)),
        (p(x1, y0 - 10.0, z0), p(x1 + 10.0, y1 + 10.0, z1)),
        (p(x0, y0 - 10.0, z0), p(x1, y0, z1)),
        (p(x0, y1, z0), p(x1, y1 + 10.0, z1)),
    ])
}

#[test]
fn a_box_stock_taken_over_through_a_tilt_is_held_at_contact_and_posts_one_millimetre_clear() {
    for (clear, held) in [(0.0, true), (1.0, false), (10.0, false)] {
        let (world, mut h) = tilted_block();
        let m = walls(&world, clear);
        add_jaws(&world, &mut h, m);
        let what = format!("four walls {clear} mm clear of a tilted block");
        if held {
            assert_not_judged(&world, &what);
        } else {
            assert_posts(&world, &what);
        }
    }
}

/// The high edge of the faced block (y 30, z 19) after the 30 degree
/// turn about X about the part centre (z 9.5). Column centres sit below
/// that edge, so a plate 0.1 mm under it is in the ridge and above every
/// centre.
fn ridge_z() -> f64 {
    let pivot_z = 9.5;
    let rad = 30.0_f64.to_radians();
    pivot_z + 30.0 * rad.sin() + (19.0 - pivot_z) * rad.cos()
}

/// One plate over the carried body, its floor at `z` and its top 4 mm up.
fn plate_at(world: &World, z: f64) -> Mesh {
    let body = incoming_body(world, "Setup2").expect("carried");
    let (lo, hi) = body.bounds().expect("material");
    mesh_of(&[(
        Point3::new(lo.x - 1.0, lo.y - 1.0, z),
        Point3::new(hi.x + 1.0, hi.y + 1.0, z + 4.0),
    )])
}

#[test]
fn a_plate_0_1_mm_in_the_ridge_of_a_tilted_block_is_held_and_one_millimetre_clear_posts() {
    let ridge = ridge_z();
    let (world, mut h) = tilted_block();
    let body = incoming_body(&world, "Setup2").expect("carried");
    assert!(!body.has_continuous_history());
    assert!(
        body.dex.cell < 0.5,
        "the ridge gap stays under half a millimetre: {}",
        body.dex.cell
    );
    let (_, hi) = body.bounds().expect("material");
    let into = ridge - 0.1;
    assert!(
        into > hi.z,
        "0.1 mm in the ridge sits above every column centre ({into} vs {})",
        hi.z
    );
    add_jaws(&world, &mut h, plate_at(&world, into));
    assert_not_judged(&world, "a plate 0.1 mm in the ridge");

    let (world, mut h) = tilted_block();
    add_jaws(&world, &mut h, plate_at(&world, ridge + 1.0));
    assert_posts(&world, "a plate 1 mm clear of the ridge");
}

/// #8761: a plate below a tilted block, 0.05 mm in its low edge, is not
/// judged; 1 mm clear below that edge posts. Guards the floor pad.
#[test]
fn a_plate_0_05_mm_in_the_low_edge_of_a_tilted_block_is_held_and_one_millimetre_clear_posts() {
    let low = 19.0 - ridge_z();
    let (world, mut h) = tilted_block();
    let body = incoming_body(&world, "Setup2").expect("carried");
    let (lo, _) = body.bounds().expect("material");
    let top = low + 0.05;
    assert!(top < lo.z, "below every column floor ({top} vs {})", lo.z);
    add_jaws(&world, &mut h, plate_at(&world, top - 4.0));
    assert_not_judged(&world, "a plate 0.05 mm in the low edge");

    let (world, mut h) = tilted_block();
    add_jaws(&world, &mut h, plate_at(&world, low - 5.0));
    assert_posts(&world, "a plate 1 mm clear of the low edge");
}

/// World Z of the high corner of the faced block (x -30, y 30, z 19)
/// after a turn about X then Y about the part centre (z 9.5).
fn corner_z(x_deg: f64, y_deg: f64) -> f64 {
    let pivot_z = 9.5;
    let (sx, cx) = x_deg.to_radians().sin_cos();
    let (sy, cy) = y_deg.to_radians().sin_cos();
    let z1 = 30.0 * sx + (19.0 - pivot_z) * cx;
    pivot_z + 30.0 * sy + z1 * cy
}

/// A plate 0.02 mm in a two-axis corner is held; 1 mm clear posts (#8503).
#[test]
fn a_plate_0_02_mm_in_a_two_axis_corner_is_held_and_one_millimetre_clear_posts() {
    let corner = corner_z(5.0, 7.25);
    let (world, mut h) = tilted_about([5.0, 7.25, 0.0]);
    let body = incoming_body(&world, "Setup2").expect("carried");
    assert!(!body.has_continuous_history());
    assert!(
        (body.dex.cell - 0.375).abs() < 1e-6,
        "the measured cell is 0.375 mm: {}",
        body.dex.cell
    );
    let (_, hi) = body.bounds().expect("material");
    let into = corner - 0.02;
    assert!(
        into > hi.z,
        "0.02 mm in the corner sits above every column centre ({into} vs {})",
        hi.z
    );
    add_jaws(&world, &mut h, plate_at(&world, into));
    assert_not_judged(&world, "a plate 0.02 mm in the corner");

    let (world, mut h) = tilted_about([5.0, 7.25, 0.0]);
    add_jaws(&world, &mut h, plate_at(&world, corner + 1.0));
    assert_posts(&world, "a plate 1 mm clear of the corner");
}

/// #8761: a corner tilted 4 and 6 degrees rises by the sum of the two steps;
/// `max` leaves a plate 0.015 mm in that corner silent.
#[test]
fn a_plate_0_015_mm_in_a_four_and_six_degree_corner_is_held() {
    let corner = corner_z(4.0, 6.0);
    let (world, mut h) = tilted_about([4.0, 6.0, 0.0]);
    let body = incoming_body(&world, "Setup2").expect("carried");
    let (_, hi) = body.bounds().expect("material");
    let into = corner - 0.015;
    assert!(into > hi.z, "above column centres ({into} vs {})", hi.z);
    add_jaws(&world, &mut h, plate_at(&world, into));
    assert_not_judged(&world, "a plate 0.015 mm in the 4 and 6 degree corner");
}

#[test]
fn the_own_stock_that_the_message_names_ends_the_hold_after_a_tilt() {
    let (world, mut h) = tilted_block();
    let m = walls(&world, 0.0);
    add_jaws(&world, &mut h, m);
    assert_not_judged(&world, "four walls at a tilted block");
    let own = SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own stock");
    h.execute(&world, own);
    h.execute(
        &world,
        GenerateOperation::new(&world, "Next").expect("generate"),
    );
    let named: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(named.is_empty(), "no line names the fixture: {named:?}");
}

#[test]
fn a_jaw_0_15_mm_into_open_mesh_stock_is_not_silent() {
    // #8503: walls 0.15 mm inside the part, on each side. The column
    // lines miss a wall that thin, and the stock has no continuous
    // history, so the gate used to post with an empty message.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 25.0 - 0.15, 0.0);
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.iter().any(|l| {
            l.contains(FIXTURE_HOLD_NOT_JUDGED)
                || (l.contains(FIXTURE_IN_CARRIED) && l.contains("mm deep"))
        }),
        "a 0.15 mm wall on open-mesh stock must be refused or named not judged: {lines:?}"
    );
}

#[test]
fn a_jaw_half_a_millimetre_into_open_mesh_stock_keeps_its_depth() {
    // A wall the column lines already reach stays a depth. Naming the
    // unread gap must not replace that refusal.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 24.5, 0.0);
    let r = refusals(&world);
    assert!(
        r.len() == 1
            && r[0].contains("fixture 'Soft jaws'")
            && r[0].contains("5.00 mm deep"),
        "{r:?}"
    );
}

#[test]
fn a_nest_within_one_cell_of_open_mesh_stock_is_not_judged_and_has_no_false_depth() {
    // The same stock, nest 0.05 mm clear of the part (the box-stock
    // nest that posts). It is within one cell, so the hold is named as
    // not judged. Naming it must not invent a depth.
    let (world, mut h) = open_mesh_hat();
    assert_open_carried(&world);
    soft_jaws(&world, &mut h, 25.05, 0.0);
    let lines: Vec<String> = posting::verification_gate(&world)
        .into_iter()
        .filter(|l| l.contains("fixture 'Soft jaws'"))
        .collect();
    assert!(
        lines.len() == 1 && lines[0].contains(FIXTURE_HOLD_NOT_JUDGED),
        "held, not judged: {lines:?}"
    );
    assert!(!lines[0].contains("mm deep"), "no false depth: {lines:?}");
    // The cause, the slope and the ways out are in the message.
    for part in [
        "not a closed mesh",
        "tilted between the setups",
        "four cells",
        "give 'Setup2' its own stock",
    ] {
        assert!(lines[0].contains(part), "{part}: {lines:?}");
    }
}
