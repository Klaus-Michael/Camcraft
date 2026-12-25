//! #5617: 3D Finish envelope hidden-rest check against the setup stock solid.
//! A finished surface hidden under an overhang with no stock standing over it
//! is not residual stock of a top-down finish pass, while actual residual stock
//! standing in the recess still raises a blocking `Warning::Envelope`.
//!
//! These pins read the stock cap, so they run a ball whose shank is narrower
//! than the ball: nothing proves its body meets the flange, and the hidden
//! rest stays the pass's (`stock_sim::scan_reach`). The #5617 ball itself,
//! on a full shank, cannot reach under the flange from above: the block stock
//! there is named beyond its reach and does not hold the post (the last test).
//!
//! Provenance: our own I-section bar fixtures derived from #5617; no vendor
//! material.
//!
//! Gate map: covers sim::stock_sim (scan, scan_hidden), sim::verify (finish,
//! types), app::operation (generate).

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::finishing3d::{FinishPattern, GapLink};
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{self, GenStamp, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, ToolKind, catalog};
use camcraft_app::verify::{EnvelopeOver, Warning};
use camcraft_app::world::new_world;
use camcraft_app::{model, project};

const TOOL: &str = "T3 BALL D12";
/// The #5617 ball's own shank, as wide as the ball.
const FULL_SHANK_D: f64 = 12.0;
/// A shank narrower than the ball: the reach law cannot speak for it.
const NARROW_SHANK_D: f64 = 10.0;

fn mesh_from_boxes(boxes: &[(Point3, Point3)]) -> Mesh {
    let mut tris: Vec<Triangle> = Vec::new();
    for &(lo, hi) in boxes {
        tris.extend(cube(lo, hi).facets.iter().copied());
    }
    Mesh::from_facets(tris)
}

/// I-section bar from #5617: base Z 0..5, web X -10..10 Z 5..30, top flange Z 30..40.
fn ibar_part() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
    ])
}

/// I-section bar plus a 0.3 mm slab on the top flange (no stock under overhangs).
fn ibar_top_slab_stock() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
    ])
}

/// I-section bar plus 0.3 mm on top AND 0.5 mm residual stock on the base under overhangs.
fn ibar_base_residual_stock() -> Mesh {
    mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
        (Point3::new(-40.0, -20.0, 4.9), Point3::new(40.0, 20.0, 5.5)),
        (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
        (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
        (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
    ])
}

/// Full rectangular block enclosing the I-section bar up to Z 40.3.
fn ibar_block_stock() -> Mesh {
    cube(Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 40.3))
}

fn setup_world(stock_mesh: Mesh) -> (World, History) {
    setup_world_with(stock_mesh, NARROW_SHANK_D)
}

fn setup_world_with(stock_mesh: Mesh, shank_d: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("PART", ibar_part()));
    h.execute(&world, ImportModel::from_mesh("STK", stock_mesh));
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::FromModel { source: "STK".into() },
            Location::default(),
        )
        .expect("stock from model"),
    );
    let base = catalog()
        .into_iter()
        .find(|(n, _)| *n == "BN-1200-2FL")
        .or_else(|| catalog().into_iter().next())
        .map(|(_, t)| t)
        .expect("catalog tool");
    let ball = Tool {
        kind: ToolKind::BallNose,
        diameter: 11.96,
        flutes: Some(2),
        flute_len: 9.0,
        shank_d,
        shank_len: 36.0,
        holder_d: 44.0,
        holder_len: 35.0,
        corner_r: 0.0,
        nose_radius: 0.0,
        tip_angle: 0.0,
        ..base
    };
    h.execute(&world, AddTool::new(&world, TOOL, ball).expect("ball tool"));
    (world, h)
}

fn finish_top_op() -> Operation {
    let params = OpParams::Finish3D {
        pattern: FinishPattern::Parallel,
        direction_angle: 90.0,
        stepover: Some(1.2),
        tolerance: 0.01,
        chord_tolerance: None, stock_to_leave: 0.0,
        clearance_z: Height::fixed(65.0),
        retract_z: Some(Height::fixed(45.0)),
        top_z: Height::fixed(41.3),
        bottom_z: Height::fixed(37.0),
        feed: 2800.0,
        plunge_feed: 600.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        fill_openings: None,
        gap_link: GapLink::Jump,
        waterlines: true,
        stepdown: None,
        pass_start: Default::default(),
        holder_tilt: None,
        picks: Default::default(),
        boundary_pass: false,
        boundary_feed: None,
    };
    Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("PART".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        spindle_rpm: None,
        after: Default::default(),
        suppressed: false,
    }
}

fn run_finish(stock_mesh: Mesh) -> Vec<Warning> {
    run_finish_with(stock_mesh, NARROW_SHANK_D)
}

fn run_finish_with(stock_mesh: Mesh, shank_d: f64) -> Vec<Warning> {
    let (world, _h) = setup_world_with(stock_mesh, shank_d);
    let op = finish_top_op();
    let (_path, warns) = operation::generate(&world, &op, "Top finish").expect("generate 3D Finish");
    warns
}

#[test]
fn finish3d_overhang_without_stock_under_flange_does_not_block_post() {
    let warns = run_finish(ibar_top_slab_stock());
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(
        blocking.is_empty(),
        "no stock stands under the top flange overhang; expected no blocking warnings, got: {blocking:?}"
    );
}

#[test]
fn finish3d_overhang_with_block_stock_under_flange_still_blocks_post() {
    let warns = run_finish(ibar_block_stock());
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0));
    assert!(
        env.is_some(),
        "uncut block stock under the overhang must still trigger a blocking Envelope warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}

#[test]
fn finish3d_rest_under_overhang_reads_as_rest_at_its_point_not_a_move() {
    // #7088: the gouge is inside tolerance, the rest under the flange is
    // over it. The text leads with the rest and names its point, not the
    // cutting move nearest in XY (which runs on the flange far above).
    let warns = run_finish(ibar_block_stock());
    let Some(env) = warns.iter().find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0)) else {
        panic!("expected the hidden-rest envelope verdict, got: {warns:?}");
    };
    assert!(matches!(env, Warning::Envelope { over: Some(EnvelopeOver::Rest { .. }), .. }), "{env:?}");
    let text = env.to_string();
    assert!(text.starts_with("finish envelope: ") && text.contains(" mm rest left at X"), "{text}");
    assert!(!text.contains("move"), "the rest names no unrelated move: {text}");
    assert!(env.blocks_post(), "the rest verdict still holds the post");
}

#[test]
fn finish3d_overhang_with_thin_residual_stock_on_base_still_blocks_post() {
    let warns = run_finish(ibar_base_residual_stock());
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 0.3));
    assert!(
        env.is_some(),
        "0.5 mm residual stock on the base under the overhang must still trigger a blocking Envelope warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}

#[test]
fn finish3d_narrow_stock_rib_under_overhang_blocks_at_both_grid_positions() {
    for (label, cx) in [("aligned", 25.0), ("half-cell shifted", 25.1875)] {
        let stock = mesh_from_boxes(&[
            (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 5.0)),
            (Point3::new(-10.0, -20.0, 5.0), Point3::new(10.0, 20.0, 30.0)),
            (Point3::new(-40.0, -20.0, 30.0), Point3::new(40.0, 20.0, 40.0)),
            (Point3::new(-40.0, -20.0, 39.9), Point3::new(40.0, 20.0, 40.3)),
            // 0.2 mm wide rib standing 2.0 mm above the base under the overhang.
            (Point3::new(cx - 0.1, -18.0, 4.9), Point3::new(cx + 0.1, 18.0, 7.0)),
        ]);
        let warns = run_finish(stock);
        let env = warns
            .iter()
            .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 1.5));
        assert!(
            env.is_some(),
            "0.2 mm rib ({label}, cx={cx}) must trigger a blocking Envelope warning, got: {warns:?}"
        );
        assert!(env.unwrap().blocks_post());
    }
}

#[test]
fn finish3d_open_side_wall_stock_shell_still_blocks_post() {
    let (x0, y0, z0, x1, y1, z1) = (-40.0, -20.0, 0.0, 40.0, 20.0, 40.3);
    let p = Point3::new;
    let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut walls = Vec::new();
    walls.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
    walls.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
    walls.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
    walls.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
    let warns = run_finish(Mesh::from_facets(walls));
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0));
    assert!(
        env.is_some(),
        "uncapped side-wall stock must fail closed and keep the blocking warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}

#[test]
fn finish3d_overlapping_stock_boxes_still_block_post() {
    let stock = mesh_from_boxes(&[
        (Point3::new(-40.0, -20.0, 0.0), Point3::new(40.0, 20.0, 40.3)),
        (Point3::new(-38.0, -18.0, 0.0), Point3::new(38.0, 18.0, 40.3)),
    ]);
    let warns = run_finish(stock);
    let env = warns
        .iter()
        .find(|w| matches!(w, Warning::Envelope { rest_mm, .. } if *rest_mm > 10.0));
    assert!(
        env.is_some(),
        "overlapping closed stock boxes must union and keep the blocking warning, got: {warns:?}"
    );
    assert!(env.unwrap().blocks_post());
}

#[test]
fn finish3d_saved_pre_fix_cache_reads_stale_on_reopen_and_clears_on_regenerate() {
    let (world, mut h) = setup_world(ibar_top_slab_stock());
    let op = finish_top_op();
    h.execute(
        &world,
        CreateOperation::new(&world, "Top finish", &op.tool, op.src, op.params).expect("create op"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Top finish").expect("generate op"));
    let entity = model::find_by_name(&world, "Top finish").expect("op entity");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);

    // Simulate a pre-#5617 saved cache holding the old stamp and blocking warning.
    let current = model::operation_of(&world, &entity).expect("op").stamp.expect("stamp").0;
    let legacy = current.wrapping_sub(1);
    let mut cached_tp = model::toolpath_of(&world, &entity).expect("toolpath");
    cached_tp.warnings.push(Warning::Envelope { at: 0, gouge_mm: 0.0, rest_mm: 34.9576, over: None });
    entity.entity_view(&world).set(cached_tp);
    let mut legacy_op = model::operation_of(&world, &entity).expect("op");
    legacy_op.stamp = Some(GenStamp(legacy));
    entity.entity_view(&world).set(legacy_op);

    let path = std::env::temp_dir().join(format!("camcraft-5617-reopen-{}.camproj", std::process::id()));
    let _ = std::fs::remove_file(&path);
    project::save(&world, &path).expect("save");
    let reopened = new_world();
    project::load(&reopened, &path).expect("load");
    let _ = std::fs::remove_file(&path);

    let reopened_e = model::find_by_name(&reopened, "Top finish").expect("reopened op");
    assert_eq!(
        operation::status_of(&reopened, &reopened_e),
        OpStatus::Stale,
        "pre-#5617 saved 3D Finish cache must open as Stale, not Ok with its old blocking warning"
    );
    let mut h2 = History::default();
    h2.execute(&reopened, GenerateOperation::new(&reopened, "Top finish").expect("regenerate"));
    assert_eq!(operation::status_of(&reopened, &reopened_e), OpStatus::Ok);
    let fresh_tp = model::toolpath_of(&reopened, &reopened_e).expect("fresh toolpath");
    assert!(
        fresh_tp.warnings.iter().all(|w| !w.blocks_post()),
        "regenerated 3D Finish clears the stale blocking warning, got: {:?}",
        fresh_tp.warnings
    );
}

#[test]
fn finish3d_full_shank_ball_names_block_stock_under_flange_beyond_reach_and_posts() {
    // The ball and its shank stand 11.96 mm wide up to the holder: posed
    // to touch the base under the flange, its body stands in the flange.
    // The block stock there is no rest of this top finish; it is named.
    let warns = run_finish_with(ibar_block_stock(), FULL_SHANK_D);
    let blocking: Vec<&Warning> = warns.iter().filter(|w| w.blocks_post()).collect();
    assert!(blocking.is_empty(), "nothing the ball can reach is left: {blocking:?}");
    let beyond = warns.iter().find_map(|w| match w {
        Warning::BeyondReach { mm, x, .. } => Some((*mm, *x)),
        _ => None,
    });
    let Some((mm, x)) = beyond else {
        panic!("the stock under the flange is named beyond reach: {warns:?}");
    };
    assert!(mm > 10.0 && mm <= 25.01, "the stock between the base and the flange, got {mm}");
    assert!(x.abs() > 10.0, "under the flange, beside the web: X{x}");
}
