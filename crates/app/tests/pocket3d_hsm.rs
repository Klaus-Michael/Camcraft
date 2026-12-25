//! The 3D Pocket under HSM Adaptive through the app (M11.4 owed
//! "Pocket3D port of the same planner"): the user's own part
//! (`testdata/models/Milling-test.step`, a D-shaped plate with a blind
//! bore) roughed through the commands with `strategy: Adaptive` - every
//! level planned by the 2D HSM planner inside the 3-D ladder's level
//! law - verifies clean against the part solid; a level the planner
//! refuses is said in the path's notes with its Z (the op's status
//! summary carries them), never silently swapped; the stamp tells
//! Adaptive from the rings (an old Adaptive op goes Stale once, an
//! OffsetRings op keeps its digest); and the default's output is
//! `golden_cl`'s business, unchanged.
//!
//! Gate map (M11.4): covers app::operation (params digest, generate's
//! Pocket3D arm), app::commands, sim::verify.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Links;
use camcraft_app::machining2d::PocketStrategy;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, AreaControls, Containment, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::model;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-1000-4FL";

fn pocket_op(strategy: PocketStrategy) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 4.0,
        stock_to_leave: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        retract_z: Some(Height::of(HeightReference::TopOfStock, 2.0)),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

/// The user's part in a 70 x 70 block from Z -7, the 10 mm tool, one op
/// generated through the commands: its path and its warnings.
///
/// The op's area is the part's own silhouette, the whole tool inside it
/// (Tool containment: Inside). Since #1774 (PR #1780) a whole-model 3D
/// Pocket with no area control also clears the block around the part,
/// out to the stock's outline. That is right for the user's job, but it
/// is not the bore: around the 60 mm disc the 70 x 70 block is one wide
/// ring with the part as its island, and the planner budgets of #850
/// were never set for it. The control keeps the pocket on the footprint
/// this test pins (the source-built silhouette exactly, as before #1749:
/// `boundary::resolve` gives it back unchanged, and a controlled region
/// skips the open-side growth), so the triple below still reads the
/// bore's plan.
fn user_job(params: OpParams) -> (World, Toolpath, Vec<String>) {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    let imp = ImportModel::new(&path).expect("the user's STEP imports");
    // PR #2904 replaces the 952-facet truck mesh with solidcore's mesh.
    // The cutting regions and fitted arcs use this measured mesh.
    // Issue #3886: the solidcore bump of PR #3802 (df899f029) meshes this
    // fixture to 5232 facets (6228 at its parent 940cc5d0e).
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert_eq!(imp.mesh().facets.len(), 5232, "the mesh behind the Linux path pin");
    }
    let name = imp.name().to_string();
    h.execute(&world, imp);
    let loc = Location { pos: Point3::new(0.0, 0.0, -7.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 70.0, dz: 27.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Entity(name), params.clone()).expect("create"));
    let inside = AreaControls { containment: Some(Containment::Inside), ..Default::default() };
    h.execute(&world, EditOperationParams::with_area(&world, "Op1", params, inside).expect("area"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    let e = model::find_by_name(&world, "Op1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let warns = tp.warnings.iter().map(|w| format!("{w:?}")).collect();
    (world, tp.path.clone(), warns)
}

#[test]
#[ignore = "heavy lane: HSM Adaptive over every level of the user's STEP bore, verified against the part solid, ~220 s debug (release tier); the planner laws' debug twin is motion pocket3d_hsm::an_open_level_holds_the_planner_laws"]
fn the_users_bore_roughs_adaptive_level_by_level_and_verifies_clean() {
    let (_, path, warns) = user_job(pocket_op(PocketStrategy::Adaptive));
    assert!(warns.is_empty(), "every level verifies clean: {warns:?}\nnotes {:?}", path.notes);
    let planar = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z).count();
    assert!(planar > 0, "the ladder cuts");
    let mut levels: Vec<f64> = path.moves.iter()
        .filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z)
        .map(|m| m.to.z)
        .collect();
    levels.sort_by(f64::total_cmp);
    levels.dedup();
    assert_eq!(levels, [0.0, 5.0, 10.0, 15.0], "every intended level cuts; no stock-face air level");
    // The HSM plan's arcs ride the levels (or the level says why not).
    let arcs = path.moves.iter().filter(|m| m.arc.is_some() && m.from.z == m.to.z).count();
    let fell: Vec<&String> = path.notes.iter().filter(|n| n.contains("Offset rings cut the level at Z")).collect();
    assert!(arcs > 0 || !fell.is_empty(), "{:?}", path.notes);
    // Never a silent switch: a rings level names its Z in the notes,
    // and the op's status line carries the notes.
    for n in &fell {
        assert!(n.contains("Z ") && n.starts_with("adaptive: the HSM plan"), "{n}");
        let line = path.status_summary("Op1", 0, camcraft_app::units::Unit::Millimeters);
        assert!(line.contains("Offset rings"), "{line}");
    }
    // Issue #850: the growth planner's budgets never refuse a level of
    // the bore (its finely tessellated outline is heavy geometry over a
    // short walk); only the levels whose plan would cross itself go to
    // the rings. A budget that cut a level would change the path silently
    // under the assertions above.
    assert!(!path.notes.iter().any(|n| n.contains("planning budget") || n.contains("too detailed")), "{:?}", path.notes);
    // No level falls back (issue #980 part 2). Since #850 the top level
    // (Z 20) fell back as "crosses itself", and since PR #839 (the 0.005
    // mm STEP chord) the Z 10 level too - both for one reason, not the
    // mesh: the entry orbit's closing vertex stood an ulp off its start
    // (`adaptive::rings::circle`), and the plan's crossing law read the
    // spiral leaving it as crossing the orbit's first chord. Which levels
    // the float noise hit was luck of the outline; #839 only reshuffled
    // it. The orbit now closes exactly on its start and every level keeps
    // its HSM plan.
    assert!(fell.is_empty(), "{fell:?}");
    // The path as the fix plans it - every level HSM, its fitted arcs
    // back. Since #2004 (PR #2013) the ladder starts one stepdown under
    // Top Z: the stock top is Top Z (Z 20), so the level at Z 20 cut only
    // air - feeds on the stock face and its microlift returns over it, the
    // most moves of the path. The levels are now Z 15, 10, 5, 0. Proved on
    // Windows, release: from the first Z 15 feed on, the moves at
    // f887908f9 (the parent of the #2013 merge) and at 7c46c4d4c are
    // identical (4710 moves, same Debug hash); the Z 20 level held 11303
    // moves, 10672 planar feeds, 878 arcs, all at Z 20 or over it. Older:
    // main f490458a 6500 / 6464 / 222 (Z 20 and Z 10 rings); 575f02d8^1
    // (before #839) 5530 / 5497 / 600 (Z 20 rings).
    // The planner's output differs slightly between platforms (floating
    // point differs in the last bits; making it bit-stable is #1010), so
    // the triple is exact PER MEASURED PLATFORM - a real change still
    // trips it on the release platform - and a band only where nobody has
    // measured yet. A change to the planner or the mesh that moves these
    // re-measures them and says why.
    println!("moves {} planar {planar} arcs {arcs} notes {:?}", path.moves.len(), path.notes);
    let got = (path.moves.len(), planar, arcs);
    assert!(bore_path_matches(got), "the bore's path as the fix plans it: {got:?} {:?}", path.notes);
}

/// Issue #1950: the user's part as a whole model (no area control): the
/// footprint reaches past the 70 x 70 stock, each level's stock ring is
/// planned from the air, and every level keeps the HSM plan and verifies
/// clean against the part solid.
#[test]
#[ignore = "known-fail #1950 | pocket3d_hsm | the_users_whole_model_bore_roughs_adaptive_on_each_level | every level keeps the HSM plan"]
fn the_users_whole_model_bore_roughs_adaptive_on_each_level() {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/Milling-test.step");
    let imp = ImportModel::new(&path).expect("the user's STEP imports");
    let name = imp.name().to_string();
    h.execute(&world, imp);
    let loc = Location { pos: Point3::new(0.0, 0.0, -7.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 70.0, dy: 70.0, dz: 27.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Entity(name), pocket_op(PocketStrategy::Adaptive)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate"));
    let e = model::find_by_name(&world, "Op1").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("cached path");
    let areas = camcraft_app::machining2d::rings_fallbacks(&tp.path.notes);
    assert_eq!(tp.warnings.len(), usize::from(areas > 0), "only the fallback is reported: {:?}", tp.warnings);
    assert!(tp.warnings.iter().all(|w| {
        matches!(w, camcraft_app::verify::Warning::StrategyFallback { areas: n, .. } if *n == areas)
            && !w.blocks_post()
    }), "unexpected warnings: {:?}\nnotes {:?}", tp.warnings, tp.path.notes);
    let fell: Vec<&String> = tp.path.notes.iter().filter(|n| n.contains("Offset rings cut")).collect();
    // known-fail-assert
    assert!(fell.is_empty(), "every level keeps the HSM plan: {fell:?}");
    assert!(tp.path.notes.iter().any(|n| n.contains("cut from the air")), "{:?}", tp.path.notes);
    assert!(!tp.path.notes.iter().any(|n| n.contains("planning budget")), "{:?}", tp.path.notes);
}

/// The bore's (moves, planar feeds, arcs) since issue #4010. Each level is
/// one star cell and takes the morph spiral: Z 15 and Z 5 cut 330.07 mm
/// (410 planar feeds, 78 arcs), Z 10 and Z 0 cut 334.31 mm (397 planar
/// feeds, 72 arcs). Before the fix, the opening of the Z 15 and Z 5
/// outlines (328 vertices) kept edges one Clipper unit long that turned
/// back about the pole. The star law refused them, and the growth rings
/// cut those levels in 999.92 mm (1933 planar feeds, 918 arcs) and 0.15 mm
/// short of the wall in -Y. Every level verifies clean and none falls back.
const BORE_PIN: (usize, usize, usize) = (1642, 1614, 300);
/// The reading before issue #4010, after the solidcore bump of PR #3802
/// (issue #3886): Z 15 and Z 5 on the growth rings.
#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
))]
const BORE_PIN_BEFORE_4010: (usize, usize, usize) = (4688, 4660, 1980);
/// The reading before the bump, at 940cc5d0e (the parent of df899f029).
#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
))]
const BORE_PIN_BEFORE_3802: (usize, usize, usize) = (3158, 3130, 1141);

/// The bore's (moves, planar feeds, arcs) on this platform (issue #980).
fn bore_path_matches(got: (usize, usize, usize)) -> bool {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        // Issue #4010: NOT measured on Windows after the star-cell fix.
        // Windows equalled macOS arm64 before it (BORE_PIN_BEFORE_4010),
        // so the pin follows the macOS reading; measure it at the next
        // Windows run.
        // Issue #3886: (4688, 4660, 1980) measured on Windows x86_64,
        // release, at 6d0381f19 and 2e2d40cb3 (after the solidcore bump of
        // PR #3802); this platform does not assert the facet count.
        // Issue #3050: before it, measured on Windows x86_64, release, at d66400b78
        // (upstream main): every level verifies clean, none falls back.
        // The PR #2904 mesh (6228 facets at the same chord cap) moved the
        // counts; they now equal the Linux and macOS arm64 triple. Before:
        // (4716, 4688, 549), issue #2004 (PR #2013), 7c46c4d4c; and before
        // that (16017, 15360, 1427), issue #1402, main 5eeb0370e.
        got == BORE_PIN
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        // PR #2904 (bac4a96c7) changes this fixture's mesh from 952 to
        // 6228 facets at the same chord cap (decision #917). The fixture
        // and HSM planner are unchanged; the mesh changes the cutting
        // regions and their proved arc fits. The old truck-mesh reading
        // was (4726, 4698, 549), issue #2004 (PR #2013). Every cutting
        // level still verifies clean, with no fallback or planning-budget
        // stop. Issue #3886: the solidcore bump of PR #3802 makes the mesh
        // 5232 facets; measured in release at df899f029 and baad348f1, and
        // (3158, 3130, 1141) with 6228 facets at its parent 940cc5d0e.
        // Issue #4010: NOT measured on Linux after the star-cell fix.
        // Linux equalled macOS arm64 before it (BORE_PIN_BEFORE_4010), so
        // the pin follows the macOS reading; measure it at the next Linux
        // run.
        got == BORE_PIN
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        // Issue #2371: measured in release on PR #2934 at 48071efd4 and
        // unmodified main 61a817bed. Every level verifies clean, none
        // falls back, and no planning budget is reached. Issue #4010:
        // measured in release on upstream main 498382c8e as
        // BORE_PIN_BEFORE_4010 (the Windows and Linux triple), and as
        // BORE_PIN with the star-cell fix on top of it.
        got == BORE_PIN
    } else {
        // Not measured here yet. Measure this platform and add its exact
        // triple above. Until then use the fallback band.
        unmeasured_bore_path_matches(got)
    }
}

// Issue #3085: center the unmeasured-platform band on the current reading
// (issue #4010: BORE_PIN), not an old one. Keep the previous half-widths
// (15 moves/planar feeds, 10 arcs); this is not a measurement.
fn unmeasured_bore_path_matches(got: (usize, usize, usize)) -> bool {
    let (moves, planar, arcs) = got;
    (1627..=1657).contains(&moves) && (1599..=1629).contains(&planar) && (290..=310).contains(&arcs)
}

#[test]
fn the_unmeasured_bore_band_accepts_the_current_pin() {
    assert!(unmeasured_bore_path_matches(BORE_PIN));
}

#[test]
fn the_unmeasured_bore_band_checks_each_boundary() {
    let (m, p, a) = BORE_PIN;
    for got in [(m - 15, p, a), (m + 15, p, a), (m, p - 15, a), (m, p + 15, a), (m, p, a - 10), (m, p, a + 10)] {
        assert!(unmeasured_bore_path_matches(got), "the band must include {got:?}");
    }
    for got in [(m - 16, p, a), (m + 16, p, a), (m, p - 16, a), (m, p + 16, a), (m, p, a - 11), (m, p, a + 11)] {
        assert!(!unmeasured_bore_path_matches(got), "the band must reject {got:?}");
    }
}

#[test]
fn the_unmeasured_bore_band_rejects_the_old_mesh_readings() {
    for got in [(4716, 4688, 549), (4726, 4698, 549), (3158, 3130, 1141), (4688, 4660, 1980)] {
        assert!(!unmeasured_bore_path_matches(got), "the band must reject the old mesh reading {got:?}");
    }
}

/// The exact pin of a measured platform rejects each adjacent count.
#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", target_arch = "aarch64")
))]
fn assert_bore_pin_is_exact(pin: (usize, usize, usize)) {
    assert!(bore_path_matches(pin));
    let (m, p, a) = pin;
    for got in [(m - 1, p, a), (m + 1, p, a), (m, p - 1, a), (m, p + 1, a), (m, p, a - 1), (m, p, a + 1)] {
        assert!(!bore_path_matches(got), "the count pin must reject {got:?}");
    }
}

#[test]
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn the_linux_x86_64_bore_count_pin_is_exact() {
    assert_bore_pin_is_exact(BORE_PIN);
    assert!(!bore_path_matches((4726, 4698, 549)), "the count pin must reject the old truck-mesh reading");
    assert!(!bore_path_matches(BORE_PIN_BEFORE_3802), "the count pin must reject the reading before the solidcore bump");
    assert!(!bore_path_matches(BORE_PIN_BEFORE_4010), "the count pin must reject the growth-ring reading before #4010");
}

#[test]
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
fn the_windows_x86_64_bore_count_pin_is_exact() {
    assert_bore_pin_is_exact(BORE_PIN);
    assert!(!bore_path_matches((4716, 4688, 549)), "the count pin must reject the old truck-mesh reading");
    assert!(!bore_path_matches(BORE_PIN_BEFORE_3802), "the count pin must reject the reading before the solidcore bump");
    assert!(!bore_path_matches(BORE_PIN_BEFORE_4010), "the count pin must reject the growth-ring reading before #4010");
}

#[test]
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn the_macos_arm64_bore_count_pin_is_exact() {
    assert_bore_pin_is_exact(BORE_PIN);
    assert!(!bore_path_matches(BORE_PIN_BEFORE_3802), "the count pin must reject the reading before the solidcore bump");
    assert!(!bore_path_matches(BORE_PIN_BEFORE_4010), "the count pin must reject the growth-ring reading before #4010");
}

#[test]
fn the_stamp_tells_the_hsm_plan_from_the_rings() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let stamp = |s: PocketStrategy| operation::current_stamp(&world, TOOL, &SrcRef::Stock, &pocket_op(s), "X", None);
    let hsm = stamp(PocketStrategy::Adaptive);
    assert!(hsm.is_some());
    assert_ne!(hsm, stamp(PocketStrategy::OffsetRings), "the HSM plan is a new generation of the word");
    assert_ne!(hsm, stamp(PocketStrategy::Waterline));
}
