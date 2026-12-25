//! #3482: the rigid tap that breaks the chip. The chain cuts one peck,
//! backs out to the R plane at the tap feed and cuts on; the cycle record
//! is a `Tap` that carries the peck. The plain tap keeps its chain.
//!
//! Provenance: the peck rigid tapping cycle of the Fanuc operator's
//! manual (B-64604EN-2, rigid tapping), read for behaviour only; the
//! laws are our own.

use super::tests::{drill_tool, hole, params};
use super::*;
use crate::cl::{CycleKind, MoveKind};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

/// An M6 x 1 tap at 500 rpm: the tap feed is 500 mm/min.
fn tap() -> Tool {
    Tool { kind: ToolKind::Tap, pitch: 1.0, rpm: 500.0, ..drill_tool(6.0) }
}

/// R at 10, the floor at `floor`, a chip-break tap with `peck`.
fn chip_break<'a>(tool: &'a Tool, holes: &'a [Hole], peck: f64) -> CycleParams<'a> {
    CycleParams { cycle: CycleChoice::ChipBreakTap, peck, ..params(tool, holes) }
}

fn refusal(r: Result<crate::cl::Toolpath, GenError>) -> String {
    match r {
        Err(e) => e.to_string(),
        Ok(_) => panic!("expected a refusal, got a path"),
    }
}

#[test]
fn a_chip_break_tap_pecks_down_and_backs_out_to_r_at_the_tap_feed() {
    let tool = tap();
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 0.0, false)];
    let t = drill(&chip_break(&tool, &hs, 4.0)).unwrap();
    assert_eq!(t.cycles.len(), 1);
    let c = &t.cycles[0];
    assert_eq!(c.kind, CycleKind::Tap, "the post reads a rigid tap");
    assert_eq!(c.peck, 4.0, "the record carries the stated peck");
    assert_eq!(c.dwell, 0.0);
    assert!((c.bottom_z - 0.0).abs() < 1e-9);
    let group: Vec<&crate::cl::Move> = t.moves[c.first_move..].iter().take_while(|m| m.kind == MoveKind::Feed).collect();
    let zs: Vec<f64> = group.iter().map(|m| m.to.z).collect();
    assert_eq!(zs, [6.0, 10.0, 2.0, 10.0, 0.0, 10.0], "three pecks, each backed out to R");
    assert!(group.iter().all(|m| m.feed == Some(500.0)), "pitch x rpm in the two directions");
    assert!(group.iter().all(|m| m.to.x == 10.0 && m.to.y == 10.0), "the chain stays on the hole's axis");
    // No rapid touches the thread: the first rapid after the group starts at R.
    let after = &t.moves[c.first_move + group.len()..];
    assert!(after.iter().all(|m| m.kind == MoveKind::Rapid && m.to.z >= 10.0 - 1e-9), "{after:?}");
    assert!(t.is_chained() && t.all_finite());
}

#[test]
fn a_peck_deeper_than_the_hole_is_one_cut_and_the_record_keeps_the_peck() {
    let tool = tap();
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 8.0, false)];
    let t = drill(&chip_break(&tool, &hs, 5.0)).unwrap();
    let c = &t.cycles[0];
    let zs: Vec<f64> = t.moves[c.first_move..].iter().take_while(|m| m.kind == MoveKind::Feed).map(|m| m.to.z).collect();
    assert_eq!(zs, [8.0, 10.0]);
    assert_eq!(c.peck, 5.0);
}

#[test]
fn the_plain_tap_and_auto_keep_their_chain_and_carry_no_peck() {
    let tool = tap();
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 0.0, false)];
    for cycle in [CycleChoice::Tap, CycleChoice::Auto, CycleChoice::FloatingTap] {
        // A peck left in the field from an earlier cycle does not reach a tap.
        let t = drill(&CycleParams { cycle, peck: 4.0, ..params(&tool, &hs) }).unwrap();
        let c = &t.cycles[0];
        assert_eq!(c.peck, 0.0, "{cycle:?}");
        let n = t.moves[c.first_move..].iter().take_while(|m| m.kind == MoveKind::Feed).count();
        assert_eq!(n, 2, "{cycle:?}: down and out");
    }
}

#[test]
fn a_chip_break_tap_without_a_stated_peck_is_refused_by_name() {
    let tool = tap();
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 0.0, false)];
    for peck in [0.0, -1.0] {
        let m = refusal(drill(&chip_break(&tool, &hs, peck)));
        assert!(m.contains("chip-break tap at (10, 10)") && m.contains("state the peck depth"), "{m}");
    }
}

#[test]
fn a_peck_that_needs_too_many_pecks_is_refused_by_name() {
    let tool = tap();
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 0.0, false)];
    let m = refusal(drill(&chip_break(&tool, &hs, 0.002)));
    assert!(m.contains("needs more than 4096 pecks"), "{m}");
    // 10 mm at 0.0025 is 4000 pecks: inside the budget.
    assert!(drill(&chip_break(&tool, &hs, 0.0025)).is_ok());
}

#[test]
fn a_chip_break_tap_needs_the_tap_feed_as_each_tap_does() {
    let tool = Tool { pitch: 0.0, ..tap() };
    let hs = [hole((10.0, 10.0), 2.5, 10.0, 0.0, false)];
    let m = refusal(drill(&chip_break(&tool, &hs, 4.0)));
    assert!(m.contains("positive pitch x rpm feed"), "{m}");
}

#[test]
fn a_chip_break_tap_is_a_tap_for_the_through_tip_run() {
    // A tap has no point cone: the run past a through floor is the stated
    // break-through only, as for the plain tap.
    let tool = tap();
    let plain = through_tip_run(&tool, CycleChoice::Tap, 1.0, BreakThroughFrom::FullDiameter).unwrap();
    let pecked = through_tip_run(&tool, CycleChoice::ChipBreakTap, 1.0, BreakThroughFrom::FullDiameter).unwrap();
    assert_eq!(pecked, plain);
    // A drill tool under the same choice: still no cone (the cycle decides).
    let d = drill_tool(6.0);
    assert_eq!(through_tip_run(&d, CycleChoice::ChipBreakTap, 1.0, BreakThroughFrom::FullDiameter).unwrap(), 1.0);
}
