//! Issue #5568: 3D Pocket (Adaptive) on the two benchmark parts of a shop
//! user - an open-ended slot and two bosses (tool 6 mm, stepdown 4), the
//! whole model with the stock's open sides. The issue wants an adaptive
//! plan on each level with no Offset-rings fallback, in under 20 s. Today
//! each part falls back: both tests start red and carry the known-fail
//! marker. Each test first holds what must never move: the part is cut,
//! the path verifies clean against the part solid, and a fallback is said
//! with its level and its reason.
//!
//! Gate map: covers camcraft_motion::machining3d (hsm, ladder, open_side),
//! camcraft_motion::machining2d (adaptive, pocket_hsm).
//! Provenance: our own regression of the issue's two parts; no vendor
//! material consulted.

#[path = "../common/bench_5568.rs"]
mod bench;

use bench::{D, boss_part, slot_part, stock};
use camcraft_motion::cl::Toolpath;
use camcraft_motion::geo2d::Region;
use camcraft_motion::geometry::Triangle;
use camcraft_motion::load::DEFAULT_OPTIMAL_LOAD;
use camcraft_motion::machining2d::{PocketStrategy, rings_fallbacks};
use camcraft_motion::machining3d::{Entry3D, OpenStock, Pocket3DParams, open_sides, pocket3d_open_prev, stock_band};
use camcraft_motion::verify::{Mode, ToolGeom, VerifyContext, Warning, verify};

/// The issue's time limit for one generation (s), read in release only.
const LIMIT_S: f64 = 20.0;

fn params(top_z: f64, bottom_z: f64) -> Pocket3DParams {
    Pocket3DParams {
        pass_start: Default::default(),
        links: camcraft_motion::links::Links::ROUGH3D,
        tool_diameter: D,
        stepover: 1.2,
        stock_to_leave: 0.0,
        clearance_z: top_z + 25.0,
        top_z,
        bottom_z,
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: Some(top_z + 10.0),
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        optimal_load: DEFAULT_OPTIMAL_LOAD,
    }
}

/// The whole-model footprint as the operation builds it: the stock
/// outline grown by the Adaptive band, so the tool may start in the air.
fn footprint() -> Region {
    let Ok(f) = open_sides(&stock(), D * 0.5, &Region::empty(), Some(&stock()), stock_band(D * 0.5, true)) else { panic!("open sides") };
    f
}

fn warnings(facets: &[Triangle], region: &Region, path: &Toolpath, top_z: f64) -> Vec<Warning> {
    let tool = ToolGeom { radius: D * 0.5, nose_radius: 0.0, flute_len: 30.0, shank_radius: D * 0.5, shank_len: 40.0, holder_radius: 20.0, holder_len: 60.0 };
    let cx = VerifyContext {
        region,
        stock: None,
        model: Some(facets),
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
/// finite and verifies clean against the part solid, and each Offset-rings
/// fallback is said with its level and the HSM plan's reason. Prints the
/// reading; returns the fallback count and the time.
fn run(name: &str, facets: &[Triangle], top_z: f64, bottom_z: f64) -> (usize, f64) {
    let fp = footprint();
    // The block is a prism: its outline is also its hull (#5445).
    let block = stock();
    let t0 = std::time::Instant::now();
    let r = pocket3d_open_prev(facets, &fp, Some(OpenStock::prism(&block)), &params(top_z, bottom_z), None);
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
    let warns = warnings(facets, &fp, &path, top_z);
    assert!(warns.is_empty(), "{name} verifies clean: {warns:?}");
    let named = path.notes.iter().filter(|n| n.contains("Offset rings cut the level at Z ") && n.contains("adaptive: the HSM plan ")).count();
    assert_eq!(named, fell, "{name}: each fallback is said with its level and reason: {:?}", path.notes);
    (fell, secs)
}

/// Reading on main: 17.5 s in release (94.5 s in debug), Offset rings on
/// the 3 levels - "ran
/// past its planning budget after 84 revolutions ... ~600.5 k outline
/// vertices processed (limit 600 k) and ~14.1 k tool radii of path".
#[test]
#[ignore = "known-fail #5568 | machining3d | benchmark_5568::the_open_slot_gets_adaptive_levels | the open slot (3D Pocket) fell back "]
fn the_open_slot_gets_adaptive_levels() {
    let (fell, secs) = run("open slot, 3D Pocket adaptive", &slot_part(), 30.0, 18.0);
    // known-fail-assert
    assert!(fell == 0, "the open slot (3D Pocket) fell back to Offset rings on {fell} level(s)");
    assert!(cfg!(debug_assertions) || secs < LIMIT_S, "the open slot (3D Pocket) planned for {secs:.1} s (over {LIMIT_S} s)");
}

/// Reading on main: 9.8 s in release (95.9 s in debug), the top level cut
/// from the air, then
/// Offset rings on the 3 levels round the bosses - "cut from the air
/// would cut 100.0% of D at (70.43, 39.51), over the 14.6% optimal load".
#[test]
#[ignore = "known-fail #5568 | machining3d | benchmark_5568::the_two_bosses_get_adaptive_levels | the two bosses (3D Pocket) fell back "]
fn the_two_bosses_get_adaptive_levels() {
    let (fell, secs) = run("two bosses, 3D Pocket adaptive", &boss_part(), 31.0, 20.0);
    // known-fail-assert
    assert!(fell == 0, "the two bosses (3D Pocket) fell back to Offset rings on {fell} level(s)");
    assert!(cfg!(debug_assertions) || secs < LIMIT_S, "the two bosses (3D Pocket) planned for {secs:.1} s (over {LIMIT_S} s)");
}
