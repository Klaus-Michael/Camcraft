//! #7223: pinning tests for pattern-folder shifted copies in the fixture
//! clearance report (`ClearanceStatus::Collision`, `ClearanceStatus::Warning`,
//! `ClearanceStatus::Pass` when the offending copy is disabled, and
//! `ClearanceStatus::NotChecked` when a pattern folder is refused).
//!
//! Gate map: covers app::fixture_clearance, app::pattern_folder, app::posting.
//!
//! Provenance: our own end-to-end pinning tests modeled on
//! `tests/mcp/pattern_folder_law.rs`.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreatePatternFolder, GenerateOperation, History,
    SetPatternInstanceEnabled, SetStock, SetWcsFlip, TagFixture,
};
use camcraft_app::fixture_clearance::{self, ClearanceStatus};
use camcraft_app::geometry::{Point3, Triangle};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::{self, PostWarningKind};
use camcraft_app::schema::{PatternKind, PatternOrder};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog as tool_catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn build_patterned_face(count: u32) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 30.0, dy: 30.0, dz: 20.0 }, Default::default())
            .expect("box stock"),
    );
    let tool = tool_catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-1000-4FL")
        .map(|(_, t)| t)
        .expect("EM-1000-4FL in catalog");
    h.execute(&world, AddTool::new(&world, "EM-1000-4FL", tool).expect("add tool"));

    let params = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 8.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-1000-4FL", SrcRef::Stock, params).expect("Face1"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("gen Face1"));

    let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count, spacing: 40.0 };
    h.execute(
        &world,
        CreatePatternFolder::new(&world, &kind, PatternOrder::ByTool, &["Face1".to_owned()])
            .expect("Pattern1"),
    );
    (world, h)
}

fn spawn_block_fixture(world: &World, h: &mut History, lo: Point3, hi: Point3) {
    let block = model::spawn(world, "Block");
    let tri = Triangle::new(lo, hi, Point3::new(lo.x, hi.y, hi.z));
    model::set_facets(world, &block, vec![tri].into());
    model::set_rev(world, &block, 1);
    h.execute(world, TagFixture::new(world, "Block", None).expect("tag Block"));
}

#[test]
fn pattern_copy_striking_fixture_reports_collision_until_disabled() {
    let (world, mut h) = build_patterned_face(3);
    let stock = model::stock_world_aabb(&world).expect("stock box");
    spawn_block_fixture(
        &world,
        &mut h,
        Point3::new(stock.min.x + 50.0, stock.min.y, 0.0),
        Point3::new(stock.min.x + 60.0, stock.max.y, 22.0),
    );

    let gate = posting::verification_gate(&world);
    assert!(
        gate.iter().any(|p| p.contains("Face1 copy 2 (Pattern1)") && p.contains("Block")),
        "post gate must block copy 2: {gate:?}"
    );

    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::Collision, "copy 2 strike must report Collision");
    let copy1 = rep.operations.iter().find(|o| o.name == "Face1").expect("Face1");
    let copy1_block = copy1.entries.iter().find(|e| e.fixture == "Block").expect("copy 1 Block");
    assert!(!copy1_block.collision && copy1_block.clearance.min_distance_mm > 0.0);

    let copy2 = rep
        .operations
        .iter()
        .find(|o| o.name == "Face1 copy 2 (Pattern1)")
        .expect("Face1 copy 2 (Pattern1) report row");
    assert!(copy2.checked);
    let copy2_block = copy2.entries.iter().find(|e| e.fixture == "Block").expect("copy 2 Block");
    assert!(copy2_block.collision);
    assert!(
        copy2_block.clearance.min_distance_mm < 0.0,
        "expected negative clearance on copy 2, got {}",
        copy2_block.clearance.min_distance_mm
    );

    // Disabling copy 2 clears both the post gate and the clearance report.
    h.execute(&world, SetPatternInstanceEnabled::new(&world, "Pattern1", 2, false).expect("copy 2 off"));
    assert!(posting::verification_gate(&world).is_empty(), "copy 2 disabled: gate must pass");
    let rep_off = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep_off.status, ClearanceStatus::Pass, "copy 2 disabled: clearance must pass: {rep_off:?}");
    assert!(
        !rep_off.operations.iter().any(|o| o.name == "Face1 copy 2 (Pattern1)"),
        "disabled copy 2 must not be judged"
    );
}

#[test]
fn pattern_copy_below_threshold_emits_warning_naming_copy() {
    let (world, mut h) = build_patterned_face(2);
    let stock = model::stock_world_aabb(&world).expect("stock box");
    // Face1 cuts at Z = 19.5; placing Block top at Z = 19.2 gives 0.300 mm clearance under copy 2.
    spawn_block_fixture(
        &world,
        &mut h,
        Point3::new(stock.min.x + 50.0, stock.min.y, 0.0),
        Point3::new(stock.min.x + 60.0, stock.max.y, 19.2),
    );

    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::Warning, "{rep:?}");
    assert_eq!(rep.warnings.len(), 1, "{:?}", rep.warnings);
    let w = &rep.warnings[0];
    assert_eq!(w.op_name, "Face1 copy 2 (Pattern1)");
    assert_eq!(w.fixture, "Block");
    assert!((w.distance_mm - 0.300).abs() < 0.01, "got {:.4} mm", w.distance_mm);
    assert!(w.message.contains("Face1 copy 2 (Pattern1)"), "{}", w.message);

    let posted = posting::post_setup_unwritten(&world).expect("positive clearance posts with warning");
    assert!(posted.warning_kinds.contains(&PostWarningKind::FixtureClearance));
    assert!(
        posted.warnings.iter().any(|msg| msg.contains("Face1 copy 2 (Pattern1)") && msg.contains("0.300 mm")),
        "{:?}",
        posted.warnings
    );
}

#[test]
fn refused_pattern_folder_marks_clearance_not_checked_never_pass() {
    let (world, mut h) = build_patterned_face(2);
    let stock = model::stock_world_aabb(&world).expect("stock box");
    // Place Block well below the cut so clearance would otherwise be Pass.
    spawn_block_fixture(
        &world,
        &mut h,
        Point3::new(stock.min.x + 50.0, stock.min.y, -20.0),
        Point3::new(stock.min.x + 60.0, stock.max.y, -10.0),
    );
    assert_eq!(
        fixture_clearance::for_setup(&world, None).status,
        ClearanceStatus::Pass,
        "baseline before WCS flip must be Pass"
    );

    // Flipping the setup WCS causes the pattern folder to be refused at post.
    h.execute(&world, SetWcsFlip::for_setup(&world, None, [true, false, false]).expect("flip WCS"));

    let gate = posting::verification_gate(&world);
    assert!(
        gate.iter().any(|p| p.contains("Pattern1") && p.contains("turned or flipped")),
        "post gate must refuse pattern folder on flipped WCS: {gate:?}"
    );
    assert!(
        posting::post_setup_unwritten(&world).is_err(),
        "post must be blocked on refused pattern folder"
    );

    let rep = fixture_clearance::for_setup(&world, None);
    assert_eq!(
        rep.status,
        ClearanceStatus::NotChecked,
        "refused pattern folder must mark clearance NotChecked, never Pass: {rep:?}"
    );
    assert!(
        rep.not_checked
            .iter()
            .any(|n| n.reason.contains("Pattern1") && n.reason.contains("turned or flipped")),
        "not_checked must carry the pattern folder refusal text: {:?}",
        rep.not_checked
    );
}

fn closed_box_tris(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// Build a 2.0 mm tolerance finish contour (1.0 mm smoothing deviation when
/// `PostOptions.smoothing` is on) beside a clamp standing `gap` mm outside
/// the nominal cutter sweep (closed mesh when `closed_mesh`, else open box).
fn contour_beside_clamp_smoothing(gap: f64, smooth: bool, closed_mesh: bool) -> World {
    use camcraft_app::commands::{ImportModel, SetPostOptions};
    use camcraft_app::geometry::cube as solid;
    use camcraft_app::links::Links;
    use camcraft_app::machining2d::{Lead, Side};
    use camcraft_app::schema::{Location, PostOptions};

    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 1.0 }, Location::default())
            .expect("stock"),
    );
    let tool = tool_catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("EM-0600-4FL");
    h.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    h.execute(
        &world,
        ImportModel::from_mesh("plate", solid(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 30.0, 1.0))),
    );
    let op = OpParams::Contour {
        tilt: None,
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(3.0),
        top_z: Height::fixed(1.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 1.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 2.0,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(
        &world,
        CreateOperation::new(&world, "Contour1", "EM-0600-4FL", SrcRef::Entity("plate".into()), op)
            .expect("Contour1"),
    );
    h.execute(&world, GenerateOperation::new(&world, "Contour1").expect("gen Contour1"));
    let e = model::find_by_name(&world, "Contour1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("generated").path;
    let edge = path
        .moves
        .iter()
        .filter(|m| m.to.z <= 1.0 && m.from.z <= 1.0)
        .flat_map(|m| [m.from.x, m.to.x])
        .fold(f64::INFINITY, f64::min)
        - 3.0;
    let clamp = model::spawn(&world, "Clamp");
    let lo = Point3::new(edge - gap - 30.0, 5.0, -10.0);
    let hi = Point3::new(edge - gap, 25.0, 2.0);
    let tris = if closed_mesh {
        closed_box_tris(lo, hi)
    } else {
        vec![Triangle::new(lo, hi, Point3::new(lo.x, hi.y, hi.z))]
    };
    model::set_facets(&world, &clamp, tris.into());
    model::set_rev(&world, &clamp, 1);
    h.execute(&world, TagFixture::new(&world, "Clamp", None).expect("tag Clamp"));
    if smooth {
        let on = PostOptions { smoothing: true, ..posting::post_options(&world) };
        h.execute(&world, SetPostOptions::new(&world, on).expect("smoothing on"));
    }
    world
}

#[test]
fn smoothing_deviation_inside_clamp_gap_reports_collision_and_clears_when_off() {
    // 2.0 mm contour tolerance -> 1.0 mm smoothing deviation; 0.7 mm clamp gap is
    // inside the smoothing band (effective clearance = -0.3 mm).
    let smooth_world = contour_beside_clamp_smoothing(0.7, true, true);
    let gate = posting::verification_gate(&smooth_world);
    assert!(
        gate.iter().any(|p| p.contains("Contour1") && p.contains("Clamp")),
        "post gate must block clamp inside smoothing deviation: {gate:?}"
    );
    let rep = fixture_clearance::for_setup(&smooth_world, None);
    assert_eq!(rep.status, ClearanceStatus::Collision, "smoothing on must report Collision: {rep:?}");
    let clamp = rep.operations[0].entries.iter().find(|e| e.fixture == "Clamp").expect("Clamp entry");
    assert!(clamp.clearance.used_mesh && clamp.collision && clamp.clearance.min_distance_mm < 0.0, "{clamp:?}");
    assert!(
        (clamp.clearance.min_distance_mm + 0.3).abs() < 0.02,
        "expected ~-0.3 mm with 1.0 mm deviation on 0.7 mm gap, got {:.4} mm",
        clamp.clearance.min_distance_mm
    );
    // Even with threshold = 0.0, collision still reports Collision, never Pass.
    let rep_zero = fixture_clearance::for_setup_with_threshold(&smooth_world, None, 0.0);
    assert_eq!(rep_zero.status, ClearanceStatus::Collision, "threshold 0 must still report Collision");

    // With smoothing off on the same 0.7 mm gap (> 0.5 mm threshold), gate and report Pass.
    let off_world = contour_beside_clamp_smoothing(0.7, false, true);
    assert!(posting::verification_gate(&off_world).is_empty(), "smoothing off: gate must be clear");
    let rep_off = fixture_clearance::for_setup(&off_world, None);
    assert_eq!(rep_off.status, ClearanceStatus::Pass, "smoothing off must report Pass: {rep_off:?}");
    let clamp_off = rep_off.operations[0].entries.iter().find(|e| e.fixture == "Clamp").expect("Clamp");
    assert!(
        (clamp_off.clearance.min_distance_mm - 0.7).abs() < 0.02,
        "expected ~0.7 mm with smoothing off, got {:.4} mm",
        clamp_off.clearance.min_distance_mm
    );
}

#[test]
fn smoothing_deviation_on_unmeshed_box_fixture_reports_collision_and_clears_when_off() {
    let smooth_world = contour_beside_clamp_smoothing(0.7, true, false);
    let gate = posting::verification_gate(&smooth_world);
    assert!(
        gate.iter().any(|p| p.contains("Contour1") && p.contains("Clamp")),
        "post gate must block unmeshed box inside smoothing deviation: {gate:?}"
    );
    let rep = fixture_clearance::for_setup(&smooth_world, None);
    assert_eq!(rep.status, ClearanceStatus::Collision, "unmeshed box smoothing on must collide: {rep:?}");
    let clamp = rep.operations[0].entries.iter().find(|e| e.fixture == "Clamp").expect("Clamp entry");
    assert!(!clamp.clearance.used_mesh, "open mesh fixture must fall back to collision box");
    assert!(clamp.collision && (clamp.clearance.min_distance_mm + 0.3).abs() < 0.02, "{clamp:?}");
    let rep_zero = fixture_clearance::for_setup_with_threshold(&smooth_world, None, 0.0);
    assert_eq!(rep_zero.status, ClearanceStatus::Collision, "threshold 0 must still report Collision");

    let off_world = contour_beside_clamp_smoothing(0.7, false, false);
    assert!(posting::verification_gate(&off_world).is_empty(), "smoothing off: gate must be clear");
    let rep_off = fixture_clearance::for_setup(&off_world, None);
    assert_eq!(rep_off.status, ClearanceStatus::Pass, "unmeshed box smoothing off must pass: {rep_off:?}");
}
