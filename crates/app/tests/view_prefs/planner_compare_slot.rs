//! #4897: Trochoidal Slot on the V2 path planner beside the old planner: the
//! path clears the slot, the post holds it, and each option that V2 does not
//! plan is refused by name and leaves no path. The laws of the moves (load,
//! walls, floor, returns) are in `machining2d/trochoid_v2_tests.rs`.
//! Provenance: our own tests, specced from the "Done means" of the issue.
//!
//! Gate map (#4897): covers app::operation (generate/v2, generate/v2/trochoid,
//! planner_choice), app::posting (posting_review).

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock, SetWcsOrigin};
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::geometry::{Point3, quat_from_euler};
use camcraft_app::machining2d::TrochoidReturn;
use camcraft_app::model;
use camcraft_app::operation::planner_choice::{Planner, planner_env_override, set_planner_choice};
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::path_picks::PathPick;
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_motion::quality::{QualitySpec, measure, rest_area, stock_for};
use flecs_ecs::prelude::World;

const OP: &str = "Slot1";
const LEN: f64 = 24.0;
const WIDTH: f64 = 12.0;
const TOP: f64 = 10.0;
const FLOOR: f64 = 6.0;

fn slot() -> OpParams {
    let mut p = operation::seed_params(OpType::TrochoidalSlot.ordinal());
    if let OpParams::TrochoidalSlot { a, b, width, step, ret, clearance_z, retract_z, top_z, bottom_z, stepdown, .. } = &mut p {
        (*a, *b, *width, *step) = (Point2::new(-0.5 * LEN, 0.0), Point2::new(0.5 * LEN, 0.0), WIDTH, 0.8);
        (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(20.0), Some(Height::fixed(12.0)), Height::fixed(TOP), Height::fixed(FLOOR));
        (*stepdown, *ret) = (2.0, TrochoidReturn::Microlift { height: 0.3 });
    }
    p
}

fn job(tool: &str, stock_top: f64, p: OpParams) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(-30.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: stock_top }, at).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, tool, t).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, OP, tool, SrcRef::Stock, p).expect("create"));
    (world, h)
}

fn plan(world: &World, h: &mut History, v2: bool) -> Result<Toolpath, String> {
    set_planner_choice(world, v2);
    let e = model::find_by_name(world, OP).expect("op");
    match GenerateOperation::new(world, OP) {
        Ok(cmd) => {
            h.execute(world, cmd);
            Ok(model::toolpath_of(world, &e).expect("a path").path)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// The largest contact load of the moves and the area (mm2) they leave above `z`.
fn read(path: &Toolpath, z: f64) -> (f64, f64) {
    let wall = (0..=64).map(|i| std::f64::consts::PI * (f64::from(i) / 64.0 - 0.5));
    let end = |s: f64| wall.clone().map(move |t| Point2::new(s * (0.5 * LEN + 0.5 * WIDTH * t.cos()), s * 0.5 * WIDTH * t.sin()));
    let slot = Region::new(vec![Loop::new(end(1.0).chain(end(-1.0)).collect()).expect("wall")]).expect("slot");
    let spec = QualitySpec::new(6.0);
    let mut st = stock_for(&slot, TOP, FLOOR, 6.0, &spec).expect("stock");
    let load = measure(path, &mut st, &spec).expect("measure").max_load();
    let inner = slot.offset(-0.15).expect("inner");
    (load, rest_area(&st, &inner, z).expect("rest"))
}

#[test]
fn v2_trochoidal_slot_clears_the_slot_within_the_limit_and_is_held() {
    assert_eq!(planner_env_override(), None, "CAMCRAFT_PLANNER is set: unset it to run this pin");
    let (world, mut h) = job("EM-0600-4FL", TOP, slot());
    let old = plan(&world, &mut h, false).expect("v1 generates");
    let path = plan(&world, &mut h, true).expect("v2 generates");
    assert_ne!(old.moves, path.moves);
    let ((old_load, old_rest), (load, rest)) = (read(&old, FLOOR), read(&path, FLOOR));
    // The seeded limit is 90 deg of contact: half of the diameter.
    assert!(load > 0.05 && load <= 0.5, "v2 load {load}, v1 {old_load}");
    assert_eq!(rest, 0.0, "v2 leaves {rest} mm2 on the floor, v1 {old_rest}");
    // The seeded smoothing radius has no use in V2, and the path says so.
    assert!(path.notes.iter().any(|n| n.contains("the smoothing radius")), "{:?}", path.notes);
    // Shown and simulated, never posted; the existing checks pass the path.
    let held = verification_gate(&world);
    assert!(held.iter().any(|p| p.contains("experimental (DEBUGGING V2 PATHS)") && p.contains(OP)), "{held:?}");
    let blocking: Vec<_> = held.iter().filter(|p| !p.contains("experimental")).collect();
    assert!(blocking.is_empty(), "the existing checks pass the V2 path: {blocking:?}");
    assert_eq!(plan(&world, &mut h, false).expect("v1 again").moves, old.moves, "the old planner does not change");
}

#[test]
fn v2_trochoidal_slot_cuts_stock_over_top_of_part_and_follows_a_rotated_wcs() {
    let (world, mut h) = job("EM-0600-4FL", TOP + 1.5, slot());
    let path = plan(&world, &mut h, true).expect("stock over Top of Part");
    assert!(path.moves.iter().any(|m| (m.to.z - TOP).abs() < 1e-9), "Top of Part is a level");
    let straight = plan(&world, &mut h, true).expect("again");
    let wcs = Location { pos: Point3::new(4.0, -3.0, 0.0), rot: quat_from_euler(0.0, 0.0, 90_f64.to_radians()) };
    h.execute(&world, SetWcsOrigin::new(&world, wcs).expect("place G54"));
    let turned = plan(&world, &mut h, true).expect("a rotated WCS");
    let span = |p: &Toolpath| {
        let x = p.moves.iter().map(|m| m.to.x);
        x.clone().fold(f64::MIN, f64::max) - x.fold(f64::MAX, f64::min)
    };
    let (a, b) = (span(&straight), span(&turned));
    assert!((a - b).abs() < 0.01, "the slot stays in its place: {a} and {b}");
}

#[test]
fn v2_trochoidal_slot_refuses_each_option_it_does_not_plan_by_name() {
    let edit = |f: &dyn Fn(&mut OpParams)| {
        let mut p = slot();
        f(&mut p);
        p
    };
    let climb = edit(&|p| if let OpParams::TrochoidalSlot { climb, .. } = p { *climb = false });
    let band = edit(&|p| if let OpParams::TrochoidalSlot { loop_width, .. } = p { *loop_width = Some(4.0) });
    let pick = edit(&|p| {
        if let OpParams::TrochoidalSlot { picks, .. } = p {
            picks.start = vec![PathPick::xy(Point2::new(0.5 * LEN, 0.0))];
        }
    });
    let marks = |p: &OpParams| Planner { env: None, v2: true }.plans_v2(p);
    assert!(marks(&slot()), "the stamp counts a V2 path");
    for (p, want) in [(climb, "conventional milling"), (band, "Loop width"), (pick, "start or exit picks")] {
        assert!(!marks(&p), "{want}: the v1 path stays current under V2");
        let (world, mut h) = job("EM-0600-4FL", TOP, p);
        let e = plan(&world, &mut h, true).expect_err(want);
        assert!(e.contains("V2 trochoidal slot") && e.contains(want), "{e}");
        assert!(!plan(&world, &mut h, false).expect("the old planner plans it").moves.is_empty());
    }
    let (world, mut h) = job("BB-0600-R1", TOP, slot());
    let e = plan(&world, &mut h, true).expect_err("a bull-nose");
    assert!(e.contains("plans a flat end mill only"), "{e}");
}
