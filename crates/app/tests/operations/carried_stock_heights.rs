//! #7976: the heights of a tilted operation, the stock radius of a rotary
//! operation and the clearance advice read the stock a `FromPrevious` setup
//! stands on, never the block `CreateSetup` copied into it.
//! Provenance: original synthetic blocks; expected heights are hand math.
//! Gate map: covers app::operation (tilt_heights, frame, radial_heights,
//! clearance_stock), app::setup_stock.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel,
    RegenerateProgram, SetSetupMachine, SetSetupRelative, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::model;
use camcraft_app::operation::{
    Height, HeightReference, OpFrame, OpParams, RadialHeight, RadialSource, SrcRef, Tilt, clearance_in_stock_advice,
    fold_height, radial_context_about,
};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;
use camcraft_app::tools::catalog;
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";
const SETUP2: Option<&str> = Some("Setup2");

fn at_z(z: f64) -> Location {
    Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() }
}

fn tilt() -> Tilt {
    Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 5.0] }
}

fn face(clearance: Height, cut: Height, tilt: Option<Tilt>) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: clearance,
        cut_z: cut,
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// `part` in `shape` on Setup1; Setup2 has the copied block and takes what
/// Setup1 leaves.
fn two_setups(part: Mesh, shape: StockShape, z: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part));
    h.execute(&world, SetStock::new(&world, shape, at_z(z)).expect("stock1"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    (world, h)
}

fn block() -> (World, History) {
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0));
    two_setups(part, StockShape::Box { dx: 60.0, dy: 60.0, dz: 26.0 }, -2.0)
}

/// Replace the Setup1 stock, and leave Setup2 active.
fn restock(world: &World, h: &mut History, shape: StockShape, z: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate Setup1"));
    h.execute(world, SetStock::new(world, shape, at_z(z)).expect("restock"));
    h.execute(world, ActivateSetup::new(world, SETUP2).expect("activate Setup2"));
}

/// The local top and bottom of a block of half depth `y` over Z-2..24 about
/// the 45-degree X index: the axis is (0, -s, c) from the origin (0, 0, 5).
fn by_hand(y: f64) -> (f64, f64) {
    let s = 0.5_f64.sqrt();
    (s * y + s * (24.0 - 5.0), -s * y + s * (-2.0 - 5.0))
}

#[test]
fn tilted_heights_follow_the_carried_stock_when_it_grows_and_shrinks() {
    let (world, mut h) = block();
    let op = OpFrame::new(Some("Setup2".into()), Some(tilt()));
    let frame = op.checked_frame().expect("letters").expect("a frame");
    let top = Height::of(HeightReference::TopOfStock, 0.0);
    let bottom = Height::of(HeightReference::BottomOfStock, 0.0);
    for dy in [60.0, 100.0, 40.0] {
        restock(&world, &mut h, StockShape::Box { dx: 60.0, dy, dz: 26.0 }, -2.0);
        let copy = model::stock_world_aabb_for(&world, SETUP2).expect("the copied block");
        assert!((copy.max.y - 30.0).abs() < 1e-6, "Setup2 keeps its old copy: {copy:?}");
        let (hi, lo) = by_hand(dy * 0.5);
        for (height, want) in [(top, hi), (bottom, lo)] {
            let local = op.height_z_local(&world, height).expect("the seam's height");
            assert!((local - want).abs() < 1e-6, "seam, dy {dy}: {local} vs {want}");
            let fold = fold_height(&world, SETUP2, None, Some(&frame), height).expect("the fold's height") - 5.0;
            assert!((fold - want).abs() < 1e-6, "fold, dy {dy}: {fold} vs {want}");
        }
    }
}

#[test]
fn a_tilted_face_over_grown_carried_stock_clears_it() {
    let (world, mut h) = block();
    h.execute(&world, ActivateSetup::new(&world, SETUP2).expect("activate Setup2"));
    let params = face(
        Height::of(HeightReference::TopOfStock, 5.0),
        Height::of(HeightReference::TopOfStock, -2.0),
        Some(tilt()),
    );
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Entity("part".into()), params).expect("Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate"));
    restock(&world, &mut h, StockShape::Box { dx: 100.0, dy: 100.0, dz: 26.0 }, -2.0);
    h.execute(&world, RegenerateProgram::new(&world));

    let frame = OpFrame::new(None, Some(tilt())).checked_frame().expect("letters").expect("a frame");
    let e = model::find_by_name(&world, "Face2").expect("Face2");
    let tp = model::toolpath_of(&world, &e).expect("a path");
    let highest = tp.path.moves.iter().map(|m| frame.z_local(m.to)).fold(f64::NEG_INFINITY, f64::max);
    let want = by_hand(50.0).0 + 5.0;
    assert!((highest - want).abs() < 1e-6, "clearance over the carried block: {highest} vs {want}");
    assert!(
        !tp.warnings.iter().any(|w| matches!(w, Warning::RapidInStock { .. } | Warning::FirstTraverseLow { .. })),
        "{:?}",
        tp.warnings
    );
}

/// A standing round bar of radius `r`, Z0..16.
fn bar(r: f64) -> Mesh {
    let at = |j: usize, rho: f64, z: f64| {
        let th = std::f64::consts::TAU * (j % 16) as f64 / 16.0;
        Point3::new(rho * th.cos(), rho * th.sin(), z)
    };
    let facets = (0..16).flat_map(|j| {
        let (a, b, c, d) = (at(j, r, 0.0), at(j + 1, r, 0.0), at(j + 1, r, 16.0), at(j, r, 16.0));
        [
            Triangle::new(a, b, c),
            Triangle::new(a, c, d),
            Triangle::new(at(0, 0.0, 0.0), b, a),
            Triangle::new(at(0, 0.0, 16.0), d, c),
        ]
    });
    Mesh::from_facets(facets.collect())
}

#[test]
fn the_rotary_stock_radius_is_the_carried_bars() {
    let (world, mut h) = two_setups(bar(6.0), StockShape::Cylinder { diameter: 12.4, height: 16.0 }, 0.0);
    let src = SrcRef::Entity("part".into());
    for dia in [12.4, 20.0, 12.2] {
        restock(&world, &mut h, StockShape::Cylinder { diameter: dia, height: 16.0 }, 0.0);
        let rho = radial_context_about(&world, SETUP2, &src, None).expect("the bar's axis").stock_rho.expect("a radius");
        assert!((rho - dia * 0.5).abs() < 1e-6, "d{dia}: {rho}");
    }
}

#[test]
fn a_refused_carry_gives_no_tilted_height_and_names_itself_to_the_radii() {
    // Box stock: a round one refuses the skew turn at the link itself.
    let (world, mut h) = two_setups(bar(6.0), StockShape::Box { dx: 14.0, dy: 14.0, dz: 16.0 }, 0.0);
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [30.0, 0.0, 0.0]).expect("skew turn"));
    let op = OpFrame::new(Some("Setup2".into()), Some(tilt()));
    let frame = op.checked_frame().expect("letters").expect("a frame");
    let top = Height::of(HeightReference::TopOfStock, 0.0);
    // #5435: the 30 degree turn about X carries. By hand: the link turns the
    // part about its bounds centre (0, 0, 8), so the 14 x 14 x 16 box
    // (X, Y -7..7, Z 0..16) leans about X through that point: a corner at
    // (y, 8 + w) goes to y' = y cos 30 - w sin 30, z' = 8 + y sin 30 + w cos 30.
    // The 45 degree tilt reads z_local = s (z' - 5) - s y', s = sqrt(1/2)
    // (its axis is (0, -s, s) from (0, 0, 5)), so
    //   z_local = s (3 + y (sin 30 - cos 30) + w (sin 30 + cos 30)),
    // highest at the corner y = -7, w = +8:
    //   s (3 + 7 (cos 30 - sin 30) + 8 (cos 30 + sin 30)) = s (3.5 + 15 cos 30)
    //   = 0.70711 x 16.49038 = 11.66046.
    let s = 0.5_f64.sqrt();
    let want = s * (3.5 + 15.0 * 30f64.to_radians().cos());
    assert!((want - 11.660_46).abs() < 1e-5, "the arithmetic above: {want}");
    let local = op.height_z_local(&world, top).expect("the carried top through the skew turn");
    assert!((local - want).abs() < 1e-6, "seam: {local} vs {want}");
    let fold = fold_height(&world, SETUP2, None, Some(&frame), top).expect("the fold's carried top") - 5.0;
    assert!((fold - want).abs() < 1e-6, "fold: {fold} vs {want}");
    // A refused carry (#404, a machine change) still gives no tilted height.
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("Setup2's own machine"));
    assert!(model::stock_world_aabb_for(&world, SETUP2).is_some(), "the copied block is still there");
    assert_eq!(op.height_z_local(&world, top), None);
    assert_eq!(fold_height(&world, SETUP2, None, Some(&frame), top), None);
    let why = radial_context_about(&world, SETUP2, &SrcRef::Entity("part".into()), None).err().expect("refused");
    assert!(why.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{why}");
}

#[test]
fn the_clearance_advice_reads_the_carried_top() {
    let (world, mut h) = block();
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    let advice = |world: &World| {
        let params = face(Height::fixed(19.0), Height::fixed(15.0), None);
        clearance_in_stock_advice(world, SETUP2, &SrcRef::Entity("part".into()), &params, None)
    };
    // Flipped about the part: the copied block tops at Z18, under the plane.
    assert_eq!(advice(&world), None);
    // The Setup1 stock grows down to Z-5: the carried top is Z21.
    restock(&world, &mut h, StockShape::Box { dx: 60.0, dy: 60.0, dz: 29.0 }, -5.0);
    let word = advice(&world).expect("a clearance inside the carried stock is named");
    assert!(word.contains("21.000"), "{word}");
}

fn rotary_contour_with_part_clearance() -> OpParams {
    OpParams::RotaryContour {
        tolerance: 0.1,
        chord_tolerance: None,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(14.0),
        bottom_z: Height::fixed(2.0),
        clearance_r: Some(RadialHeight::of(RadialSource::ModelMaxRadius, 1.0)),
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: camcraft_app::multiaxis::RotaryLead::None,
        stated_axis: None,
        picks: Default::default(),
    }
}

#[test]
fn rotary_radial_gate_refuses_under_carried_stock_and_when_origin_has_no_stock() {
    let part = bar(6.0);
    // Refused with own d24 stock, with carried d20 stock, under the carried
    // skew-turned box, and with a refused carry.
    let (world, mut h) = two_setups(part.clone(), StockShape::Cylinder { diameter: 24.0, height: 16.0 }, 0.0);
    h.execute(&world, ActivateSetup::new(&world, SETUP2).expect("activate Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own"));
    let bn = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", bn.clone()).expect("ball tool"));
    let err = CreateOperation::new(&world, "RC_own", "BN-0600", SrcRef::Entity("part".into()), rotary_contour_with_part_clearance())
        .err()
        .expect("own d24 refuses clearance r7")
        .to_string();
    assert!(err.contains("stands inside"), "{err}");

    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    restock(&world, &mut h, StockShape::Cylinder { diameter: 20.0, height: 16.0 }, 0.0);
    let err = CreateOperation::new(&world, "RC_carried", "BN-0600", SrcRef::Entity("part".into()), rotary_contour_with_part_clearance())
        .err()
        .expect("carried d20 refuses clearance r7")
        .to_string();
    assert!(err.contains("stands inside"), "{err}");

    // Box stock: a round one refuses the skew turn at the link itself.
    let (skew_world, mut h_skew) = two_setups(part.clone(), StockShape::Box { dx: 14.0, dy: 14.0, dz: 16.0 }, 0.0);
    h_skew.execute(&skew_world, AddTool::new(&skew_world, "BN-0600", bn.clone()).expect("ball tool"));
    h_skew.execute(&skew_world, ActivateSetup::new(&skew_world, SETUP2).expect("activate Setup2"));
    h_skew.execute(&skew_world, SetSetupRelative::link(&skew_world, "Setup2", "Setup1", [30.0, 0.0, 0.0]).expect("skew turn"));
    // #5435: the skew turn carries, and the box turns with the bar: about the
    // bar's own axis its 14 x 14 section reaches the corner, sqrt(7^2 + 7^2)
    // = 9.899, outside the clearance r 6 + 1 = 7.
    let err = CreateOperation::new(&skew_world, "RC_skew", "BN-0600", SrcRef::Entity("part".into()), rotary_contour_with_part_clearance())
        .err()
        .expect("the carried, turned box refuses clearance r7")
        .to_string();
    assert!(err.contains("stands inside") && err.contains("9.899"), "{err}");
    // A refused carry (#404, a machine change) refuses at creation by name.
    h_skew.execute(&skew_world, SetSetupMachine::builtin(&skew_world, "Setup2", "Tormach 770M").expect("Setup2's own machine"));
    let err = CreateOperation::new(&skew_world, "RC_skew", "BN-0600", SrcRef::Entity("part".into()), rotary_contour_with_part_clearance())
        .err()
        .expect("refused carry refuses at creation")
        .to_string();
    assert!(err.contains(CARRY_MACHINE_CHANGE_REFUSAL), "{err}");

    // Refused at creation when Setup1 has no stock for a FromPrevious setup.
    let no_stock = new_world();
    let mut h2 = History::default();
    h2.execute(&no_stock, ImportModel::from_mesh("part", part));
    h2.execute(&no_stock, AddTool::new(&no_stock, "BN-0600", bn).expect("ball tool"));
    h2.execute(&no_stock, CreateSetup::new(&no_stock, Some("Setup1"), None).expect("Setup1"));
    h2.execute(&no_stock, CreateSetup::new(&no_stock, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h2.execute(&no_stock, SetSetupStockSource::new(&no_stock, "Setup2", StockSource::FromPrevious).expect("carry"));
    h2.execute(&no_stock, ActivateSetup::new(&no_stock, SETUP2).expect("activate Setup2"));
    let err = CreateOperation::new(&no_stock, "RC_none", "BN-0600", SrcRef::Entity("part".into()), rotary_contour_with_part_clearance())
        .err()
        .expect("missing Setup1 stock refuses at creation")
        .to_string();
    assert!(err.contains("Setup1") && err.contains("has no stock to carry"), "{err}");
    let why = radial_context_about(&no_stock, SETUP2, &SrcRef::Entity("part".into()), None)
        .err()
        .expect("radial_context_about refuses too");
    assert!(why.contains("Setup1") && why.contains("has no stock to carry"), "{why}");
}
