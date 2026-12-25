//! #4095: the chain of the Deep cycle's deep-hole pecking group - one test for
//! each law of [`super::deep_peck`] - and the refusals by name.

use super::tests::drill_tool;
use super::*;
use crate::cl::{DeepPeck, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::tools::Tool;

const R: f64 = 0.0;
const FLOOR: f64 = -20.0;

fn hole(x: f64, floor_z: f64) -> Hole {
    Hole { xy: Point2::new(x, 5.0), radius: 3.0, entry_z: 0.0, floor_z, through: false, stepped: false }
}

fn dp() -> DeepPeck {
    DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 1.0,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

fn params<'a>(tool: &'a Tool, holes: &'a [Hole], peck: f64, deep: Option<DeepPeck>) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z: R + 5.0,
        r_z: R,
        hop_z: None,
        bottom_z: None,
        cycle: CycleChoice::Deep,
        peck,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes,
        deep,
    }
}

fn chain(peck: f64, deep: DeepPeck, floor: f64) -> Toolpath {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, floor)];
    drill(&params(&tool, &hs, peck, Some(deep))).expect("a usable chain")
}

fn plunges(t: &Toolpath) -> Vec<f64> {
    t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect()
}

/// The hops of the chip breaks: a rapid up that stops under R.
fn hops(t: &Toolpath) -> usize {
    t.moves.iter().filter(|m| m.kind == MoveKind::Rapid && m.to.z > m.from.z && m.to.z < R - 1e-9).count()
}

fn refused(p: &CycleParams) -> String {
    match drill(p) {
        Err(e) => format!("{e:?}"),
        Ok(_) => panic!("expected a refusal"),
    }
}

#[test]
fn the_first_peck_counts_from_the_deepened_start() {
    let t = chain(5.0, DeepPeck { start_depth: 3.0, preposition_feed: Some(40.0), ..dp() }, FLOOR);
    assert_eq!(plunges(&t), vec![-3.0, -8.0, -13.0, -18.0, -20.0], "the last peck is clipped to the bottom");
    let to_start = t.moves.iter().find(|m| m.kind == MoveKind::Plunge).expect("a move to the start");
    assert_eq!(to_start.feed, Some(40.0), "the pre-positioning feed");
    let next = t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).nth(1).expect("the first peck");
    assert_eq!(next.feed, Some(100.0), "every other plunge feeds at the plunge feed");
}

#[test]
fn without_a_deepened_start_the_first_peck_counts_from_r_and_the_feed_defaults() {
    let t = chain(5.0, dp(), FLOOR);
    assert_eq!(plunges(&t), vec![-5.0, -10.0, -15.0, -20.0]);
    let t = chain(5.0, DeepPeck { start_depth: 2.0, ..dp() }, FLOOR);
    assert_eq!(t.moves.iter().find(|m| m.kind == MoveKind::Plunge).and_then(|m| m.feed), Some(100.0), "no feed stated: the plunge feed");
}

#[test]
fn the_decrement_starts_at_the_second_peck_and_stops_at_the_minimum() {
    let t = chain(6.0, DeepPeck { decrement: 2.0, min_peck: 3.0, ..dp() }, FLOOR);
    assert_eq!(plunges(&t), vec![-6.0, -10.0, -13.0, -16.0, -19.0, -20.0]);
}

#[test]
fn with_no_decrement_every_peck_is_the_first_peck() {
    let t = chain(6.0, DeepPeck { min_peck: 4.0, ..dp() }, -24.0);
    assert_eq!(plunges(&t), vec![-6.0, -12.0, -18.0, -24.0]);
}

#[test]
fn the_advance_stop_re_enters_above_the_depth_already_cut() {
    let t = chain(5.0, dp(), FLOOR);
    let rapids: Vec<f64> = t.moves.iter().filter(|m| m.kind == MoveKind::Rapid).map(|m| m.to.z).collect();
    // R, then for each depth but the last: rapid to R, rapid down to depth + 1; then the lift to the hop plane.
    assert!(rapids.windows(3).any(|w| w == [R, -4.0, R] || w == [R, -4.0, -9.0]), "{rapids:?}");
    for depth in [-5.0, -10.0, -15.0] {
        assert!(rapids.contains(&(depth + 1.0)), "the re-entry stops 1 above {depth}: {rapids:?}");
    }
    assert!(plunges(&t).iter().all(|z| *z >= FLOOR), "nothing cuts below the bottom");
}

#[test]
fn chip_breaks_stop_once_the_break_depth_reaches_the_peck_and_restart_in_each_peck() {
    let deep = DeepPeck { decrement: 3.0, min_peck: 2.0, chip_break_depth: 3.0, chip_break_retract: 0.5, ..dp() };
    let t = chain(8.0, deep, -40.0);
    let p = plunges(&t);
    // Pecks 8, 5, 2, 2 ...: breaks at -3, -6 (then -8), at -11 (then -13), none in the peck of 2.
    assert_eq!(p[..7], [-3.0, -6.0, -8.0, -11.0, -13.0, -15.0, -17.0], "{p:?}");
    let upto = t.moves.iter().position(|m| m.kind == MoveKind::Plunge && m.to.z == -15.0).expect("the peck to -15");
    let before = Toolpath::new(t.moves[..=upto].to_vec());
    assert_eq!(hops(&before), 3, "three hops, none in a peck that the break depth does not fit");
}

#[test]
fn a_chip_break_that_would_sit_on_the_bottom_of_its_peck_is_not_made() {
    let t = chain(6.0, DeepPeck { chip_break_depth: 3.0, chip_break_retract: 0.5, ..dp() }, -12.0);
    // Pecks of 6 with a break at 3 deep: one hop in each, none at the bottom of the peck.
    assert_eq!(plunges(&t), vec![-3.0, -6.0, -9.0, -12.0]);
    assert_eq!(hops(&t), 2);
}

#[test]
fn the_cycle_record_keeps_the_numbers_and_the_group_starts_on_a_cut() {
    let deep = DeepPeck { start_depth: 3.0, ..dp() };
    let t = chain(5.0, deep, FLOOR);
    let c = &t.cycles[0];
    assert_eq!((c.kind, c.deep, c.peck, c.bottom_z), (crate::cl::CycleKind::Deep, Some(deep), 5.0, FLOOR));
    assert_ne!(t.moves[c.first_move].kind, MoveKind::Rapid);
    let low = t.moves[c.first_move..].iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert_eq!(low, FLOOR);
}

#[test]
fn a_deep_cycle_without_the_group_is_the_chain_it_was() {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, FLOOR)];
    let t = drill(&params(&tool, &hs, 5.0, None)).expect("a plain deep cycle");
    assert_eq!(t.cycles[0].deep, None);
    assert_eq!(plunges(&t), vec![-5.0, -10.0, -15.0, -20.0]);
}

#[test]
fn values_that_make_no_chain_are_refused_by_name() {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, FLOOR)];
    let bad = |d: DeepPeck, peck: f64| refused(&params(&tool, &hs, peck, Some(d)));
    assert!(bad(DeepPeck { advance_stop: 0.0, ..dp() }, 5.0).contains("advance stop"), "zero advance stop");
    assert!(bad(DeepPeck { advance_stop: 5.0, ..dp() }, 5.0).contains("advance stop"), "advance stop as long as the peck");
    assert!(bad(DeepPeck { decrement: 1.0, ..dp() }, 5.0).contains("minimum peck"));
    assert!(bad(DeepPeck { min_peck: 6.0, ..dp() }, 5.0).contains("minimum peck"));
    assert!(bad(DeepPeck { chip_break_depth: 2.0, ..dp() }, 5.0).contains("chip-break retract"));
    assert!(bad(DeepPeck { chip_break_depth: 5.0, chip_break_retract: 1.0, ..dp() }, 5.0).contains("chip-break depth"));
    assert!(bad(DeepPeck { start_depth: -1.0, ..dp() }, 5.0).contains("deepened start"));
    assert!(bad(DeepPeck { preposition_feed: Some(0.0), ..dp() }, 5.0).contains("pre-positioning feed"));
    assert!(bad(DeepPeck { decrement: f64::NAN, ..dp() }, 5.0).contains("finite"));
    assert!(bad(dp(), 0.0).contains("Peck depth"), "an Auto peck is no peck for the group");
}

#[test]
fn the_group_belongs_to_the_deep_cycle_and_cannot_dwell() {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, FLOOR)];
    let mut p = params(&tool, &hs, 5.0, Some(dp()));
    p.cycle = CycleChoice::Peck;
    assert!(refused(&p).contains("needs cycle Deep"));
    let mut p = params(&tool, &hs, 5.0, Some(dp()));
    p.dwell = 0.5;
    assert!(refused(&p).contains("cannot dwell"));
}

#[test]
fn a_deepened_start_below_one_holes_bottom_names_that_hole() {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, FLOOR), hole(30.0, -2.0)];
    let e = refused(&params(&tool, &hs, 5.0, Some(DeepPeck { start_depth: 4.0, ..dp() })));
    assert!(e.contains("hole 2") && e.contains("deepened start"), "{e}");
}

#[test]
fn every_length_of_the_group_has_a_floor_at_the_posted_resolution() {
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, FLOOR)];
    let bad = |d: DeepPeck, peck: f64| refused(&params(&tool, &hs, peck, Some(d)));
    let tiny = 0.0005;
    let cases = [
        (DeepPeck { decrement: tiny, min_peck: 1.0, ..dp() }, 5.0, "decrement per peck"),
        (DeepPeck { min_peck: tiny, ..dp() }, 5.0, "minimum peck"),
        (DeepPeck { chip_break_depth: tiny, chip_break_retract: 0.0002, ..dp() }, 5.0, "chip-break depth"),
        (DeepPeck { chip_break_depth: 2.0, chip_break_retract: 0.0002, ..dp() }, 5.0, "chip-break retract"),
        (DeepPeck { advance_stop: tiny, ..dp() }, 5.0, "advance stop"),
        (DeepPeck { start_depth: tiny, ..dp() }, 5.0, "deepened start"),
        (dp(), tiny, "peck depth"),
    ];
    for (d, peck, name) in cases {
        let e = bad(d, peck);
        assert!(e.contains(name) && e.contains("posted resolution"), "{name}: {e}");
    }
    // At the floor the same values make a chain.
    let t = chain(5.0, DeepPeck { advance_stop: 0.001, ..dp() }, FLOOR);
    assert_eq!(plunges(&t).last(), Some(&FLOOR));
}

#[test]
fn a_chain_of_millions_of_moves_from_tiny_values_is_refused_by_name_with_the_numbers() {
    // Peck 0.05, chip-break depth 0.002, retract at the floor 0.001, hole 50 deep: about 100 000 moves for one hole.
    let tool = drill_tool(6.0);
    let hs = [hole(10.0, -50.0)];
    let deep = DeepPeck { chip_break_depth: 0.002, chip_break_retract: 0.001, advance_stop: 0.01, ..dp() };
    let e = refused(&params(&tool, &hs, 0.05, Some(deep)));
    assert!(e.contains("more than 8192 moves") && e.contains("so far"), "{e}");
    // A chain under the cap is kept: 20 mm in pecks of 1 with breaks of 0.1 is about 400 moves.
    let t = chain(1.0, DeepPeck { chip_break_depth: 0.1, chip_break_retract: 0.05, advance_stop: 0.2, ..dp() }, FLOOR);
    assert!(t.moves.len() > 300 && t.moves.len() < 8192, "{}", t.moves.len());
}

#[test]
fn many_holes_of_modest_chains_pass_the_operation_cap_only_while_the_total_is_under_it() {
    let tool = drill_tool(6.0);
    let deep = DeepPeck { chip_break_depth: 0.01, chip_break_retract: 0.005, advance_stop: 0.2, ..dp() };
    let holes = |n: usize| (0..n).map(|i| hole(10.0 + 10.0 * i as f64, FLOOR)).collect::<Vec<_>>();
    // About 4 000 moves for each hole: five holes are fine, thirty are not.
    let hs = holes(5);
    let t = drill(&params(&tool, &hs, 1.0, Some(deep))).expect("five holes");
    assert!(t.moves.len() > 15_000 && t.moves.len() < 100_000, "{}", t.moves.len());
    let hs = holes(30);
    let e = refused(&params(&tool, &hs, 1.0, Some(deep)));
    assert!(e.contains("operation has more than 100000 moves") && e.contains("so far"), "{e}");
}
