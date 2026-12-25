//! The Trace's start and exit picks (#3325, design #1448): the loop
//! nearest the start pick is cut first from where the pick meets it, the
//! loop nearest the exit pick is cut last and stops where the pick meets
//! it, a pick the trace cannot hold is refused by name, and a trace
//! without a pick is the earlier trace to the move.
//! Provenance: our own fixtures (two rectangles); no vendor material.
//! Gate map: covers camcraft_motion::machining2d (trace_picks, slots).
//!
//! The hand-trace law: a pick shifts a closed loop's points round (with
//! the pick's foot as one more point on its own segment) and changes the
//! loop order. Every loop is cut whole and in the same sense, so the cut
//! is the cut of the unpicked trace.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{TraceParams, trace, trace_picked};
use camcraft_motion::path_picks::{PathPick, PathPicks};

/// How far a pick may sit from the line in this file (mm): 1.5 x a 6 mm tool.
const REACH: f64 = 9.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

/// The big loop alone: 40 x 30 about the origin.
fn one() -> Region {
    Region::new(vec![rect(-20.0, -15.0, 20.0, 15.0)]).unwrap()
}

/// The big loop and a 10 x 10 loop 10 mm to its right.
fn two() -> Region {
    Region::new(vec![rect(-20.0, -15.0, 20.0, 15.0), rect(30.0, -5.0, 40.0, 5.0)]).unwrap()
}

/// Two levels, z -2 and z -4.
fn params(climb: bool) -> TraceParams {
    TraceParams {
        clearance_z: 20.0,
        retract_z: Some(5.0),
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 150.0,
        climb,
        stock_top: None,
    }
}

fn picks(start: Option<(f64, f64)>, exit: Option<(f64, f64)>) -> PathPicks {
    let one = |p: Option<(f64, f64)>| p.map(|(x, y)| PathPick::xy(Point2::new(x, y))).into_iter().collect();
    PathPicks { start: one(start), exit: one(exit), tabs: Vec::new() }
}

fn picked(reg: &Region, climb: bool, k: &PathPicks) -> Result<Toolpath, String> {
    trace_picked(reg, &params(climb), k, REACH).map_err(|e| e.to_string())
}

/// Where the cutter first goes down and where its last feed stops (XY).
fn entry_and_exit(path: &Toolpath) -> ((f64, f64), (f64, f64)) {
    let first = path.moves.iter().find(|m| m.kind != MoveKind::Rapid).expect("a first descent");
    let last = path.moves.iter().rev().find(|m| m.kind == MoveKind::Feed).expect("a last feed");
    ((first.to.x, first.to.y), (last.to.x, last.to.y))
}

fn at(p: (f64, f64), x: f64, y: f64) -> bool {
    (p.0 - x).abs() < 1e-9 && (p.1 - y).abs() < 1e-9
}

type Seg = ([f64; 3], [f64; 3]);

/// The level cuts: every feed that stays at one Z.
fn cuts(t: &Toolpath) -> Vec<Seg> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-12)
        .map(|m| ([m.from.x, m.from.y, m.from.z], [m.to.x, m.to.y, m.to.z]))
        .collect()
}

/// Every level cut of `got`, sampled each 0.25 mm, lies on a level cut
/// of `auto`, and the other way round; and the loops keep their sense
/// (the sum of the signed areas the cuts enclose is the same).
fn same_cut(auto: &Toolpath, got: &Toolpath) {
    let off = |c: [f64; 3], segs: &[Seg]| {
        segs.iter()
            .map(|(a, b)| {
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                let t = if l2 > 0.0 { (((c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1] + (c[2] - a[2]) * d[2]) / l2).clamp(0.0, 1.0) } else { 0.0 };
                (0..3).map(|i| (c[i] - a[i] - d[i] * t).powi(2)).sum::<f64>().sqrt()
            })
            .fold(f64::INFINITY, f64::min)
    };
    for (from, to) in [(got, auto), (auto, got)] {
        let segs = cuts(to);
        assert!(!segs.is_empty(), "the trace has level cuts");
        for (a, b) in cuts(from) {
            let len = (0..3).map(|i| (b[i] - a[i]).powi(2)).sum::<f64>().sqrt();
            let n = ((len / 0.25).ceil() as usize).max(1);
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let c = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
                assert!(off(c, &segs) < 1e-9, "a cut leaves the unpicked trace at {c:?}");
            }
        }
    }
    let swept = |t: &Toolpath| cuts(t).iter().map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>();
    assert!((swept(auto) - swept(got)).abs() < 1e-6, "the loops keep their sense: {} / {}", swept(auto), swept(got));
}

#[test]
fn no_pick_is_the_earlier_trace() {
    for reg in [one(), two()] {
        for climb in [true, false] {
            let plain = trace(&reg, &params(climb)).expect("plain");
            let same = trace_picked(&reg, &params(climb), &PathPicks::default(), REACH).expect("no pick");
            assert_eq!(plain, same, "no pick is `trace` itself");
            // A pick on the point the trace already starts at changes no move.
            let (e0, _) = entry_and_exit(&plain);
            let seated = picked(&reg, climb, &picks(Some(e0), None)).expect("a pick on the automatic start");
            assert_eq!(plain.moves, seated.moves, "a pick at the automatic start is the earlier trace");
        }
    }
}

#[test]
fn the_entry_is_where_the_start_pick_meets_its_loop() {
    for climb in [true, false] {
        let plain = trace(&two(), &params(climb)).expect("plain");
        let (e0, _) = entry_and_exit(&plain);
        // Beside the big loop's right side: the foot is (20, 3), on a segment.
        let got = picked(&two(), climb, &picks(Some((20.5, 3.0)), None)).expect("a start pick beside the big loop");
        let (entry, _) = entry_and_exit(&got);
        assert!(at(entry, 20.0, 3.0), "climb {climb}: the entry is the pick's foot: {entry:?}");
        same_cut(&plain, &got);
        // Every descent of the first loop is at the foot: each level starts
        // there. The first move is the approach, not a descent of the cut.
        let first_loop_down: Vec<_> = got
            .moves
            .iter()
            .skip(1)
            .filter(|m| m.to.z < m.from.z - 1e-12 && m.to.x < 25.0)
            .map(|m| (m.to.x, m.to.y))
            .collect();
        assert!(first_loop_down.len() >= 2, "two levels go down on the big loop: {first_loop_down:?}");
        assert!(first_loop_down.iter().all(|p| at(*p, 20.0, 3.0)), "climb {climb}: {first_loop_down:?}");

        // Beside the small loop: it is cut first, and the big loop keeps its own start.
        let got = picked(&two(), climb, &picks(Some((35.0, 5.4)), None)).expect("a start pick beside the small loop");
        let (entry, exit) = entry_and_exit(&got);
        assert!(at(entry, 35.0, 5.0), "climb {climb}: the small loop is cut first, from the foot: {entry:?}");
        assert!(at(exit, e0.0, e0.1), "climb {climb}: the big loop stops on its own start: {exit:?} / {e0:?}");
        same_cut(&plain, &got);
    }
}

#[test]
fn the_exit_is_where_the_exit_pick_meets_its_loop() {
    for climb in [true, false] {
        let plain = trace(&two(), &params(climb)).expect("plain");
        let (e0, _) = entry_and_exit(&plain);
        // An exit beside the small loop: it stays last, seated at the foot.
        let got = picked(&two(), climb, &picks(None, Some((35.0, 5.4)))).expect("an exit pick beside the small loop");
        let (entry, exit) = entry_and_exit(&got);
        assert!(at(exit, 35.0, 5.0), "climb {climb}: the last feed stops at the foot: {exit:?}");
        assert!(at(entry, e0.0, e0.1), "climb {climb}: the first loop keeps its start: {entry:?}");
        same_cut(&plain, &got);
        // An exit beside the big loop: the big loop is cut last.
        let got = picked(&two(), climb, &picks(None, Some((-20.5, -3.0)))).expect("an exit pick beside the big loop");
        let (entry, exit) = entry_and_exit(&got);
        assert!(at(exit, -20.0, -3.0), "climb {climb}: the last feed stops at the foot: {exit:?}");
        assert!(entry.0 >= 30.0 - 1e-9, "climb {climb}: the small loop is cut first: {entry:?}");
        same_cut(&plain, &got);
    }
}

#[test]
fn both_picks_hold_on_two_loops() {
    for climb in [true, false] {
        let plain = trace(&two(), &params(climb)).expect("plain");
        let got = picked(&two(), climb, &picks(Some((20.5, 3.0)), Some((35.0, 5.4)))).expect("big first, small last");
        let (entry, exit) = entry_and_exit(&got);
        assert!(at(entry, 20.0, 3.0) && at(exit, 35.0, 5.0), "climb {climb}: {entry:?} .. {exit:?}");
        same_cut(&plain, &got);
        let got = picked(&two(), climb, &picks(Some((35.0, 5.4)), Some((20.5, 3.0)))).expect("small first, big last");
        let (entry, exit) = entry_and_exit(&got);
        assert!(at(entry, 35.0, 5.0) && at(exit, 20.0, 3.0), "climb {climb}: {entry:?} .. {exit:?}");
        same_cut(&plain, &got);
    }
    // One loop: a start and an exit that meet it at one place both hold.
    let got = picked(&one(), true, &picks(Some((20.5, 3.0)), Some((20.2, 3.0)))).expect("one place");
    let (entry, exit) = entry_and_exit(&got);
    assert!(at(entry, 20.0, 3.0) && at(exit, 20.0, 3.0), "{entry:?} .. {exit:?}");
}

#[test]
fn an_exit_the_start_does_not_allow_is_refused_by_name() {
    // One closed loop stops where it starts.
    let why = picked(&one(), true, &picks(Some((20.5, 3.0)), Some((-20.5, 3.0)))).expect_err("two places of one loop");
    assert!(why.contains("exit point (-20.500, 3.000)") && why.contains("the traced loop is closed"), "{why}");
    assert!(why.contains("(20.000, 3.000)") && why.contains("(-20.000, 3.000)"), "it names both places: {why}");
    // Of two loops, the loop cut first is not the loop cut last.
    let why = picked(&two(), true, &picks(Some((20.5, 3.0)), Some((20.2, 3.0)))).expect_err("first and last");
    assert!(why.contains("exit point") && why.contains("cannot also be cut last"), "{why}");
}

#[test]
fn a_pick_that_names_no_place_is_refused_by_name() {
    // Reach: a pick may sit 9 mm from the line.
    let far = picked(&one(), true, &picks(Some((29.5, 3.0)), None)).expect_err("out of reach");
    assert!(far.contains("start point (29.500, 3.000)") && far.contains("farther than the 9.000 mm"), "{far}");
    assert!(picked(&one(), true, &picks(Some((28.5, 3.0)), None)).is_ok(), "in reach");
    let far = picked(&one(), true, &picks(None, Some((0.0, 0.0)))).expect_err("the middle of the loop");
    assert!(far.contains("exit point (0.000, 0.000)") && far.contains("farther"), "{far}");
    // 3 mm from the right side and 3 mm from the top: two places.
    let tie = picked(&one(), true, &picks(Some((17.0, 12.0)), None)).expect_err("two feet");
    assert!(tie.contains("start point (17.000, 12.000)") && tie.contains("same distance from two places"), "{tie}");
    // A corner is one place: both of its segments meet the pick there.
    let corner = picked(&one(), true, &picks(Some((21.0, 16.0)), None)).expect("a corner is one place");
    assert!(at(entry_and_exit(&corner).0, 20.0, 15.0));
    // A pick no planner can read.
    let nan = picked(&one(), true, &picks(Some((f64::NAN, 0.0)), None)).expect_err("not finite");
    assert!(nan.contains("start point") && nan.contains("finite"), "{nan}");
    let k = PathPicks { start: vec![PathPick::xy(Point2::new(20.0, 3.0)), PathPick::xy(Point2::new(20.0, 4.0))], exit: Vec::new(), tabs: Vec::new() };
    assert!(picked(&one(), true, &k).expect_err("two start picks").contains("one start point"));
}

#[test]
fn a_trace_that_cannot_be_cut_keeps_its_refusal_under_a_pick() {
    let k = picks(Some((20.5, 3.0)), None);
    let mut bad = params(true);
    bad.stepdown = 0.0;
    let why = trace_picked(&one(), &bad, &k, REACH).expect_err("a bad stepdown").to_string();
    assert!(why.contains("stepdown must be positive"), "{why}");
    for reach in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let why = trace_picked(&one(), &params(true), &k, reach).expect_err("a bad reach").to_string();
        assert!(why.contains("must be positive and finite"), "{reach}: {why}");
    }
}
