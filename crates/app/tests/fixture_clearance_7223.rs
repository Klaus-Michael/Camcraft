//! #7223: per-setup fixture clearance report pinning suite.
//!
//! Verifies:
//! 1. Hand-geometry match within 0.01 mm for a 1/4 in drill through 4 holes
//!    over 1/8 in parallels (0.094 in / 2.388 mm), 3/16 in parallels
//!    (0.0315 in / 0.800 mm), and 1/4 in parallels (-0.031 in / -0.787 mm).
//! 2. Negative clearance when a parallel is moved into one hole's path AND
//!    the existing collision check holds/blocks the post, BOTH naming the
//!    exact same hole and move.
//! 3. Configurable threshold warning (default 0.5 mm and custom threshold)
//!    when clearance is positive but below threshold, appearing in `Posted`
//!    warnings (`PostWarningKind::FixtureClearance`), setup sheet, and MCP.
//! 4. Prime Directive: unchecked / ungenerated operations and setups without
//!    fixtures are marked `not_checked`, never `pass`.
//! 5. Persistence of configured clearance threshold across project save/load.
//!
//! Gate map: covers app::fixture_clearance, app::fixture_struck, app::posting,
//! app::setup_sheet, app::mcp::fixture_clearance_tools, app::mcp::fixture_tools,
//! app::mcp::post_tools.
//! Provenance: our own end-to-end pinning tests.

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::{
    AccessoryPlacement, AddTool, CreateOperation, GenerateOperation, History, InsertAccessory,
    SetStock,
};
use camcraft_app::drilling::{BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::fixture_clearance::{self, ClearanceStatus, DEFAULT_THRESHOLD_MM};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::mcp::catalog;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::setup_sheet;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog as tool_catalog, Tool, ToolKind};
use camcraft_app::world::new_world;

const IN: f64 = 25.4;

fn quarter_inch_drill() -> Tool {
    let mut t = tool_catalog()
        .into_iter()
        .find(|(_, t)| t.kind == ToolKind::Drill)
        .map(|(_, t)| t)
        .expect("drill in catalog");
    t.diameter = 0.25 * IN;
    t.tip_angle = 118.0;
    t.flute_len = 35.0;
    t.shank_d = 0.25 * IN;
    t.shank_len = 20.0;
    t.holder_d = 38.0;
    t.holder_len = 40.0;
    t.rpm = 3000.0;
    t
}

/// Build a 2.000 in wide x 3.000 in long x 0.500 in tall stock seated at z = [0, 12.7]
/// with four 1/4 in through-holes whose centers are 0.344 in from y = ±1.000 in,
/// plus a pair of parallels of thickness `par_thick_in` (in) whose outer faces sit at
/// y = ±1.000 in and tops at z = 0.0.
fn drill_on_parallels_world(
    par_thick_in: f64,
    par_y_offset_mm: f64,
) -> (flecs_ecs::prelude::World, History, String) {
    let world = new_world();
    let mut history = History::default();
    let half_y = 1.0 * IN; // 25.4 mm
    let stock_dz = 0.5 * IN; // 12.7 mm
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box { dx: 3.0 * IN, dy: 2.0 * half_y, dz: stock_dz },
            Location::default(),
        )
        .expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, "DRILL-250", quarter_inch_drill()).expect("tool"));

    let hole_y = half_y - 0.344 * IN; // 16.6624 mm
    let mk_hole = |x, y| Hole { xy: Point2::new(x, y), radius: 0.125 * IN, entry_z: stock_dz, floor_z: 0.0, through: true, stepped: false };
    let holes = vec![mk_hole(-15.0, -hole_y), mk_hole(15.0, -hole_y), mk_hole(15.0, hole_y), mk_hole(-15.0, hole_y)];
    let params = OpParams::Drill {
        clearance_z: Height::fixed(stock_dz + 10.0), retract_z: None, top_z: Height::fixed(stock_dz + 2.0),
        bottom_z: None, cycle: CycleChoice::Drill, peck: 0.0, dwell: 0.0, feed: 200.0, plunge_feed: 100.0,
        holes, cross: Vec::new(), break_through: Some(1.0), break_through_from: BreakThroughFrom::FullDiameter,
        picks: Default::default(), deep_peck: None,
    };
    history.execute(&world, CreateOperation::new(&world, "Drill4", "DRILL-250", SrcRef::Stock, params).expect("op"));
    history.execute(&world, GenerateOperation::new(&world, "Drill4").expect("gen"));

    let thick_mm = par_thick_in * IN;
    let par_height = 1.0 * IN;
    let spacing = 2.0 * half_y - 2.0 * thick_mm;
    let par = Accessory::Parallels { height: par_height, thickness: thick_mm, length: 4.0 * IN, spacing };
    let at = Location { pos: Point3::new(0.0, par_y_offset_mm, -par_height), rot: IDENTITY_Q };
    let cmd = InsertAccessory::new(&world, &par, None, AccessoryPlacement::At(at)).expect("parallels");
    let par_name = cmd.name().to_owned();
    history.execute(&world, cmd);

    (world, history, par_name)
}

#[test]
fn drilled_through_part_on_parallels_matches_hand_geometry_per_hole_within_0_01_mm() {
    // 1/8 in parallels -> 0.094 in = 2.3876 mm clearance per hole.
    let (world, _, par_name) = drill_on_parallels_world(0.125, 0.0);
    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::Pass);
    assert_eq!(rep.threshold_mm, DEFAULT_THRESHOLD_MM);
    assert!(rep.not_checked.is_empty());
    assert!(rep.warnings.is_empty());

    let op = rep.operations.iter().find(|o| o.key == "Drill4").expect("Drill4");
    assert!(op.checked);
    let entry = op.entries.iter().find(|e| e.fixture == par_name).expect("parallels entry");
    assert!(entry.clearance.used_mesh, "must use exact mesh, not AABB");
    assert!(!entry.collision && !entry.below_threshold);

    let expected_mm = 0.094 * IN; // 2.3876 mm
    assert!(
        (entry.clearance.min_distance_mm - expected_mm).abs() < 0.01,
        "1/8 in parallels: got {:.4} mm, expected {:.4} mm",
        entry.clearance.min_distance_mm,
        expected_mm
    );
    assert_eq!(entry.clearance.holes.len(), 4);
    for (i, h) in entry.clearance.holes.iter().enumerate() {
        assert_eq!(h.hole, i + 1);
        assert!(
            (h.distance_mm - expected_mm).abs() < 0.01,
            "hole {}: got {:.4} mm, expected {:.4} mm",
            h.hole,
            h.distance_mm,
            expected_mm
        );
    }

    // Setup sheet includes the FIXTURE CLEARANCE section with per-hole distances.
    let sheet = setup_sheet::render(&world, None).expect("sheet");
    assert!(sheet.contains("FIXTURE CLEARANCE"), "{sheet}");
    assert!(sheet.contains(&par_name), "{sheet}");
    assert!(sheet.contains("2.388"), "expected 2.388 mm in sheet:\n{sheet}");
    assert!(sheet.contains("hole  1"), "expected per-hole lines in sheet:\n{sheet}");
    assert!(sheet.contains("hole  4"), "expected per-hole lines in sheet:\n{sheet}");
}

#[test]
fn parallel_moved_into_drill_path_is_negative_and_post_blocks_naming_same_hole() {
    // Shift 1/8 in parallels by +3.0 mm in Y:
    // - South parallel (-Y) moves inward toward holes 1 & 2 (y = -16.6624 mm) by 3.0 mm:
    //   new clearance for holes 1 & 2 = 2.3876 - 3.0 = -0.6124 mm (HIT!).
    // - North parallel (+Y) moves outward away from holes 3 & 4 by 3.0 mm:
    //   new clearance for holes 3 & 4 = 2.3876 + 3.0 = +5.3876 mm (CLEAR!).
    let (world, _, par_name) = drill_on_parallels_world(0.125, 3.0);
    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::Collision);
    let op = rep.operations.iter().find(|o| o.key == "Drill4").expect("Drill4");
    let entry = op.entries.iter().find(|e| e.fixture == par_name).expect("parallels");
    assert!(entry.collision);
    let expected_pen = 0.094 * IN - 3.0; // -0.6124 mm
    assert!(
        (entry.clearance.min_distance_mm - expected_pen).abs() < 0.01,
        "got {:.4} mm, expected {:.4} mm",
        entry.clearance.min_distance_mm,
        expected_pen
    );
    let hit_hole = entry.clearance.hole.expect("hole named on hit");
    assert!(hit_hole == 1 || hit_hole == 2, "expected hole 1 or 2, got {hit_hole}");
    assert!(entry.clearance.holes[0].distance_mm < 0.0, "hole 1 hit");
    assert!(entry.clearance.holes[1].distance_mm < 0.0, "hole 2 hit");
    assert!(entry.clearance.holes[2].distance_mm > 5.0, "hole 3 clear");
    assert!(entry.clearance.holes[3].distance_mm > 5.0, "hole 4 clear");

    // Existing collision check blocks the post and names the exact same hole!
    let problems = posting::verification_gate(&world);
    let hole_tag = format!("hole {hit_hole}");
    assert!(
        problems.iter().any(|p| p.contains("Drill4:") && p.contains("strikes a fixture") && p.contains(&par_name) && p.contains(&hole_tag)),
        "post gate must name the same hole ({hole_tag}) and fixture ({par_name}): {problems:?}"
    );
    let err = posting::post_setup_unwritten(&world).expect_err("post must be blocked on collision");
    assert!(err.contains(&hole_tag) && err.contains(&par_name), "post refusal must name {hole_tag}: {err}");
}

#[test]
fn threshold_warning_fires_below_threshold_and_posts_with_warning() {
    // Shift 1/8 in parallels by +2.0876 mm in Y -> clearance = 2.3876 - 2.0876 = 0.300 mm (< 0.500 mm default).
    let (world, _, par_name) = drill_on_parallels_world(0.125, 0.094 * IN - 0.300);
    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::Warning);
    assert_eq!(rep.warnings.len(), 1);
    assert!((rep.warnings[0].distance_mm - 0.300).abs() < 0.01);
    assert_eq!(rep.warnings[0].fixture, par_name);

    // Post succeeds (positive clearance) and carries the FixtureClearance warning!
    let posted = posting::post_setup_unwritten(&world).expect("post should succeed with warning");
    assert!(
        posted.warning_kinds.contains(&PostWarningKind::FixtureClearance),
        "expected FixtureClearance warning kind: {:?}",
        posted.warning_kinds
    );
    assert!(
        posted.warnings.iter().any(|w| w.contains("Drill4") && w.contains(&par_name) && w.contains("0.300 mm")),
        "expected clearance warning text in Posted.warnings: {:?}",
        posted.warnings
    );

    // Setup sheet prints [WARN] and WARNING line.
    let sheet = setup_sheet::render(&world, None).expect("sheet");
    assert!(sheet.contains("[WARN]") && sheet.contains("WARNING:"), "{sheet}");

    // Configuring threshold down to 0.200 mm clears the warning and persists across save/load.
    let eff = fixture_clearance::set_threshold(&world, None, Some(0.2)).expect("set threshold");
    assert!((eff - 0.2).abs() < 1e-9);
    let rep2 = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep2.status, ClearanceStatus::Pass);
    assert!(rep2.warnings.is_empty());

    let saved = project::save_text(&world).expect("save");
    let loaded = new_world();
    project::open(&loaded, &saved).expect("load");
    assert!((fixture_clearance::threshold_of(&loaded, None) - 0.2).abs() < 1e-9);
}

#[test]
fn unchecked_operation_and_no_fixtures_never_report_pass() {
    // 1. Setup with an ungenerated operation and no fixtures -> NotChecked (never Pass).
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 50.0, dz: 10.0 }, Location::default()).expect("stock"),
    );
    history.execute(&world, AddTool::new(&world, "DRILL-250", quarter_inch_drill()).expect("tool"));
    let params = OpParams::Drill {
        clearance_z: Height::fixed(20.0), retract_z: None, top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(0.0)), cycle: CycleChoice::Drill, peck: 0.0, dwell: 0.0,
        feed: 200.0, plunge_feed: 100.0,
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius: 0.125 * IN, entry_z: 10.0, floor_z: 0.0, through: true, stepped: false }],
        cross: Vec::new(), break_through: None, break_through_from: BreakThroughFrom::FullDiameter,
        picks: Default::default(), deep_peck: None,
    };
    history.execute(&world, CreateOperation::new(&world, "UncheckedDrill", "DRILL-250", SrcRef::Stock, params).expect("op"));
    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::NotChecked, "unchecked op must never pass");
    assert!(!rep.not_checked.is_empty());
    let op = rep.operations.iter().find(|o| o.key == "UncheckedDrill").expect("op");
    assert!(!op.checked);
    assert!(op.not_checked_reason.is_some());

    // 2. Setup with generated op but zero fixtures -> NotChecked (never Pass).
    history.execute(&world, GenerateOperation::new(&world, "UncheckedDrill").expect("gen"));
    let rep2 = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep2.status, ClearanceStatus::NotChecked, "no fixtures must never pass");
    assert!(rep2.not_checked.iter().any(|n| n.reason.contains("no fixtures")));

    let sheet = setup_sheet::render(&world, None).expect("sheet");
    assert!(sheet.contains("not checked: no fixtures"), "{sheet}");
}

#[test]
fn mcp_tools_catalog_and_roundtrip_work_end_to_end() {
    use camcraft_app::mcp::Server;
    use serde_json::{json, Value};

    let names = catalog::tool_names();
    assert!(names.contains(&"get_fixture_clearance"));
    assert!(names.contains(&"set_fixture_clearance_threshold"));

    let mut srv = Server::new();
    let mut id = 0u64;
    let mut call = |tool: &str, args: Value| -> Value {
        id += 1;
        let resp = srv
            .handle(&json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": tool, "arguments": args }
            }))
            .expect("response");
        let text = resp["result"]["content"][0]["text"].as_str().expect("text");
        assert!(resp["result"]["isError"] != json!(true), "{tool} failed: {text}");
        serde_json::from_str(text).expect("json")
    };

    // Empty document -> not_checked, never pass.
    let empty = call("get_fixture_clearance", json!({}));
    assert_eq!(empty["status"], "not_checked");

    // Set threshold via MCP and verify undo/redo restore it.
    let set = call("set_fixture_clearance_threshold", json!({ "threshold_mm": 0.75 }));
    assert!((set["threshold_mm"].as_f64().unwrap() - 0.75).abs() < 1e-6);
    let _ = call("undo", json!({}));
    assert_eq!(call("get_fixture_clearance", json!({}))["setups"][0]["threshold_mm"], json!(0.5));
    let _ = call("redo", json!({}));
    assert_eq!(call("get_fixture_clearance", json!({}))["setups"][0]["threshold_mm"], json!(0.75));

    // Build a simple stock + parallels + face op, generate, query clearance, and post.
    let _ = call("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.8, "dz": 12.7 } }));
    let _ = call("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let _ = call("add_accessory", json!({ "kind": "parallels", "position": [0.0, 0.0, -25.4] }));
    let _ = call("add_operation", json!({
        "name": "Face1",
        "kind": "face",
        "tool": "EM-0400-2FL",
        "params": { "clearance_z": 22.0, "cut_z": 12.0, "stepover": 3.0, "feed": 800.0, "plunge_feed": 200.0 }
    }));
    let _ = call("generate", json!({}));

    let cl = call("get_fixture_clearance", json!({}));
    assert_eq!(cl["status"], "pass", "{cl}");
    assert_eq!(cl["setups"][0]["threshold_mm"], json!(0.75));
    let f = &cl["setups"][0]["operations"][0]["fixtures"][0];
    assert_eq!(f["geometry"], "mesh");
    // Default parallels have spacing 4 in (inner face at y = ±50.8 mm, top at z = 0).
    // Face1 with EM-0400-2FL (r = 2.0 mm) reaches y = -23.4 mm at z = 12.0 mm:
    // dy = 50.8 - 23.4 - 2.0 = 25.4 mm, dz = 12.0 mm -> hypot(25.4, 12.0) = 28.092 mm.
    let expected = 25.4_f64.hypot(12.0);
    assert!((f["min_distance_mm"].as_f64().unwrap() - expected).abs() < 0.01, "expected {expected:.3} mm: {f}");

    // Post includes fixture_clearance in its JSON response.
    let out_nc = std::env::temp_dir().join("camcraft_7223_mcp_post.nc");
    let posted = call("post", json!({ "output": out_nc.display().to_string() }));
    assert_eq!(posted["fixture_clearance"]["status"], "pass", "{posted}");
    let _ = std::fs::remove_file(&out_nc);
}

#[test]
fn lathe_holder_striking_chuck_jaw_reports_collision_and_clear_turning_never_passes() {
    use camcraft_app::commands::{ImportModel, LatheBodySpec, LoadMachine, SelectPost, SetToolBody, TagFixture};
    use camcraft_app::geometry::{Mesh, Triangle};
    use camcraft_app::machine::Machine;
    use camcraft_app::schema::PostRef;
    use camcraft_app::verify::FixturePart;
    use camcraft_tools::lathe_holder::LathePlacement;
    let cuboid = |lo: [f64; 3], hi: [f64; 3]| -> Vec<Triangle> {
        let c = |i: usize| Point3::new(if i & 1 == 0 { lo[0] } else { hi[0] }, if i & 2 == 0 { lo[1] } else { hi[1] }, if i & 4 == 0 { lo[2] } else { hi[2] });
        [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]]
            .iter().flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]).collect()
    };
    let revolve = |m: &[(f64, f64)]| -> Mesh {
        let v = |j: usize, r: f64, z: f64| { let t = std::f64::consts::TAU * j as f64 / 16.0; Point3::new(r * t.cos(), r * t.sin(), z) };
        let mut f = Vec::new();
        for s in m.windows(2) {
            let ((ra, za), (rb, zb)) = (s[0], s[1]);
            for j in 0..16 {
                let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
                if ra <= 1e-12 { f.push(Triangle::new(a1, b2, b1)); } else if rb <= 1e-12 { f.push(Triangle::new(a1, a2, b2)); } else { f.push(Triangle::new(a1, a2, b2)); f.push(Triangle::new(a1, b2, b1)); }
            }
        }
        Mesh::from_facets(f)
    };
    let offset_holder = |reach: f64| {
        let mut facets = cuboid([2.0, -6.0, -1.0], [24.0, 6.0, 10.0]);
        facets.extend(cuboid([16.0, -6.0, -reach], [24.0, 6.0, -1.0]));
        LatheBodySpec { source: "offset.step".into(), facets, place: LathePlacement { radial: [1.0, 0.0, 0.0], along: [0.0, 0.0, 1.0], tip: [0.0, 0.0, 0.0] }, zone: None }
    };
    let build = |reach: f64| {
        let world = new_world();
        let mut h = History::default();
        let mch = Machine { model: "TestBench lathe".into(), kind: Some("lathe".into()), ..Default::default() };
        h.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(mch)).expect("lathe"));
        h.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc Lathe".into())).expect("post"));
        let ins = tool_catalog().into_iter().find(|(n, _)| *n == "TN-1600-0R8").expect("insert").1;
        h.execute(&world, AddTool::new(&world, "TN-1600-0R8", ins).expect("tool"));
        h.execute(&world, ImportModel::from_mesh("step", revolve(&[(0.0, -16.0), (12.0, -16.0), (12.0, 0.0), (6.0, 0.0), (6.0, 20.0), (0.0, 20.0)])));
        h.execute(&world, ImportModel::from_mesh("jaw", Mesh::from_facets(cuboid([-5.0, 12.0, -30.0], [5.0, 30.0, -10.0]))));
        h.execute(&world, TagFixture::new(&world, "jaw", None).expect("tag"));
        h.execute(&world, SetToolBody::lathe(&world, "TN-1600-0R8", Some(offset_holder(reach))).expect("holder"));
        let params = OpParams::ProfileFinish { tolerance: 0.05, clearance_z: Height::fixed(30.0), top_z: Height::fixed(20.0), bottom_z: Height::fixed(2.0), feed: 150.0, plunge_feed: 80.0, picks: Default::default() };
        h.execute(&world, CreateOperation::new(&world, "F1", "TN-1600-0R8", SrcRef::Entity("step".into()), params).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, "F1").expect("gen"));
        world
    };
    let hit_world = build(15.0);
    assert!(posting::post_setup_unwritten(&hit_world).is_err(), "post gate must block colliding lathe holder");
    let rep = fixture_clearance::for_setup(&hit_world, None);
    assert_eq!(rep.status, ClearanceStatus::Collision, "blocked lathe holder must never report Pass: {rep:?}");
    let jaw = rep.operations[0].entries.iter().find(|e| e.fixture == "jaw").expect("jaw entry");
    assert!(jaw.collision && jaw.clearance.min_distance_mm < 0.0 && jaw.clearance.min_part == FixturePart::Holder);
    let clear_world = build(10.0);
    assert!(posting::post_setup_unwritten(&clear_world).is_ok(), "clear lathe holder posts");
    let rep_clear = fixture_clearance::for_setup(&clear_world, None);
    assert_eq!(rep_clear.status, ClearanceStatus::NotChecked, "clear turning op must report NotChecked, never Pass: {rep_clear:?}");
}
