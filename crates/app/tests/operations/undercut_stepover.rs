//! #8135, #8542: a Slot Undercut refuses a stepover that leaves a strip
//! between two passes, and nothing posts. The document is the issue's
//! slot: 40 mm wide under a 35 mm mouth, floor at Z 8, cut by a 10 x 6 mm
//! T-slot cutter. The display stock (the one engine that cuts under a
//! roof) shows the slot clear at the limit. A shallow Top Z with a
//! lollipop cutter pins that the app passes the material depth to the
//! stepover limit (#8542).
//!
//! Provenance: the issue's own repro; no vendor material.
//!
//! Gate map (#8135, #8542): covers app::operation::slot_undercut_op,
//! motion::machining2d::undercut_reach, app::posting.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams, SlotUndercutOp, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_view::field_view_with;
use camcraft_app::tools::ToolKind;
use camcraft_app::{model, posting};
use flecs_ecs::prelude::World;

fn undercut_at(stepover: f64, top_z: f64) -> OpParams {
    OpParams::SlotUndercut(SlotUndercutOp {
        a: Point2::new(-10.0, 0.0),
        b: Point2::new(10.0, 0.0),
        bulge: 0.0,
        width: 40.0,
        run_in: 15.0,
        neck_slot: 35.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(top_z),
        bottom_z: Height::fixed(8.0),
        stepover,
        feed: 120.0,
        plunge_feed: 60.0,
        climb: true,
        picks: Default::default(),
    })
}

fn undercut(stepover: f64) -> OpParams {
    undercut_at(stepover, 20.0)
}

fn job(stepover: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 20.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = camcraft_app::undercut::cutter(ToolKind::TSlot, 10.0, 6.0, 4.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "TS-10", tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "U", "TS-10", SrcRef::Stock, undercut(stepover)).expect("created; generate judges it"));
    (world, h)
}

#[test]
fn an_undercut_stepover_wider_than_the_head_is_refused_and_does_not_post() {
    for step in [12.0, 15.0, 40.0] {
        let (world, mut h) = job(step);
        let why = GenerateOperation::new(&world, "U").err().map(|e| e.to_string()).expect("strips are refused");
        let want = format!("stepover {step:.3} mm leaves bands the tool cannot reach (at most 10.000 mm");
        assert!(why.contains(&want), "{why}");
        let out = std::env::temp_dir().join(format!("camcraft-8135-{step}-{}.nc", std::process::id()));
        let _ = std::fs::remove_file(&out);
        assert!(posting::post_setup(&world, &out).is_err(), "{step}: nothing posts");
        assert!(!out.exists(), "{step}: no file is written");
        // The value that the text names is the way out.
        h.execute(&world, EditOperationParams::new(&world, "U", undercut(10.0)).expect("edit"));
        h.execute(&world, GenerateOperation::new(&world, "U").expect("the named limit generates"));
        let e = model::find_by_name(&world, "U").expect("op");
        assert!(model::toolpath_of(&world, &e).is_some(), "a path is cached");
    }
}

#[test]
fn the_undercut_stands_clear_at_the_limit_and_at_the_default_stepover() {
    for step in [10.0, 3.0] {
        let (world, mut h) = job(step);
        h.execute(&world, GenerateOperation::new(&world, "U").expect("generates"));
        // About 0.8 mm cells.
        let stock = field_view_with(&world, 20.0 * 60.0 * 20.0 / 0.5).expect("display stock").stock;
        // Mid-head, wall to wall; the strips of a 12 mm stepover stood at
        // Y 5 to 7, those of a 15 mm one at Y 5 to 10.
        for i in -18..=18 {
            let y = f64::from(i);
            assert!(stock.distance(Point3::new(0.0, y, 11.0)) > 0.0, "{step}: material at Y {y}");
        }
        assert!(stock.distance(Point3::new(0.0, 22.0, 11.0)) < 0.0, "{step}: the wall stands");
    }
}

#[test]
fn a_shallow_top_z_limits_a_ball_undercut_to_its_width_in_material() {
    // #8542: a 10 mm lollipop (r = 5 mm) in 1 mm of material (top Z 9,
    // floor Z 8) is only 2 * sqrt(5^2 - 4^2) = 6 mm wide in the material.
    // Ignoring material depth would allow up to 10 mm and accept 8 mm.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 20.0, dy: 60.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let ball = camcraft_app::undercut::cutter(ToolKind::Lollipop, 10.0, 5.0, 4.0, 30.0, 0.0);
    h.execute(&world, AddTool::new(&world, "LO-10", ball).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "U", "LO-10", SrcRef::Stock, undercut_at(8.0, 9.0)).expect("op"));

    let why = GenerateOperation::new(&world, "U")
        .err()
        .map(|e| e.to_string())
        .expect("8 mm stepover leaves a strip when the ball is 6 mm wide in 1 mm of material");
    assert!(
        why.contains("stepover 8.000 mm leaves bands the tool cannot reach (at most 6.000 mm for this tool, the width of its ball in the material)"),
        "{why}"
    );

    // The named material-depth limit generates cleanly.
    h.execute(&world, EditOperationParams::new(&world, "U", undercut_at(6.0, 9.0)).expect("edit"));
    h.execute(&world, GenerateOperation::new(&world, "U").expect("6 mm limit generates"));
    let e = model::find_by_name(&world, "U").expect("op");
    assert!(model::toolpath_of(&world, &e).is_some(), "a path is cached");
}
