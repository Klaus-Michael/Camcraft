//! Issue #5568: 2D Adaptive on the two benchmark parts of a shop user -
//! an open-ended slot and two bosses (tool 6 mm, stepdown 4). The issue
//! wants an adaptive plan with no Offset-rings fallback on each part, in
//! under 20 s. Today the spiral falls back on both parts, and the
//! trochoidal method plans the two bosses in 51 s: those tests start
//! red and carry the known-fail marker. Each test first holds what
//! must never move: the part is cut, the path verifies clean, and a
//! fallback is said with its reason.
//!
//! Gate map: covers camcraft_motion::machining2d (adaptive, pocket_hsm,
//! adaptive_troch).
//! Provenance: our own regression of the issue's two parts; no vendor
//! material consulted.

#[path = "../common/bench_5568.rs"]
mod bench;

use bench::{D, open_slot, round_bosses, stock};
use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Point2, Region};
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{GenError, PocketParams, PocketStrategy, adaptive_trochoidal, pocket, rings_fallbacks};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// The issue's time limit for one generation (s), read in release only:
/// a debug build is several times slower.
const LIMIT_S: f64 = 20.0;

fn params(top_z: f64, bottom_z: f64) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: D,
        stepover: 1.2,
        stock_to_leave: 0.0,
        clearance_z: top_z + 25.0,
        retract_z: Some(top_z + 10.0),
        top_z,
        bottom_z,
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: camcraft_motion::links::Links::PLANAR,
    }
}

fn warnings(path: &Toolpath, reg: &Region, top_z: f64) -> Vec<Warning> {
    let tool = ToolGeom { radius: D * 0.5, nose_radius: 0.0, flute_len: 30.0, shank_radius: D * 0.5, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 };
    let cx = VerifyContext {
        region: reg,
        stock: None,
        model: None,
        tool: &tool,
        cutter: None,
        mode: Mode::Area,
        stock_top_z: top_z,
        clearance_z: top_z + 25.0,
        stock_to_leave: 0.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        finish_tol: None,
        fixtures: &[],
        spindle: None,
        ..Default::default()
    };
    verify(path, &cx)
}

/// One run of the issue's table: the part is cut, the path is chained and
/// finite and verifies clean, and each Offset-rings fallback is said with
/// the HSM plan's reason. Prints the reading; returns the fallback count
/// and the time.
fn run(name: &str, reg: &Region, top_z: f64, f: impl FnOnce() -> Result<Toolpath, GenError>) -> (usize, f64) {
    let t0 = std::time::Instant::now();
    let r = f();
    let secs = t0.elapsed().as_secs_f64();
    let path = match r {
        Ok(p) => p,
        Err(e) => panic!("{name} is cut, or falls back by name - never refused whole: {e}"),
    };
    let fell = rings_fallbacks(&path.notes);
    eprintln!("#5568 {name}: {secs:.1} s, {} moves, {fell} fallbacks", path.moves.len());
    for n in &path.notes {
        eprintln!("  note: {n}");
    }
    assert!(!path.moves.is_empty() && path.is_chained() && path.all_finite(), "{name}: a chained finite path");
    let warns = warnings(&path, reg, top_z);
    assert!(warns.is_empty(), "{name} verifies clean: {warns:?}");
    let named = path.notes.iter().filter(|n| n.contains("Offset rings cut") && n.contains("adaptive: the HSM plan ")).count();
    assert_eq!(named, fell, "{name}: each fallback is said with its reason: {:?}", path.notes);
    (fell, secs)
}

/// The bosses' area as the operation sees it: the block's section at the
/// boss tops, to the stock edge on each side.
fn boss_area() -> Region {
    round_bosses(&stock())
}

/// The fixtures are the parts of the issue: the slot is open at the
/// block's side and stays inside the block, the bosses stand in the block.
#[test]
fn the_benchmark_fixtures_are_the_parts_of_the_issue() {
    let slot = open_slot(0.0);
    assert!(slot.contains(Point2::new(119.0, 40.0)) && slot.contains(Point2::new(60.0, 40.0)) && !slot.contains(Point2::new(31.0, 40.0)));
    let Ok(out) = slot.difference(&stock()) else { panic!("difference") };
    assert!(out.is_empty() || out.area() < 1e-6, "the slot is inside the block");
    let b = boss_area();
    assert!(!b.contains(Point2::new(30.0, 40.0)) && !b.contains(Point2::new(90.0, 40.0)) && b.contains(Point2::new(60.0, 40.0)));
}

/// The two bosses under the spiral today: the area is cut and verifies
/// clean, and what cuts it is said (the default lane's pin, ~2 s).
#[test]
fn the_two_bosses_are_cut_clean_and_a_fallback_is_named() {
    let reg = boss_area();
    run("two bosses, spiral", &reg, 30.0, || pocket(&reg, &params(30.0, 20.0)));
}

/// Reading on main: 3.7 s in release (27.6 s in debug), Offset rings -
/// "the HSM plan would post 135573 moves (over 120000); a trochoid its
/// opening reads 16.0% of D at its entry".
#[test]
#[ignore = "known-fail #5568 | adaptive2d | benchmark_5568::the_open_slot_gets_an_adaptive_spiral | the open slot (spiral) fell back "]
fn the_open_slot_gets_an_adaptive_spiral() {
    let reg = open_slot(0.0);
    let (fell, secs) = run("open slot, spiral", &reg, 30.0, || pocket(&reg, &params(30.0, 18.0)));
    // known-fail-assert
    assert!(fell == 0, "the open slot (spiral) fell back to Offset rings {fell} time(s)");
    assert!(cfg!(debug_assertions) || secs < LIMIT_S, "the open slot (spiral) planned for {secs:.1} s (over {LIMIT_S} s)");
}

/// Reading on main: 0.3 s in release, Offset rings - "the area is a channel
/// 36.4 mm wide and ~210 mm long ... too narrow and long to plan; a
/// trochoid the area is no single channel (2 loops about its medial line)".
#[test]
#[ignore = "known-fail #5568 | adaptive2d | benchmark_5568::the_two_bosses_get_an_adaptive_spiral | the two bosses (spiral) fell back "]
fn the_two_bosses_get_an_adaptive_spiral() {
    let reg = boss_area();
    let (fell, secs) = run("two bosses, spiral", &reg, 30.0, || pocket(&reg, &params(30.0, 20.0)));
    // known-fail-assert
    assert!(fell == 0, "the two bosses (spiral) fell back to Offset rings {fell} time(s)");
    assert!(cfg!(debug_assertions) || secs < LIMIT_S, "the two bosses (spiral) planned for {secs:.1} s (over {LIMIT_S} s)");
}

/// The trochoidal method plans the two bosses today (48 lanes, 79.0 deg
/// engagement, no fallback), but not in the issue's time. Reading on main:
/// 51.3 s in release (184 s in debug). The time is read in release, where
/// the gate runs this test.
#[test]
#[ignore = "known-fail #5568 | adaptive2d | benchmark_5568::the_two_bosses_get_adaptive_trochoids | the two bosses (trochoidal) planned for "]
fn the_two_bosses_get_adaptive_trochoids() {
    let reg = boss_area();
    let (fell, secs) = run("two bosses, trochoidal", &reg, 30.0, || adaptive_trochoidal(&reg, &params(30.0, 20.0)));
    assert!(fell == 0, "the two bosses (trochoidal) fell back to Offset rings {fell} time(s)");
    // known-fail-assert
    assert!(cfg!(debug_assertions) || secs < LIMIT_S, "the two bosses (trochoidal) planned for {secs:.1} s (over {LIMIT_S} s)");
}

/// The trochoidal method plans the open slot today: 32 lanes, 82.5 deg
/// engagement, no fallback. Reading on main: 11.1 s in release (42 s in
/// debug). The time is printed and not asserted: it is a little more
/// than half of the issue's limit, and a loaded runner can pass the limit.
#[test]
#[ignore = "heavy lane: 2D Adaptive (Trochoidal) on the open slot of #5568 (~42 s debug)"]
fn the_open_slot_gets_adaptive_trochoids() {
    let reg = open_slot(0.0);
    let (fell, _) = run("open slot, trochoidal", &reg, 30.0, || adaptive_trochoidal(&reg, &params(30.0, 18.0)));
    assert!(fell == 0, "the open slot (trochoidal) fell back to Offset rings {fell} time(s)");
}
