//! Tests of the straight plunge law of an NC program (#7967, `nc_plunge`).
//! Provenance: our own programs; the rim and thin-step cases are the probes of the
//! reviews of PR #7977.

use super::super::{simulate_and_check_rapids, StockRapidSection};
use super::*;
use crate::cl::{ArcMove, ArcPlane};
use crate::geometry::Point3;
use crate::stock_sim::SimOp;
use crate::tools::ToolGeom;

const FLUTE: f64 = 12.0;

/// The path through `points` as feeds (`true`) and rapids (`false`).
fn path(points: &[(bool, f64, f64)]) -> Vec<Move> {
    let mut at = Point3::new(-15.0, 0.0, 25.0);
    points
        .iter()
        .map(|&(feed, x, z)| {
            let to = Point3::new(x, 0.0, z);
            let m = if feed { Move::new(MoveKind::Feed, at, to, Some(300.0)) } else { Move::new(MoveKind::Rapid, at, to, None) };
            at = to;
            m
        })
        .collect()
}

fn run(moves: &[Move], center_cutting: bool) -> Vec<Warning> {
    run_at(moves, center_cutting, 0.02)
}

fn run_at(moves: &[Move], center_cutting: bool, tol: f64) -> Vec<Warning> {
    let geom = ToolGeom {
        radius: 2.0,
        nose_radius: 0.0,
        flute_len: FLUTE,
        shank_radius: 2.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    };
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let section = StockRapidSection {
        op: SimOp { moves, radius: 2.0, ball: false, cone: None, corner: None },
        cutter: Cutter::flat(&geom),
        plunge: Some(PlungeTool { center_cutting, flute: Some(FLUTE), center_only: false }),
        watch_spindle: false,
        continue_plunge: false,
    };
    let out = simulate_and_check_rapids(&mut dex, &[section], tol, 1e-6).expect("sim");
    out.into_iter().flat_map(|(_, w)| w).collect()
}

fn deep(w: &[Warning]) -> Option<(usize, f64)> {
    w.iter().find_map(|w| match w {
        Warning::PlungeTooDeep { at, mm, .. } => Some((*at, *mm)),
        _ => None,
    })
}

#[test]
fn a_plunge_past_the_flute_is_named_and_one_inside_it_is_clean() {
    let (at, mm) = deep(&run(&path(&[(false, 0.0, 25.0), (true, 0.0, 0.5)]), true)).expect("named");
    assert_eq!(at, 1);
    assert!((mm - 19.5).abs() < 1e-9, "{mm}");
    assert_eq!(run(&path(&[(false, 0.0, 25.0), (true, 0.0, 8.5)]), true), vec![]);
}

#[test]
fn pecks_and_split_feeds_do_not_hide_the_depth() {
    let split = path(&[(false, 0.0, 25.0), (true, 0.0, 10.0), (true, 0.0, 0.5)]);
    assert_eq!(deep(&run(&split, true)).map(|d| d.0), Some(2));
    let pecks = path(&[(false, 0.0, 25.0), (true, 0.0, 12.0), (false, 0.0, 25.0), (false, 0.0, 12.5), (true, 0.0, 4.0)]);
    assert_eq!(deep(&run(&pecks, true)).map(|d| d.0), Some(4));
}

#[test]
fn level_plunges_in_a_cut_slot_stay_clean_below_the_flute_depth() {
    // Five levels of 3 mm: the last plunge starts 12 mm and ends 15 mm deep.
    let mut points = vec![(false, -15.0, 25.0)];
    for k in 1..=5 {
        let z = 20.0 - 3.0 * f64::from(k);
        points.extend([(true, -5.0, z + 3.0), (true, -5.0, z), (true, 5.0, z), (true, -5.0, z)]);
    }
    assert_eq!(deep(&run(&path(&points), true)), None);
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_named_in_stock_only() {
    let plunge = path(&[(false, 0.0, 25.0), (true, 0.0, 17.0)]);
    assert_eq!(run(&plunge, false), vec![Warning::CenterCutPlunge { at: 1 }]);
    assert_eq!(run(&plunge, true), vec![]);
    // Outside the block, and a ramp down the open side of it.
    assert_eq!(run(&path(&[(true, -15.0, 5.0)]), false), vec![]);
    assert_eq!(run(&path(&[(true, -15.0, 19.0), (true, 9.0, 17.0), (false, 9.0, 25.0), (true, 9.0, 17.0)]), false), vec![]);
}

#[test]
fn an_arc_that_ends_above_its_start_is_no_plunge() {
    let mut m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, 19.0), Some(300.0));
    m.arc = Some(ArcMove { center: Point2::new(3.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(!PlungeChain::default().step(&m, 0.02));
    m.arc = None;
    assert!(PlungeChain::default().step(&m, 0.02));
}

#[test]
fn a_surface_that_no_number_reads_is_judged_from_the_start_of_the_move() {
    let m = Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 20.0), Point3::new(0.0, 0.0, 1.0), Some(300.0));
    let tool = PlungeTool { center_cutting: true, flute: Some(FLUTE), center_only: false };
    let faults: Vec<_> = PlungeChain::default().judge(&m, f64::NAN, &tool, 0.02).collect();
    assert_eq!(faults, vec![PlungeFault::DeeperThanFlute { depth_mm: 19.0, flute_mm: FLUTE }]);
}

#[test]
fn a_center_only_tool_passes_an_existing_hole_and_fails_solid_stock() {
    let geom = |r: f64| ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: FLUTE,
        shank_radius: r,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    };
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let drill = path(&[(false, 0.0, 25.0), (true, 0.0, 5.0), (false, 0.0, 25.0)]);
    let bore = path(&[(false, 0.0, 25.0), (true, 0.0, 6.0)]);
    let sections = [
        StockRapidSection {
            op: SimOp { moves: &drill, radius: 4.75, ball: false, cone: None, corner: None },
            cutter: Cutter::flat(&geom(4.75)),
            plunge: None,
            watch_spindle: false,
            continue_plunge: false,
        },
        StockRapidSection {
            op: SimOp { moves: &bore, radius: 5.0, ball: false, cone: None, corner: None },
            cutter: Cutter::flat(&geom(5.0)),
            plunge: Some(PlungeTool { center_cutting: false, flute: None, center_only: true }),
            watch_spindle: false,
            continue_plunge: false,
        },
    ];
    let out = simulate_and_check_rapids(&mut dex, &sections, 0.02, 1e-6).expect("sim");
    assert!(out.is_empty(), "{out:?}");

    let mut solid = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let out = simulate_and_check_rapids(&mut solid, &sections[1..], 0.02, 1e-6).expect("sim");
    assert_eq!(out, vec![(0, vec![Warning::CenterCutPlunge { at: 1 }])]);
}

/// A hole by a tool of radius `hole_r`, then the plunge of `tool` (radius 5) in it, on a
/// 0.625 mm grid: the rapid probe's disc ends 0.156 mm inside the tool radius.
fn in_hole(hole_r: f64, tool: PlungeTool) -> Vec<(usize, Vec<Warning>)> {
    let geom = |r: f64| ToolGeom {
        radius: r,
        nose_radius: 0.0,
        flute_len: FLUTE,
        shank_radius: r,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    };
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.625).expect("block");
    let hole = path(&[(false, 0.0, 25.0), (true, 0.0, 5.0), (false, 0.0, 25.0)]);
    let plunge = path(&[(false, 0.0, 25.0), (true, 0.0, 6.0)]);
    let sections = [
        StockRapidSection {
            op: SimOp { moves: &hole, radius: hole_r, ball: false, cone: None, corner: None },
            cutter: Cutter::flat(&geom(hole_r)),
            plunge: None,
            watch_spindle: false,
            continue_plunge: false,
        },
        StockRapidSection {
            op: SimOp { moves: &plunge, radius: 5.0, ball: false, cone: None, corner: None },
            cutter: Cutter::flat(&geom(5.0)),
            plunge: Some(tool),
            watch_spindle: false,
            continue_plunge: false,
        },
    ];
    simulate_and_check_rapids(&mut dex, &sections, 0.01, 1e-6).expect("sim")
}

#[test]
fn a_rim_thinner_than_the_probe_reads_is_not_judged_and_never_clean() {
    let tool = |center_cutting: bool, flute: f64| PlungeTool { center_cutting, flute: Some(flute), center_only: false };
    let unjudged = vec![(1, vec![Warning::PlungeNotJudged { at: 1 }])];
    // #7967 review: 9.7 and 9.8 mm holes, then a 10 mm tool with no edge at its centre.
    // (A 9.9 mm hole leaves no column of this grid in its 0.05 mm rim: the stock model
    // has no rim to read. The decision file states that limit.)
    for hole_r in [4.85, 4.9] {
        assert_eq!(in_hole(hole_r, tool(false, 30.0)), unjudged, "hole radius {hole_r}");
    }
    // A rim that the probe reads is a finding, as before.
    assert_eq!(in_hole(4.75, tool(false, 30.0)), vec![(1, vec![Warning::CenterCutPlunge { at: 1 }])]);
    // The depth from the rim top (14 mm) is past a 12 mm flute, and inside a 30 mm one:
    // a centre-cutting tool that can make the plunge in each case has a verdict.
    assert_eq!(in_hole(4.85, tool(true, FLUTE)), unjudged);
    assert_eq!(in_hole(4.85, tool(true, 30.0)), vec![]);
    // A wall that a tool of the same radius cut at the same place is not a rim.
    assert_eq!(in_hole(5.0, tool(false, FLUTE)), vec![]);
}

#[test]
fn feeds_thinner_than_the_tolerance_do_not_hide_the_hole() {
    // #7967 review: a 15 mm hole in steps of 0.005 mm, under the 0.02 mm tolerance.
    let mut points = vec![(false, 0.0, 25.0), (false, 0.0, 20.0)];
    points.extend((1..=3000).map(|k| (true, 0.0, 20.0 - 0.005 * f64::from(k))));
    let moves = path(&points);
    let warns = run(&moves, false);
    // The first feed that is more than the tolerance under the stock top: move 6, Z19.975.
    assert!(warns.contains(&Warning::CenterCutPlunge { at: 6 }), "{:?}", &warns[..warns.len().min(4)]);
    let (at, mm) = deep(&warns).expect("the depth past the flute is named");
    assert!((moves[at].to.z - (20.0 - mm)).abs() < 1e-9 && mm > FLUTE + 0.02 && mm < FLUTE + 0.03, "move {at}: {mm}");
    assert_eq!(warns.len(), 2, "each fault is named one time for the hole");
}

#[test]
fn a_split_plunge_across_same_setup_sections_stays_one_hole() {
    let geom = ToolGeom {
        radius: 2.0,
        nose_radius: 0.0,
        flute_len: FLUTE,
        shank_radius: 2.0,
        shank_len: 20.0,
        holder_radius: 10.0,
        holder_len: 30.0,
    };
    let tool = PlungeTool { center_cutting: true, flute: Some(FLUTE), center_only: false };
    let s1 = [
        Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 21.0), None),
        Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 21.0), Point3::new(0.0, 0.0, 10.0), Some(300.0)),
    ];
    let s2 = [Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 10.0), Point3::new(0.0, 0.0, 2.0), Some(300.0))];
    let section = |moves, continue_plunge| StockRapidSection {
        op: SimOp { moves, radius: 2.0, ball: false, cone: None, corner: None },
        cutter: Cutter::flat(&geom),
        plunge: Some(tool),
        watch_spindle: false,
        continue_plunge,
    };

    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let out = simulate_and_check_rapids(&mut dex, &[section(&s1[..], false), section(&s2[..], true)], 0.02, 1e-6).expect("sim");
    assert_eq!(out, vec![(1, vec![Warning::PlungeTooDeep { at: 0, mm: 18.0, limit_mm: FLUTE }])]);

    // A section change that resets the hole (tool/offset/origin/index change) starts a new hole.
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let out = simulate_and_check_rapids(&mut dex, &[section(&s1[..], false), section(&s2[..], false)], 0.02, 1e-6).expect("sim");
    assert!(out.is_empty(), "{out:?}");

    // The first section feeds only in air (Z25 to Z22): the stock of the hole is read
    // across the section change, down to Z2 (review of fda80ded5).
    let air = [Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 25.0), Point3::new(0.0, 0.0, 22.0), Some(300.0))];
    let cut = [Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 22.0), Point3::new(0.0, 0.0, 2.0), Some(300.0))];
    let mut dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 20.0, 0.25).expect("block");
    let out = simulate_and_check_rapids(&mut dex, &[section(&air[..], false), section(&cut[..], true)], 0.02, 1e-6).expect("sim");
    assert_eq!(out, vec![(1, vec![Warning::PlungeTooDeep { at: 0, mm: 18.0, limit_mm: FLUTE }])]);
}

#[test]
fn a_steep_feed_into_stock_by_a_tool_with_no_centre_edge_is_not_judged() {
    // Review of cfcf5aa03: G0 Z1 over the stock top, then a feed 11 mm down and 1 mm
    // sideways (5 degrees from vertical). It is no straight plunge and no ramp.
    let steep = path(&[(false, 0.0, 21.0), (true, 1.0, 10.0)]);
    assert!(PlungeChain::steep_feed(&steep[1], 0.02) && !PlungeChain::default().step(&steep[1], 0.02));
    assert_eq!(run(&steep, false), vec![Warning::PlungeNotJudged { at: 1 }]);
    // A centre-cutting tool can make it, and beside the block it takes no stock.
    assert_eq!(run(&steep, true), vec![]);
    assert_eq!(run(&path(&[(false, -15.0, 21.0), (true, -14.0, 10.0)]), false), vec![]);
    // A run of steep feeds is named one time, at its first feed into stock.
    let run_of = path(&[(false, 0.0, 21.0), (true, 0.2, 20.5), (true, 1.0, 15.0), (true, 2.0, 10.0)]);
    assert_eq!(run(&run_of, false), vec![Warning::PlungeNotJudged { at: 2 }]);
}

#[test]
fn a_ramp_under_the_limit_is_not_named_and_one_over_it_is() {
    let ramp = |down: f64| path(&[(false, -5.0, 20.5), (true, 5.0, 20.5 - down)]);
    // 10 mm of travel: 1 mm down is 5.7 degrees from level, 5.5 mm is 28.8, 6.1 mm is 31.4.
    for down in [1.0, 5.5] {
        assert!(!PlungeChain::steep_feed(&ramp(down)[1], 0.02), "{down}");
        assert_eq!(run(&ramp(down), false), vec![], "{down} mm down");
    }
    assert_eq!(run(&ramp(6.1), false), vec![Warning::PlungeNotJudged { at: 1 }]);
    assert!((STEEP - (90.0 - PlungeChain::RAMP_LIMIT_DEG).to_radians().tan()).abs() < 1e-12);
    // A helix turn that goes down steeply is an arc, never a steep feed.
    let mut arc = Move::new(MoveKind::Feed, Point3::new(1.0, 0.0, 21.0), Point3::new(1.0, 0.0, 10.0), Some(300.0));
    arc.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    assert!(!PlungeChain::steep_feed(&arc, 0.02));
}

#[test]
fn a_steep_feed_in_1000_tiny_steps_is_named_once() {
    // #8576: 1000 steps of (X +0.012, Z -0.009) = 9 mm down at ~37 deg from level.
    let mut points = vec![(false, 0.0, 20.0)];
    points.extend((1..=1000).map(|k| (true, 0.012 * f64::from(k), 20.0 - 0.009 * f64::from(k))));
    let moves = path(&points);
    let warns = run(&moves, false);
    assert_eq!(warns.len(), 1, "expected one PlungeNotJudged, got {warns:?}");
    assert!(matches!(warns[0], Warning::PlungeNotJudged { .. }), "{warns:?}");
    // A centre-cutting tool stays clean.
    assert_eq!(run(&moves, true), vec![]);
    // A straight plunge followed by a shallow ramp stays clean for the ramp.
    let plunge_then_ramp = path(&[(false, 0.0, 21.0), (true, 0.0, 11.0), (true, 10.0, 10.825)]);
    let warns_p = run(&plunge_then_ramp, false);
    assert!(!warns_p.iter().any(|w| matches!(w, Warning::PlungeNotJudged { .. })), "{warns_p:?}");
}

/// `n` feeds of (`dx`, `-dz`) from (`x`, `z`).
fn steps(x: f64, z: f64, dx: f64, dz: f64, n: u32) -> impl Iterator<Item = (bool, f64, f64)> {
    (1..=n).map(move |k| (true, x + dx * f64::from(k), z - dz * f64::from(k)))
}

#[test]
fn tiny_steep_steps_longer_than_the_tolerance_are_named_once() {
    // #8576 at its own tolerance, 0.01 mm: a step of 0.012 mm is not straight there.
    // The steps under it take the other branch of the caller.
    for (dx, dz) in [(0.012, 0.009), (0.008, 0.006), (0.004, 0.003), (0.002, 0.0015)] {
        let n = (9.0 / dz) as u32;
        let points: Vec<_> = [(false, -5.0, 20.0)].into_iter().chain(steps(-5.0, 20.0, dx, dz, n)).collect();
        let warns = run_at(&path(&points), false, 0.01);
        assert!(matches!(warns[..], [Warning::PlungeNotJudged { at }] if at < 20), "{dx}: {warns:?}");
        assert_eq!(run_at(&path(&points), true, 0.01), vec![], "{dx}: a centre-cutting tool");
    }
    // 26.6 degrees from level is a ramp, in small steps also.
    let ramp: Vec<_> = [(false, -5.0, 20.0)].into_iter().chain(steps(-5.0, 20.0, 0.012, 0.006, 800)).collect();
    assert_eq!(run_at(&path(&ramp), false, 0.01), vec![]);
}

#[test]
fn a_straight_plunge_after_tiny_steep_steps_keeps_its_verdict() {
    // Review of 56c7fd0a7: 125 steep steps in air, then 1000 steps straight into solid stock.
    let points: Vec<_> =
        [(false, -1.0, 21.5)].into_iter().chain(steps(-1.0, 21.5, 0.008, 0.008, 125)).chain(steps(0.0, 20.5, 0.0, 0.008, 1000)).collect();
    for tol in [0.01, 0.02] {
        let warns = run_at(&path(&points), false, tol);
        assert!(matches!(warns[..], [Warning::CenterCutPlunge { .. }]), "{tol}: {warns:?}");
    }
    // Past the 12 mm flute the depth is named too.
    let deeper: Vec<_> = points.iter().copied().chain(steps(0.0, 12.5, 0.0, 0.008, 600)).collect();
    assert!(deep(&run_at(&path(&deeper), false, 0.01)).is_some());
}

#[test]
fn tiny_steep_steps_in_a_slot_that_the_same_section_cut_are_clean() {
    // A slot 2 mm deep, then small steep steps from over the stock down to its floor.
    for (dx, dz) in [(0.012, 0.009), (0.008, 0.006)] {
        let n = (3.0 / dz) as u32;
        let slot = [(true, -15.0, 18.0), (true, 9.0, 18.0), (true, 9.0, 21.0), (true, -5.0, 21.0)];
        let points: Vec<_> = slot.into_iter().chain(steps(-5.0, 21.0, dx, dz, n)).collect();
        for tol in [0.01, 0.02] {
            assert_eq!(run_at(&path(&points), false, tol), vec![], "{dx} at {tol}");
        }
        // Below the floor the same steps take stock.
        let below: Vec<_> = slot.into_iter().chain(steps(-5.0, 21.0, dx, dz, n + 200)).collect();
        assert!(matches!(run_at(&path(&below), false, 0.01)[..], [Warning::PlungeNotJudged { .. }]), "{dx}");
    }
}
