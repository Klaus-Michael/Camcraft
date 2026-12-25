//! #8435: deferring record-stream construction past the verification gate
//! preserves byte-for-byte posted G-code parity (single-program and per-op)
//! and exact refusal parity (pre-gate stream checks and verification gate).

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::post::{engine, ProgramId};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::Value;

use super::{face_params, folder};

fn catalog_tool(name: &str) -> camcraft_app::tools::Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog tool")
}

fn contour_and_drill_world() -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 }, Default::default())
            .expect("stock"),
    );
    for name in ["EM-0600-4FL", "DR-0400"] {
        h.execute(&world, AddTool::new(&world, name, catalog_tool(name)).expect("tool"));
    }
    h.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))),
    );
    let contour = OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(
        &world,
        CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("part".into()), contour)
            .expect("create contour"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Contour1").expect("gen contour"));

    let drill = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(14.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(20.0, 20.0),
            radius: 2.0,
            entry_z: 10.0,
            floor_z: 0.0,
            through: true,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    };
    h.execute(
        &world,
        CreateOperation::new(&world, "Drill1", "DR-0400", SrcRef::Stock, drill)
            .expect("create drill"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("gen drill"));
    world
}

#[test]
fn deferred_streams_match_reference_gcode_byte_for_byte_single_and_per_op() {
    let world = contour_and_drill_world();
    let dir = folder("8435-parity");
    let (_, cps) = posting::script_source(&world).expect("default post");
    let mch = posting::machine_value_of(&world, None);

    // 1. Single-program byte-for-byte parity against `stream_records` + engine.
    let single_path = dir.join("single.nc");
    let posted = posting::post_setup(&world, &single_path).expect("single post");
    let written_single = std::fs::read(&single_path).expect("read single");
    let ref_records = posting::stream_records(&world).expect("reference records");
    let ref_single = engine::run_program_with(&cps, &mch, &ref_records, &Value::Null, &ProgramId::default())
        .expect("reference single engine");
    assert_eq!(posted.program, ref_single.program, "single-program G-code must be byte-identical");
    assert_eq!(written_single, ref_single.program.as_bytes(), "written single file bytes must match");

    // 2. Per-op byte-for-byte parity against `op_streams` + engine.
    let per_op_dir = dir.join("per_op");
    std::fs::create_dir_all(&per_op_dir).expect("mkdir per_op");
    let files = posting::post_per_op(&world, &per_op_dir, "job").expect("per-op post");
    let ref_streams = posting::op_streams(&world).expect("reference op streams");
    assert_eq!(files.len(), ref_streams.len(), "one file per operation");
    for (idx, (file, (op_name, recs))) in files.iter().zip(&ref_streams).enumerate() {
        assert_eq!(&file.op, op_name);
        let ref_op = engine::run_program_with(&cps, &mch, recs, &Value::Null, &ProgramId {
            number: u32::try_from(idx + 1).expect("op index"),
            numbered: false,
            comment: String::new(),
            notes: Vec::new(),
        })
        .expect("reference op engine");
        assert_eq!(file.posted.program, ref_op.program, "{op_name}: per-op G-code must be byte-identical");
        assert_eq!(
            std::fs::read(&file.path).expect("read per-op file"),
            ref_op.program.as_bytes(),
            "{op_name}: written per-op bytes must match"
        );
    }

    // 3. Program preview context matches the same joined record stream.
    let ctx = posting::program_context(&world, &cps, None).expect("program_context");
    assert_eq!(ctx.records.len(), ref_records.len(), "preview records length matches stream_records");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gate_and_pre_gate_refusals_write_no_files_and_preserve_findings() {
    // Verification gate refusal: gouging face into solid model.
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
            .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", catalog_tool("EM-0400-2FL")).expect("tool"));
    h.execute(
        &world,
        ImportModel::from_mesh(
            "part",
            cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 20.0)),
        ),
    );
    h.execute(
        &world,
        CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(19.5))
            .expect("create"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen"));

    let dir = folder("8435-refusal");
    let single_path = dir.join("single.nc");
    let (_, cps) = posting::script_source(&world).expect("default post");
    let report = posting::verification_report(&world);
    assert!(!report.problems.is_empty(), "fixture must fail verification gate");

    let single_err = posting::post_setup(&world, &single_path).expect_err("single blocked");
    let per_op_err = posting::post_per_op(&world, &dir, "job").expect_err("per-op blocked");
    let preview_err = match posting::program_context(&world, &cps, None) {
        Ok(_) => panic!("preview blocked"),
        Err(err) => err,
    };

    let expected_prefix = format!("post blocked - {}", report.problems.join("; "));
    assert_eq!(single_err, expected_prefix, "single-program refusal matches verification_report");
    assert_eq!(per_op_err, expected_prefix, "per-op refusal matches verification_report");
    assert_eq!(preview_err, expected_prefix, "preview refusal matches verification_report");
    assert!(!single_path.exists(), "single-program refusal writes no file");
    assert!(std::fs::read_dir(&dir).expect("read_dir").next().is_none(), "per-op refusal writes no files");

    // Pre-gate stream refusal: an ungenerated operation still refuses before the gate.
    let ungen = new_world();
    let mut uh = History::default();
    uh.execute(
        &ungen,
        SetStock::new(&ungen, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default())
            .expect("stock"),
    );
    uh.execute(&ungen, AddTool::new(&ungen, "EM-0400-2FL", catalog_tool("EM-0400-2FL")).expect("tool"));
    uh.execute(
        &ungen,
        CreateOperation::new(&ungen, "Face1", "EM-0400-2FL", SrcRef::Stock, face_params(19.5))
            .expect("create"),
    );
    let err_s = posting::post_setup(&ungen, &single_path).expect_err("ungen single");
    let err_p = posting::post_per_op(&ungen, &dir, "job").expect_err("ungen per-op");
    assert!(err_s.contains("Face1") && err_s.contains("generate it first"), "{err_s}");
    assert_eq!(err_p, err_s, "pre-gate refusal matches between single and per-op");
    assert!(std::fs::read_dir(&dir).expect("read_dir").next().is_none(), "no files written on pre-gate refusal");

    let _ = std::fs::remove_dir_all(&dir);
}
