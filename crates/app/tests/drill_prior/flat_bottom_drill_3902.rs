//! #3902: a 180-degree flat-bottom drill generates, verifies clean on a
//! flat-bottomed blind hole, simulates a flat floor with no cone below the
//! programmed depth, and posts exact depth with zero tip allowance (both
//! blind and through with `BreakThroughFrom::FullDiameter`).
//!
//! Gate map (#3902): covers camcraft_tools (tool_sanity, meridian, tools),
//! camcraft_sim::verify::probe, camcraft_motion::drilling, camcraft_app::stock_sim,
//! camcraft_app::stock_play, camcraft_app::posting.
//!
//! Provenance: our own fixtures (common::solid_part); flat-bottom drilling
//! practice and RS-274/NGC canned cycles. No vendor material.
//!
//! A submodule of the `drill_prior` suite (#3187).

use crate::common::solid_part::{circle, plate, rect};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

const FLAT_DRILL: &str = "FB-0800";

fn flat_drill_tool(diameter: f64, tip_angle: f64) -> camcraft_app::tools::Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill");
    let mut d = project::tool_to_json(&base);
    if let Value::Object(o) = &mut d {
        o.insert("diameter".into(), json!(diameter));
        o.insert("shank_d".into(), json!(diameter));
        o.insert("tip_angle".into(), json!(tip_angle));
        o.insert("flute_len".into(), json!(30.0));
    }
    project::tool_from_json(&d).expect("tool json")
}

fn blind_world(radius: f64, floor: f64, tip_angle: f64) -> (World, History) {
    let mut f = Vec::new();
    plate(&rect(-20.0, -20.0, 20.0, 20.0), Some((&circle((0.0, 0.0), radius, 48), floor)), 0.0, 10.0, &mut f);
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(f)));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Default::default()).expect("stock"),
    );
    let t = flat_drill_tool(radius * 2.0, tip_angle);
    h.execute(&world, AddTool::new(&world, FLAT_DRILL, t).expect("flat-bottom drill accepted"));
    (world, h)
}

#[test]
fn flat_bottom_drill_180_simulates_flat_blind_floor_verifies_and_posts_without_tip_allowance() {
    // 8 mm flat-bottom blind hole from z=10 down to flat floor z=4.
    let (world, mut h) = blind_world(4.0, 4.0, 180.0);
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 4.0, through: false, stepped: false };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "FB_BLIND", FLAT_DRILL, SrcRef::Entity("plate".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "FB_BLIND").expect("generate"));

    let op = model::find_by_name(&world, "FB_BLIND").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &op), OpStatus::Ok, "verifies clean on flat blind floor");
    let tp = model::toolpath_of(&world, &op).expect("toolpath").path;
    assert_eq!(tp.cycles.len(), 1);
    assert!((tp.cycles[0].bottom_z - 4.0).abs() < 1e-9, "cycle depth is exact floor_z 4.0, got {}", tp.cycles[0].bottom_z);

    // Stock sim cuts a flat floor at z=4.0 across the full interior radius (no cone below z=4, no uncut conical ring).
    let sim = camcraft_app::stock_sim::simulate_document(&world).expect("stock sim");
    let floor_zs: Vec<f64> = sim
        .surface
        .verts
        .iter()
        .filter(|v| (v.x * v.x + v.y * v.y).sqrt() < 3.2)
        .map(|v| v.z)
        .collect();
    assert!(!floor_zs.is_empty(), "simulated floor vertices present");
    let z_min = floor_zs.iter().copied().fold(f64::INFINITY, f64::min);
    let z_max = floor_zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    assert!(
        (z_min - 4.0).abs() < 0.15 && (z_max - 4.0).abs() < 0.15,
        "blind floor must be flat at z=4.0 across center and rim, got z=[{z_min:.3}, {z_max:.3}]"
    );
    camcraft_app::stock_play::PlaySeed::gather(&world, false, 4096.0).expect("playback supports 180-deg drill");

    // Post Fanuc G-code: exact Z4. with zero tip allowance.
    let nc_path = std::env::temp_dir().join(format!("camcraft-3902-blind-{}.nc", std::process::id()));
    let posted = posting::post_setup(&world, &nc_path).expect("flat-bottom blind drill posts cleanly");
    let nc = std::fs::read_to_string(&nc_path).expect("read posted nc");
    std::fs::remove_file(&nc_path).ok();
    assert!(posted.lines > 0 && nc.contains("G81") && nc.contains("Z4."), "posted G81 at exact Z4.:\n{nc}");
}

#[test]
fn flat_bottom_drill_180_through_full_diameter_adds_zero_tip_allowance() {
    // Through hole z=10..0 with BreakThroughFrom::FullDiameter + 1.0 mm break_through:
    // a 180-deg drill adds 0.0 tip allowance, so bottom_z is -1.0 (unlike a 118-deg drill at ~-3.4).
    let (world, mut h) = blind_world(4.0, 0.0, 180.0);
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false };
    let params = OpParams::Drill {
        break_through: Some(1.0),
        break_through_from: BreakThroughFrom::FullDiameter,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "FB_THRU", FLAT_DRILL, SrcRef::Entity("plate".into()), params).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "FB_THRU").expect("generate"));

    let op = model::find_by_name(&world, "FB_THRU").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &op), OpStatus::Ok);
    let tp = model::toolpath_of(&world, &op).expect("toolpath").path;
    assert!((tp.cycles[0].bottom_z - (-1.0)).abs() < 1e-9, "zero tip allowance: expected -1.0, got {}", tp.cycles[0].bottom_z);
}

#[test]
fn flat_bottom_drill_180_credits_flat_floor_in_drills_ahead() {
    // #3902: a 180-deg (and 180-1e-10) flat-bottom drill ahead credits a flat floor
    // (cone == None) rather than falling back to the 118-deg twist-drill cone.
    for angle in [180.0, 180.0 - 1e-10] {
        let (world, mut h) = blind_world(4.0, 4.0, angle);
        let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 4.0, through: false, stepped: false };
        let drill_params = OpParams::Drill {
            break_through: None,
            break_through_from: BreakThroughFrom::Tip,
            clearance_z: Height::fixed(25.0),
            retract_z: None,
            top_z: Height::fixed(12.0),
            bottom_z: None,
            cycle: CycleChoice::Drill,
            peck: 0.0,
            dwell: 0.0,
            feed: 200.0,
            plunge_feed: 100.0,
            holes: vec![hole],
            cross: Vec::new(),
            picks: Default::default(), deep_peck: None,
        };
        h.execute(&world, CreateOperation::new(&world, "FB_PILOT", FLAT_DRILL, SrcRef::Entity("plate".into()), drill_params.clone()).expect("pilot"));
        h.execute(&world, GenerateOperation::new(&world, "FB_PILOT").expect("generate pilot"));
        h.execute(&world, CreateOperation::new(&world, "FOLLOW", FLAT_DRILL, SrcRef::Entity("plate".into()), drill_params).expect("follow"));
        let ahead = camcraft_app::rest::drills_ahead(&world, "FOLLOW", None);
        assert_eq!(ahead.len(), 1, "one pilot ahead for angle={angle}");
        assert_eq!(ahead[0].cone, None, "flat-bottom drill at angle={angle} must credit flat floor (cone=None)");
    }

    // Contrast: a 118-deg twist drill still carries its positive point cone cotangent.
    let (world, mut h) = blind_world(4.0, 4.0, 118.0);
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 4.0, entry_z: 10.0, floor_z: 4.0, through: false, stepped: false };
    let drill_params = OpParams::Drill {
        break_through: None,
        break_through_from: BreakThroughFrom::Tip,
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole],
        cross: Vec::new(),
        picks: Default::default(), deep_peck: None,
    };
    h.execute(&world, CreateOperation::new(&world, "TWIST_PILOT", FLAT_DRILL, SrcRef::Entity("plate".into()), drill_params.clone()).expect("pilot"));
    h.execute(&world, GenerateOperation::new(&world, "TWIST_PILOT").expect("generate pilot"));
    h.execute(&world, CreateOperation::new(&world, "FOLLOW", FLAT_DRILL, SrcRef::Entity("plate".into()), drill_params).expect("follow"));
    let ahead = camcraft_app::rest::drills_ahead(&world, "FOLLOW", None);
    assert_eq!(ahead.len(), 1);
    let cot = ahead[0].cone.expect("118-deg drill has point cone");
    assert!((cot - 0.600_860_6).abs() < 1e-4, "expected cot(59 deg), got {cot}");
}
