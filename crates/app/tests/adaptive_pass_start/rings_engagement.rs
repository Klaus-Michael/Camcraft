//! #3570 item 1: the engagement of the 2D Adaptive rings fallback under
//! Pass starts at Outside on `fig8.step` (the #3355 case of the parent
//! suite). The HSM plan has no room in the air there, so the Offset rings
//! cut the band from the stock edge in: the one ring set of #3744 walked
//! from the far edge, with the merge fills of #3788 at the waist. The
//! full-width meter of `offset_pass_start` (#3316, `flanks.rs`) reads
//! each planar feed of the level; a later change that makes a cut take
//! the full tool width with uncut stock on both flanks turns this red.
//! Provenance: our own regression of the review of PR #3402; no vendor
//! material consulted.

use super::area_support::*;
use super::flanks::full_width_points;
use super::{R8, adaptive_op, fig8_world, part_outline};
use camcraft_app::geo2d::{Loop, Point2, Region};
use camcraft_app::machining2d::{AdaptiveMethod, PassStart};

/// The material of the level: the stock box less the part's outline.
fn band(world: &World, name: &str, (lo, hi): (Point3, Point3)) -> Region {
    let pts = vec![Point2::new(lo.x, lo.y), Point2::new(hi.x, lo.y), Point2::new(hi.x, hi.y), Point2::new(lo.x, hi.y)];
    let stock = Region::new(vec![Loop::new(pts).expect("box")]).expect("stock");
    stock.difference(&part_outline(world, name)).expect("band")
}

/// #3570 item 1 pin: the Outside rings fallback starts in air and cuts
/// no move at the full tool width along the whole level (0 points on
/// origin/main at cb01e1b02; the rings fallback is still the path, said
/// by its note and its one StrategyFallback warning).
#[test]
#[ignore = "heavy lane: app heavy: adaptive_pass_start (#3570: one generation and the full-width meter, about 70 s in debug) - run with --release -- --ignored"]
fn fig8_outside_adaptive_rings_fallback_cuts_no_move_at_full_width() {
    let (world, _h, name, stock) = fig8_world();
    let (path, warnings) = adaptive_op(&world, &name, stock, PassStart::Outside, AdaptiveMethod::Spiral).expect("generates");
    let fell = "adaptive: Pass starts at Outside - the HSM plan cannot start a piece of the area in the air";
    assert!(path.notes.iter().any(|n| n.starts_with(fell)), "the rings fallback is the path under test: {:?}", path.notes);
    assert!(warnings.len() == 1 && warnings[0].contains("areas: 1, cause: Adaptive"), "one area fell back: {warnings:?}");
    let full = full_width_points(&path, &band(&world, &name, stock), R8);
    assert_eq!(full.len(), 0, "{} full-width cut point(s), the first at {:?}", full.len(), full.first());
}
