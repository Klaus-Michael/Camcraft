//! Carried-stock precedence, stamping, verify, and area coverage (#7741).
//! Gate map (#7741): covers app::setup_stock, app::operation (carried_stock, job, stamp_stock,
//! stamp_stale, area, boundary_ctx, contour_stock, first_traverse_live, material), app::commands, app::project, app::posting, app::stock_sim, sim::stock_sim.
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams,
    GenerateOperation, History, ImportModel, RegenerateProgram, SetSetupMachine, SetSetupRelative, SetSetupStockSource,
    SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{
    AreaControls, BoundaryMode, BoundaryShape, CARRIED_OUTSIDE_DECLARED, ExtraBoundary, Height,
    HeightReference, OpParams, OpStatus, OpType, SrcRef, first_traverse_effective_warnings, retype_params,
    status_of,
};
use camcraft_app::verify::Warning;
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::CARRY_MACHINE_CHANGE_REFUSAL;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-0400-2FL";

fn near(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn fresh(world: &World, op: &str) -> bool {
    let e = model::find_by_name(world, op).expect("op");
    status_of(world, &e) == OpStatus::Ok
}

fn face(clearance: Height, cut: Height) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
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

fn pocket(clearance: f64, top: f64, bottom: f64) -> OpParams {
    let mut p = retype_params(&face(Height::fixed(clearance), Height::fixed(bottom)), OpType::Pocket.ordinal());
    if let OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, stepover, stepdown, .. } = &mut p {
        *clearance_z = Height::fixed(clearance);
        *retract_z = None;
        *top_z = Height::fixed(top);
        *bottom_z = Height::fixed(bottom);
        *stepover = 4.0;
        *stepdown = 5.0;
    }
    p
}

fn copied_flip_doc() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))),
    );
    let at1 = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 26.0 }, at1).expect("stock1"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    (world, h)
}

#[test]
fn copied_block_flip_then_setup1_stock_change_reads_carried_heights_and_stamps() {
    let (world, mut h) = copied_flip_doc();
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    assert!(!setup_stock::has_declared_stock(&world, Some("Setup2")));

    let before_own = model::stock_world_aabb_for(&world, Some("Setup2")).expect("copied own stock");
    let (_, before_carried, _) = setup_stock::carried_origin_stock(&world, Some("Setup2")).expect("carried");
    assert!(near(before_own.min.z, -8.0, 1e-6) && near(before_own.max.z, 18.0, 1e-6), "{before_own:?}");
    assert!(near(before_carried.min.z, -8.0, 1e-6) && near(before_carried.max.z, 18.0, 1e-6), "{before_carried:?}");

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let op2 = CreateOperation::new(
        &world,
        "Face2",
        TOOL,
        SrcRef::Stock,
        face(Height::of(HeightReference::TopOfStock, 1.0), Height::of(HeightReference::TopOfStock, -2.0)),
    )
    .expect("Face2");
    h.execute(&world, op2);
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("gen Face2"));
    assert!(fresh(&world, "Face2"));

    // Grow Setup1 stock at Z -5..24 -> carried -8..21 in Setup2.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1_new = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 29.0 }, at1_new).expect("grow"));

    let eff = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("effective");
    assert!(near(eff.min.z, -8.0, 1e-6) && near(eff.max.z, 21.0, 1e-6), "{eff:?}");
    let top_h = Height::of(HeightReference::TopOfStock, 0.0).z_for(&world, Some("Setup2")).expect("TopOfStock");
    assert!(near(top_h, 21.0, 1e-6), "got {top_h}");
    let bot_h = Height::of(HeightReference::BottomOfStock, 0.0).z_for(&world, Some("Setup2")).expect("BottomOfStock");
    assert!(near(bot_h, -8.0, 1e-6), "got {bot_h}");

    assert!(!fresh(&world, "Face2"), "Setup1 stock change must invalidate Setup2 op");
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(fresh(&world, "Face2"));
    let op_e = model::find_by_name(&world, "Face2").expect("Face2 entity");
    let tp = model::toolpath_of(&world, &op_e).expect("Face2 toolpath");
    let max_z = tp.path.moves.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    let cut_z = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(near(max_z, 22.0, 1e-6), "expected 22.0, got {max_z}");
    assert!(near(cut_z, 19.0, 1e-6), "expected 19.0, got {cut_z}");
    assert!(posting::post_setup_unwritten(&world).is_ok(), "post failed: {:?}", posting::post_setup_unwritten(&world));

    let saved = camcraft_app::project::save_text(&world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &saved).expect("reopen");
    assert!(!setup_stock::has_declared_stock(&reopened, Some("Setup2")), "CopiedStock survives project roundtrip");
    assert!(fresh(&reopened, "Face2"), "carried stamp survives project roundtrip");
}

#[test]
fn copied_flip_prior_op_shrink_and_grow_use_carried_not_copied_block() {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 16.0))),
    );
    // Start Setup1 at 60x60 Z -5..24 so Setup2's CopiedStock is 60x60 Z -8..21.
    let at1 = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 29.0 }, at1).expect("stock1"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(Height::fixed(30.0), Height::fixed(16.0))).expect("Face1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen Face1"));

    // Shrink Setup1 stock to 40x40 Z -2..24 -> carried (-20..20, -20..20, -8..18) while Setup2 copy stays 60x60 Z -8..21.
    let at1_shrunk = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 26.0 }, at1_shrunk).expect("shrink"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("regen Face1"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face2",
            TOOL,
            SrcRef::Stock,
            face(Height::of(HeightReference::TopOfStock, 1.0), Height::of(HeightReference::TopOfStock, -2.0)),
        )
        .expect("Face2"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("gen Face2"));

    let op_e = model::find_by_name(&world, "Face2").expect("Face2");
    let tp = model::toolpath_of(&world, &op_e).expect("tp");
    let max_z = tp.path.moves.iter().map(|m| m.to.z).fold(f64::NEG_INFINITY, f64::max);
    let cut_z = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    let max_x = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.x.abs()).fold(0.0_f64, f64::max);
    assert!(near(max_z, 19.0, 1e-6) && near(cut_z, 16.0, 1e-6), "expected 19/16 on 18mm stock, got {max_z}/{cut_z}");
    assert!(max_x < 25.0, "must machine 40x40 carried stock, not stale 60x60 copy: max_x={max_x}");
    assert!(
        !tp.warnings.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })),
        "no false FirstTraverseLow against stale 21mm copy: {:?}",
        tp.warnings
    );
    assert!(posting::post_setup_unwritten(&world).is_ok(), "post failed: {:?}", posting::post_setup_unwritten(&world));

    // Growing Setup1 stock to Z -6..24 (-8..22 in Setup2) also posts cleanly without false overhang against stale copy.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1_new = Location { pos: Point3::new(0.0, 0.0, -6.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 30.0 }, at1_new).expect("grow"));
    h.execute(&world, RegenerateProgram::new(&world));
    assert!(posting::post_setup_unwritten(&world).is_ok(), "post failed: {:?}", posting::post_setup_unwritten(&world));

    // A refused carry in FromPrevious mode must fail closed (a machine change, #404; a skew carries since #5435).
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup2", "Tormach 770M").expect("Setup2's own machine"));
    assert!(setup_stock::effective_stock_aabb(&world, Some("Setup2")).is_none());
    assert!(GenerateOperation::new(&world, "Face2").is_err());
    let op2_def = model::operation_of(&world, &op_e).expect("def");
    let tp2 = model::toolpath_of(&world, &op_e).expect("tp2");
    let sentinel = Warning::FirstTraverseLow { at: 0, height_mm: 0.0, top_mm: 0.0, fixture: false, tilted: false };
    let eff = first_traverse_effective_warnings(&world, "Face2", &op2_def, &tp2.path, std::slice::from_ref(&sentinel));
    assert!(eff.contains(&sentinel), "refused carry must preserve cached warnings (fail closed): {eff:?}");
}

#[test]
fn explicit_setup2_stock_still_refuses_carried_overhang() {
    let (world, mut h) = copied_flip_doc();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(Height::fixed(30.0), Height::fixed(16.0))).expect("Face1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen Face1"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let at2 = Location { pos: Point3::new(0.0, 0.0, -8.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 26.0 }, at2).expect("explicit stock2"));
    assert!(setup_stock::has_declared_stock(&world, Some("Setup2")));
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "Face2",
            TOOL,
            SrcRef::Stock,
            face(Height::of(HeightReference::TopOfStock, 1.0), Height::of(HeightReference::TopOfStock, -2.0)),
        )
        .expect("Face2"),
    );

    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1_new = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 29.0 }, at1_new).expect("grow"));
    h.execute(&world, RegenerateProgram::new(&world));
    let err = posting::post_setup_unwritten(&world).expect_err("explicit declared stock must still guard overhang");
    assert!(err.contains("post blocked") && err.contains(CARRIED_OUTSIDE_DECLARED), "{err}");
}

#[test]
fn non_stock_fixed_height_op_stamps_xy_and_warns_live_from_carried_stock() {
    let (world, mut h) = copied_flip_doc();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));

    // Fixed-height Entity("part") op (clearance 19.0 > initial 18.0) and Fixed-height SrcRef::Stock op.
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "OpEntity",
            TOOL,
            SrcRef::Entity("part".into()),
            face(Height::fixed(19.0), Height::fixed(15.0)),
        )
        .expect("OpEntity"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "OpStock",
            TOOL,
            SrcRef::Stock,
            face(Height::fixed(19.0), Height::fixed(15.0)),
        )
        .expect("OpStock"),
    );
    h.execute(&world, GenerateOperation::new(&world, "OpEntity").expect("gen OpEntity"));
    h.execute(&world, GenerateOperation::new(&world, "OpStock").expect("gen OpStock"));
    assert!(fresh(&world, "OpEntity") && fresh(&world, "OpStock"));

    // XY-only change on Setup1 stock (same Z -2..24) must invalidate both write_setup_stock and write_stock_or_carried_source.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1_same_z = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 26.0 }, at1_same_z).expect("xy grow"));
    assert!(!fresh(&world, "OpEntity"), "write_setup_stock must digest carried stock XY");
    assert!(!fresh(&world, "OpStock"), "write_stock_or_carried_source must digest carried stock XY");
    h.execute(&world, RegenerateProgram::new(&world));

    // Grow Setup1 Z to -5..24 (carried top 21.0 in Setup2 > 19.0 fixed clearance).
    let at1_grow_z = Location { pos: Point3::new(0.0, 0.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 29.0 }, at1_grow_z).expect("z grow"));
    assert!(!fresh(&world, "OpEntity"));

    let e = model::find_by_name(&world, "OpEntity").expect("OpEntity");
    let def = model::operation_of(&world, &e).expect("def");
    let tp = model::toolpath_of(&world, &e).expect("tp");
    let live = first_traverse_effective_warnings(&world, "OpEntity", &def, &tp.path, &tp.warnings);
    assert!(
        live.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })),
        "pre-regen live_warnings must detect carried stock top 21.0 > 19.0: {live:?}"
    );
    h.execute(&world, RegenerateProgram::new(&world));
    let tp_after = model::toolpath_of(&world, &e).expect("tp_after");
    assert!(
        tp_after.warnings.iter().any(|w| matches!(w, Warning::FirstTraverseLow { .. })),
        "post-regen must keep FirstTraverseLow: {:?}",
        tp_after.warnings
    );
}

#[test]
fn pocket_and_boundary_ctx_read_carried_stock_and_stamp() {
    let (world, mut h) = copied_flip_doc();
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1 = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 26.0 }, at1).expect("100x100"));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(
        &world,
        CreateOperation::new(&world, "PocketStock", TOOL, SrcRef::Stock, pocket(20.0, 18.0, 14.0)).expect("PocketStock"),
    );
    h.execute(
        &world,
        CreateOperation::new(
            &world,
            "PocketBoundary",
            TOOL,
            SrcRef::Entity("part".into()),
            pocket(20.0, 18.0, 14.0),
        )
        .expect("PocketBoundary"),
    );
    let area = AreaControls {
        extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock }],
        ..Default::default()
    };
    h.execute(
        &world,
        EditOperationParams::with_area(&world, "PocketBoundary", pocket(20.0, 18.0, 14.0), area).expect("set boundary"),
    );
    h.execute(&world, GenerateOperation::new(&world, "PocketStock").expect("gen PocketStock"));
    h.execute(&world, GenerateOperation::new(&world, "PocketBoundary").expect("gen PocketBoundary"));

    let ps = model::find_by_name(&world, "PocketStock").expect("ps");
    let tp_ps = model::toolpath_of(&world, &ps).expect("tp_ps");
    let max_x = tp_ps.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.x.abs()).fold(0.0_f64, f64::max);
    assert!(max_x > 35.0, "Pocket on SrcRef::Stock must clear carried 100x100 (beyond copied +-30), got max_x={max_x}");

    // Resizing Setup1 stock XY invalidates BoundaryShape::Stock op_stamp_salted.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 120.0, dz: 26.0 }, at1).expect("120x120"));
    assert!(!fresh(&world, "PocketBoundary"), "BoundaryShape::Stock stamp must follow carried Setup1 XY");
}

#[test]
fn multi_hop_carry_refusal_reports_upstream_machine_change_and_from_model_flag() {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(20.0, 20.0, 10.0))),
    );
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 }, Location::default()).expect("box"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup3"), Some("Setup2")).expect("Setup3"));
    for s in ["Setup2", "Setup3"] {
        h.execute(&world, SetSetupStockSource::new(&world, s, StockSource::FromPrevious).expect("carry"));
    }

    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "part".into() }, Location::default()).expect("from_model"));
    let eff_e = setup_stock::effective_stock_entity(&world, Some("Setup3")).expect("effective entity");
    assert!(matches!(model::stock_def_of(&world, &eff_e), Some(StockShape::FromModel { .. })));

    h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("activate Setup3"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Face3", TOOL, SrcRef::Stock, face(Height::fixed(20.0), Height::fixed(8.0))).expect("Face3"),
    );
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [30.0, 0.0, 0.0]).expect("skew")); // carries (#5435)
    for s in ["Setup2", "Setup3"] {
        h.execute(&world, SetSetupMachine::builtin(&world, s, "Tormach 770M").expect("refuses"));
    }
    let why = setup_stock::carry_refusal_for(&world, Some("Setup3")).expect("multi-hop refusal");
    assert!(why.contains(CARRY_MACHINE_CHANGE_REFUSAL) && why.contains("into setup 'Setup2'"), "upstream hop: {why}");
    let err = GenerateOperation::new(&world, "Face3").err().expect("Setup3 gate must surface the upstream refusal");
    assert!(err.to_string().contains(CARRY_MACHINE_CHANGE_REFUSAL), "{err}");
}
