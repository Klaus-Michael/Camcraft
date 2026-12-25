//! #7966, review of #7979: a watched feed that cuts less than the grid shows is named,
//! and the watched feeds of a program share one station budget.
//! Provenance: our own synthetic moves on a 40 mm block. No vendor material.

use super::super::{RapidStockOut, StockRapidSection, simulate_stock_and_spindle};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{Dexel, SimOp};
use crate::tools::ToolGeom;
use camcraft_tools::taper::TaperTip;
use camcraft_tools::tools::{Tool, ToolKind};
use camcraft_tools::undercut;
use crate::verify::probe::Cutter;

const R: f64 = 2.0;

fn run(moves: &[Move]) -> RapidStockOut {
    let geom = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 };
    // The block is X-20..20, Y-20..20, top Z20, in 0.25 mm columns.
    let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
    run_on(&mut dex, moves, Cutter::flat(&geom))
}

fn run_on(dex: &mut Dexel, moves: &[Move], cutter: Cutter) -> RapidStockOut {
    let op = SimOp { moves, radius: R, ball: false, cone: None, corner: None };
    let section = StockRapidSection { op, cutter, plunge: None, watch_spindle: true, continue_plunge: false };
    simulate_stock_and_spindle(dex, &[section], 0.02, 1e-6).expect("sim")
}

/// A feed along Y at Z10 with the tool centre at `x`.
fn side_feed(x: f64, forward: bool) -> Move {
    let (a, b) = if forward { (-25.0, 25.0) } else { (25.0, -25.0) };
    Move::new(MoveKind::Feed, Point3::new(x, a, 10.0), Point3::new(x, b, 10.0), Some(300.0))
}

#[test]
fn a_side_cut_thinner_than_the_grid_is_named_and_is_not_a_hit() {
    // 0.05 mm of the 4 mm tool in the block: no column centre is inside the footprint.
    let out = run(&[side_feed(20.0 + R - 0.05, true)]);
    assert!(out.spindle_hits.is_empty(), "{:?}", out.spindle_hits);
    assert_eq!(out.spindle_near, vec![(0, 0)]);
}

#[test]
fn a_one_millimetre_side_cut_is_a_hit() {
    let out = run(&[side_feed(20.0 + R - 1.0, true)]);
    assert_eq!(out.spindle_hits, vec![(0, 0)]);
    assert!(out.spindle_near.is_empty() && out.spindle_spent.is_none());
}

#[test]
fn a_feed_clear_of_the_block_is_neither_a_hit_nor_named() {
    // 1 mm clear of the wall: more than the 1.5 cells of the widened probe.
    let out = run(&[side_feed(20.0 + R + 1.0, true)]);
    assert!(out.spindle_hits.is_empty() && out.spindle_near.is_empty() && out.spindle_unjudged.is_empty());
    assert!(out.spindle_spent.is_none());
}

#[test]
fn the_watched_feeds_of_a_program_share_one_station_budget() {
    // Each feed runs the length of the wall, a touch away: it spends some hundred stations.
    let moves: Vec<Move> = (0..80).map(|k| side_feed(20.0 + R, k % 2 == 0)).collect();
    let out = run(&moves);
    let (_, first) = out.spindle_spent.expect("the budget of the program is spent");
    assert!(first > 0 && first < moves.len(), "{first}");
    // Each move before it is judged, and no move from it on.
    assert!(out.spindle_hits.is_empty());
    assert!(out.spindle_near.iter().all(|&(_, i)| i < first), "{:?}", out.spindle_near);
    assert!(out.spindle_near.len() >= first - 1, "{:?} before {first}", out.spindle_near);
}

/// #3370: the widened probe is a flat cutter also when the tool has an
/// outline. A d4 taper with a d1 flat tip plunges 3 mm beside a 0.5 mm
/// square pin. It is 1.304 mm in radius at the pin's top and cuts 0.05 mm
/// of it. Each column of the pin stands past that radius and inside the
/// nominal one, where the outline is already over the top.
#[test]
fn a_thin_cut_of_a_shaped_taper_beside_a_pin_is_named() {
    let t = Tool { tip_form: TaperTip::Flat, tip_diameter: 1.0, ..undercut::cutter(ToolKind::Taper, 2.0 * R, 10.0, 2.0 * R, 30.0, 30.0) };
    let c = Cutter::of(&t);
    assert!(c.outline.is_some(), "the cutter reads the outline");
    let x = 20.0 - (0.5 + 3.0 * 15f64.to_radians().tan()) + 0.05;
    let mut pin = Dexel::block(20.0, -0.25, 20.5, 0.25, 20.0, 0.25).expect("pin");
    let out = run_on(&mut pin, &[Move::new(MoveKind::Plunge, Point3::new(x, 0.0, 25.0), Point3::new(x, 0.0, 17.0), Some(300.0))], c);
    assert!(out.spindle_hits.is_empty(), "{:?}", out.spindle_hits);
    assert_eq!(out.spindle_near, vec![(0, 0)]);
}

#[test]
fn a_stopped_spindle_plunge_that_the_tool_cannot_make_has_both_findings() {
    use super::super::PlungeTool;
    use crate::verify::Warning;
    let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
    let geom = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 12.0, shank_radius: R, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 };
    let moves = [
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 21.0), None),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 21.0), Point3::new(0.0, 0.0, 2.0), Some(300.0)),
    ];
    let op = SimOp { moves: &moves, radius: R, ball: false, cone: None, corner: None };
    let section = StockRapidSection {
        op,
        cutter: Cutter::flat(&geom),
        plunge: Some(PlungeTool { center_cutting: false, flute: Some(12.0), center_only: false }),
        watch_spindle: true,
        continue_plunge: false,
    };
    let out = simulate_stock_and_spindle(&mut dex, &[section], 0.02, 1e-6).expect("sim");
    assert_eq!(out.spindle_hits, vec![(0, 1)]);
    assert_eq!(
        out.warnings,
        vec![(0, vec![Warning::CenterCutPlunge { at: 1 }, Warning::PlungeTooDeep { at: 1, mm: 18.0, limit_mm: 12.0 }])]
    );
}
