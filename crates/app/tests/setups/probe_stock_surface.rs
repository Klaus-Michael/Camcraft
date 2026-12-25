//! #6645 review audit: the setup-managed "Probe work offset" target Z comes
//! from the real stock surface at the probe centre, not the bounding-box
//! top. Stepped model stock uses the surface Z under the probe (and keeps
//! clearance above the bounding-box top), and model stock with a hole at
//! the centre refuses by name.
//! Provenance: our own fixtures matching the review audit repro.

use super::{
    add_tool, catalog_tool, model, new_world, refused, CreateOperation, CreateSetup,
    GenerateOperation, History, Location, OpParams, SetStock, SrcRef, StockShape,
};
use camcraft_app::commands::{
    AddTool, ImportModel, SetSetupProbeWorkOffset, SetSetupWorkOffset, SetStockSourceOnly,
};
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, HeightReference};
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::tools::{Tool, ToolKind};

// #8755: the stock that a setup takes from the one before it.
#[path = "probe_incoming_stock.rs"]
mod incoming;

fn add_probe_tool(world: &flecs_ecs::prelude::World, h: &mut History) {
    let probe: Tool = catalog_tool("PRB-0400");
    assert_eq!(probe.kind, ToolKind::Probe);
    h.execute(world, AddTool::new(world, "PRB-0400", probe).expect("probe tool"));
}

fn concat(boxes: Vec<Mesh>) -> Mesh {
    let tris: Vec<Triangle> = boxes.iter().flat_map(|m| m.facets.iter().copied()).collect();
    Mesh::from_facets(tris)
}

/// 100 x 60 mm model stock: Z 13 on X -50..-30, Z `center_z` on X -30..50.
fn stepped_stock(center_z: f64) -> Mesh {
    concat(vec![
        cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(-30.0, 30.0, 13.0)),
        cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(50.0, 30.0, center_z)),
    ])
}

/// 100 x 60 x 13 mm model stock with a 20 x 20 mm through-hole at the centre.
fn holed_stock() -> Mesh {
    concat(vec![
        cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(-10.0, 30.0, 13.0)),
        cube(Point3::new(10.0, -30.0, 0.0), Point3::new(50.0, 30.0, 13.0)),
        cube(Point3::new(-10.0, -30.0, 0.0), Point3::new(10.0, -10.0, 13.0)),
        cube(Point3::new(-10.0, 10.0, 0.0), Point3::new(10.0, 30.0, 13.0)),
    ])
}

fn stock_face_params() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        cut_z: Height::of(HeightReference::TopOfStock, -0.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

#[test]
fn stepped_model_stock_probes_real_surface_at_center() {
    let dir = std::env::temp_dir().join(format!("camcraft-6792-stepped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let fanuc = builtin_post_text("Fanuc").expect("fanuc");

    for (center_z, expect_expr) in [(12.7, "#190=#102-12.7"), (10.0, "#190=#102-10")] {
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-25.0, -15.0, 0.0), Point3::new(25.0, 15.0, 9.0))));
        h.execute(&world, ImportModel::from_mesh("blank", stepped_stock(center_z)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
        h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
        add_probe_tool(&world, &mut h);
        add_tool(&world, &mut h, "EM-0400-2FL");
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        h.execute(&world, SetSetupWorkOffset::new(&world, "Setup1", Some(2)).expect("G56"));
        h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, stock_face_params()).expect("face"));
        h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("enable"));

        let probe_e = model::find_by_name(&world, "ProbeWCS1").expect("probe");
        let probe_op = model::operation_of(&world, &probe_e).expect("op");
        match probe_op.params {
            OpParams::Probe { target, .. } => {
                assert!((target[0]).abs() < 1e-9 && (target[1]).abs() < 1e-9, "{target:?}");
                assert!((target[2] - center_z).abs() < 1e-9, "expected surface Z {center_z}, got {target:?}");
            }
            other => panic!("expected Probe, got {other:?}"),
        }

        h.execute(&world, GenerateOperation::new(&world, "ProbeWCS1").expect("gen probe"));
        h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen face"));
        let posted = posting::post_script(&world, &dir.join(format!("step-{center_z}.nc")), fanuc).expect("post");
        assert!(posted.program.contains(expect_expr), "expected {expect_expr} in:\n{}", posted.program);
        assert!(!posted.program.contains("#190=#102-13"), "must not use bbox top 13 in:\n{}", posted.program);
        assert!(posted.program.contains("Z38"), "clearance stays above bbox top 13 + 25 = 38:\n{}", posted.program);
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn model_stock_with_center_hole_refuses_setup_probe() {
    // Door 1: enabling directly on stock with a hole at the centre refuses by name.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("blank", holed_stock()));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Location::default()).expect("stock"));
    add_probe_tool(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let err = refused(SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true));
    assert!(err.to_string().contains("no solid top surface at probe center"), "{err}");

    // Door 2: enabled on solid stock, then replaced by holed stock: regenerate refuses by name.
    let world2 = new_world();
    let mut h2 = History::default();
    h2.execute(&world2, ImportModel::from_mesh("solid", cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 13.0))));
    h2.execute(&world2, ImportModel::from_mesh("holed", holed_stock()));
    h2.execute(&world2, SetStock::new(&world2, StockShape::FromModel { source: "solid".into() }, Location::default()).expect("stock"));
    add_probe_tool(&world2, &mut h2);
    h2.execute(&world2, CreateSetup::new(&world2, None, None).expect("setup"));
    h2.execute(&world2, SetSetupProbeWorkOffset::new(&world2, Some("Setup1"), true).expect("enable"));
    h2.execute(&world2, SetStock::new(&world2, StockShape::FromModel { source: "holed".into() }, Location::default()).expect("swap to holed"));
    let err = GenerateOperation::new(&world2, "ProbeWCS1").err().map(|e| e.to_string()).expect("must refuse");
    assert!(err.contains("no solid top surface at probe center"), "{err}");
}
