//! The playback built and driven from plain inputs, with no world
//! (#2268): `FieldPlay`, `PlayIndex` and `PlayWorker` are the sim
//! crate's, and the app only gathers the inputs.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use super::{progress, FieldPlay, PlayIndex, PlayInputs, PlayOpPlan, Progress};
use crate::cl::{Cycle, CycleKind, Move, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::play_worker::PlayWorker;
use crate::sim::{script, script_capped, Script, Traverse};

/// A test's monotonic clock: time since the first read.
fn test_clock() -> Duration {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

/// A solid box as facet soup, outward CCW.
fn box_facets(min: [f64; 3], max: [f64; 3]) -> Vec<Triangle> {
    let v = |i: usize| Point3::new([min[0], max[0]][i & 1], [min[1], max[1]][(i >> 1) & 1], [min[2], max[2]][(i >> 2) & 1]);
    let quad = |a: usize, b: usize, c: usize, d: usize| [Triangle::new(v(a), v(b), v(c)), Triangle::new(v(a), v(c), v(d))];
    let mut t = Vec::with_capacity(12);
    for q in [quad(4, 5, 7, 6), quad(0, 2, 3, 1), quad(0, 1, 5, 4), quad(2, 6, 7, 3), quad(1, 3, 7, 5), quad(2, 0, 4, 6)] {
        t.extend(q);
    }
    t
}

fn feed(from: Point3, to: Point3) -> Move {
    Move { rotary: None, kind: MoveKind::Feed, from, to, feed: Some(500.0), arc: None, axis: None }
}

fn op(name: &str, moves: Vec<Move>) -> PlayOpPlan {
    PlayOpPlan {
        name: name.into(),
        moves,
        radius: 2.0,
        ball: false,
        cone: None,
        corner: None,
        drill: false,
        rotary: None,
        lathe: None,
        undercut: None,
    }
}

/// A 20 x 20 x 10 block and one flat 4 mm slot across its top, 2 mm deep.
fn inputs() -> PlayInputs {
    let slot = feed(Point3::new(-5.0, 10.0, 8.0), Point3::new(25.0, 10.0, 8.0));
    PlayInputs {
        stock_facets: box_facets([0.0; 3], [20.0, 20.0, 10.0]),
        ops: vec![op("Slot", vec![slot])],
        cell: 0.5,
        part: None,
        tol: Ok(crate::stock_sim::DEV_TOL),
        rest: Vec::new(),
        clock: test_clock,
    }
}

/// Inside the slot, below the block's top.
const IN_SLOT: Point3 = Point3 { x: 10.0, y: 10.0, z: 9.0 };

#[test]
fn field_play_cuts_plain_inputs_with_no_world() {
    let mut play = FieldPlay::from_seed(inputs()).expect("playback builds");
    assert_eq!((play.total(), play.at()), (1, 0));
    assert!(!play.judged(), "no part: the picture is unjudged material");
    assert!(play.view().stock.distance(IN_SLOT) < 0.0, "uncut: the slot is still material");
    assert!(play.seek(1).expect("cut"), "the picture changed");
    assert_eq!(play.at(), 1);
    assert!(play.view().stock.distance(IN_SLOT) > 0.0, "cut: the slot is air");
    // Back to the start restores the uncut stock from the first keyframe.
    assert!(play.seek(0).expect("restore"));
    assert!(play.view().stock.distance(IN_SLOT) < 0.0);
}

#[test]
fn play_worker_lands_on_the_end_from_plain_inputs() {
    let w = PlayWorker::spawn(inputs()).expect("worker");
    assert_eq!(w.index().total(), 1);
    w.request(1);
    let mut seen = 0;
    let deadline = test_clock() + Duration::from_secs(30);
    let frame = loop {
        seen = w.wait_published(seen, Duration::from_millis(200));
        if let Some(r) = w.take() {
            let f = r.expect("no refusal");
            if f.at == 1 {
                break f;
            }
        }
        assert!(test_clock() < deadline, "the worker never landed on move 1");
    };
    assert!(frame.view.stock.distance(IN_SLOT) > 0.0, "the landed picture holds the cut");
}

#[test]
fn play_index_maps_a_playhead_by_name() {
    let a = feed(Point3::new(0.0, 0.0, 12.0), Point3::new(1.0, 0.0, 12.0));
    let mut seed = inputs();
    seed.ops = vec![op("A", vec![a; 3]), op("B", vec![a; 2])];
    let ix = seed.index();
    assert_eq!(ix.total(), 5);
    let at = |op: &str, segs_done, span, connector| ix.index_at(&Progress { op: op.into(), segs_done, span, connector });
    assert_eq!(at("B", 1, 2, false), Some(4));
    // The timeline's connector flag says the first segment is air.
    assert_eq!(at("B", 1, 3, true), Some(3));
    assert_eq!(at("C", 0, 1, false), None);
}

// #5741: a truncated timeline keeps an op's connector but drops its
// later moves. Program A is one move in the air; program B starts away
// from A's end (a connector) and cuts two slots across the block, at
// y = 10 (kept) and at y = 4 (the move a stop drops).

const B0: (Point3, Point3) = (Point3 { x: -5.0, y: 10.0, z: 8.0 }, Point3 { x: 25.0, y: 10.0, z: 8.0 });
const B1: (Point3, Point3) = (Point3 { x: 25.0, y: 4.0, z: 8.0 }, Point3 { x: -5.0, y: 4.0, z: 8.0 });
/// Cut only by B's second move.
const ONLY_DROPPED: Point3 = Point3 { x: 10.0, y: 4.0, z: 9.0 };
/// Cut by B's first move.
const KEPT_CUT: Point3 = Point3 { x: 10.0, y: 10.0, z: 9.0 };

fn path(moves: &[(Point3, Point3)]) -> Toolpath {
    let mut t = Toolpath::default();
    t.moves.extend(moves.iter().map(|&(a, b)| feed(a, b)));
    t
}

fn prog_a() -> Toolpath {
    path(&[(Point3::new(30.0, 30.0, 12.0), Point3::new(31.0, 30.0, 12.0))])
}

fn prog_b() -> Toolpath {
    path(&[B0, B1])
}

/// A dwell of `secs` on move `first_move` (bottom at the slots' z).
fn dwell(first_move: usize, secs: f64) -> Cycle {
    Cycle { kind: CycleKind::Drill, xy: Point2::new(0.0, 0.0), r_z: 10.0, bottom_z: 8.0, entry_z: 0.0, peck: 0.0, dwell: secs, first_move, deep: None }
}

/// The plan for `(name, path)` ops over the 20 x 20 x 10 block.
fn plan(ops: &[(&str, &Toolpath)]) -> PlayInputs {
    PlayInputs { ops: ops.iter().map(|(n, t)| op(n, t.moves.clone())).collect(), ..inputs() }
}

/// The move index and the fraction the picture shows at time `t`.
fn read(ix: &PlayIndex, sc: &Script, t: f64) -> (usize, f64) {
    let p = progress(sc, t).expect("a timeline");
    let at = ix.position_at(&p, sc.travelled(t)).expect("on the plan");
    assert_eq!(Some(at.0), ix.index_at(&p), "the fraction never moves the index");
    at
}

/// The pins of a timeline that kept A, B's connector and B's first move.
fn pins_b_cut_after_its_first_move(sc: &Script) {
    assert!(sc.truncated, "the stop is said");
    assert_eq!((sc.ops.len(), sc.segs.len(), sc.connectors.as_slice()), (2, 3, &[1][..]));
    let (a, b) = (prog_a(), prog_b());
    let ix = plan(&[("A", &a), ("B", &b)]).index();
    let (c0, c1) = (sc.cum[0], sc.cum[1]);
    assert_eq!(read(&ix, sc, c0), (1, 0.0), "the connector's start cuts nothing");
    assert_eq!(read(&ix, sc, 0.5 * (c0 + c1)), (1, 0.0), "the connector is air");
    let (k, f) = read(&ix, sc, c1);
    assert!(k == 1 && f <= 1e-9, "the connector's end is B's first move at its start: {k} {f}");
    let (k, f) = read(&ix, sc, c1 + 0.5 * sc.segs[2].secs);
    assert!(k == 1 && (f - 0.5).abs() < 1e-6, "mid first kept move: {k} {f}");
    assert_eq!(read(&ix, sc, sc.total), (2, 0.0), "the retained end stops after the kept move");
    // `+ 1.0` is the same value as `total` near 1e308, so it repeats the endpoint.
    assert_eq!(read(&ix, sc, sc.total.next_up()), (2, 0.0), "past the end too");
}

#[test]
fn a_segment_cap_behind_a_connector_ends_at_the_last_kept_move() {
    let (a, b) = (prog_a(), prog_b());
    let sc = script_capped([("A", &a), ("B", &b)], &Traverse::default(), 3);
    pins_b_cut_after_its_first_move(&sc);
    // The stock: the kept move is cut, the dropped one is not.
    let ix = plan(&[("A", &a), ("B", &b)]).index();
    let (k, f) = read(&ix, &sc, sc.total);
    let mut play = FieldPlay::from_seed(plan(&[("A", &a), ("B", &b)])).expect("playback builds");
    play.seek_to(k, f).expect("the retained end");
    assert!(play.view().stock.distance(KEPT_CUT) > 0.0, "the kept move cut its slot");
    assert!(play.view().stock.distance(ONLY_DROPPED) < 0.0, "the dropped move cut nothing");
    play.seek_to(ix.total(), 0.0).expect("every planned move");
    assert!(play.view().stock.distance(ONLY_DROPPED) > 0.0, "the spot is the dropped move's");
}

#[test]
fn a_finite_time_stop_behind_a_connector_ends_at_the_last_kept_move() {
    let a = prog_a();
    let mut b = prog_b();
    // Each dwell is finite; the second takes the sum past finite time.
    b.cycles = vec![dwell(0, 1e308), dwell(1, 1e308)];
    let sc = script([("A", &a), ("B", &b)], &Traverse::default());
    pins_b_cut_after_its_first_move(&sc);
}

#[test]
fn a_stop_where_only_the_connector_fits_cuts_nothing_of_the_op() {
    let (a, b) = (prog_a(), prog_b());
    let ix = plan(&[("A", &a), ("B", &b)]).index();
    let capped = script_capped([("A", &a), ("B", &b)], &Traverse::default(), 2);
    let mut a_long = prog_a();
    a_long.cycles = vec![dwell(0, 1e308)];
    let mut b_long = prog_b();
    b_long.cycles = vec![dwell(0, 1e308)];
    let timed = script([("A", &a_long), ("B", &b_long)], &Traverse::default());
    for sc in [capped, timed] {
        assert!(sc.truncated && sc.segs.len() == 2 && sc.connectors == [1], "{:?}", sc.connectors);
        assert_eq!(read(&ix, &sc, sc.cum[0]), (1, 0.0), "the connector cuts nothing");
        assert_eq!(read(&ix, &sc, sc.total), (1, 0.0), "no move of B is cut");
        assert_eq!(read(&ix, &sc, sc.total.next_up()), (1, 0.0));
    }
}

#[test]
fn a_stop_with_no_connector_ends_at_the_last_kept_move() {
    let b = prog_b();
    let ix = plan(&[("B", &b)]).index();
    let capped = script_capped([("B", &b)], &Traverse::default(), 1);
    let mut b_long = prog_b();
    b_long.cycles = vec![dwell(0, 1e308), dwell(1, 1e308)];
    let timed = script([("B", &b_long)], &Traverse::default());
    for sc in [capped, timed] {
        assert!(sc.truncated && sc.segs.len() == 1 && sc.connectors.is_empty());
        let (k, f) = read(&ix, &sc, 0.5 * sc.segs[0].secs);
        assert!(k == 0 && (f - 0.5).abs() < 1e-6, "mid the kept move: {k} {f}");
        assert_eq!(read(&ix, &sc, sc.total), (1, 0.0));
        assert_eq!(read(&ix, &sc, sc.total.next_up()), (1, 0.0));
    }
}

#[test]
fn an_intact_op_with_a_leading_rapid_counts_the_rapid_as_a_move() {
    let mut c = prog_b();
    c.moves.insert(0, Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 20.0), B0.0, None));
    let sc = script([("C", &c)], &Traverse::default());
    assert!(!sc.truncated && sc.connectors.is_empty());
    let ix = plan(&[("C", &c)]).index();
    assert_eq!(read(&ix, &sc, 0.5 * sc.cum[0]).0, 0, "the rapid is move 0, in flight");
    assert_eq!(read(&ix, &sc, sc.cum[0]).0, 1, "after the rapid, move 1");
    assert_eq!(read(&ix, &sc, sc.total), (3, 0.0), "the end cuts every move");
}

#[test]
fn an_intact_op_behind_a_connector_maps_every_move() {
    let (a, b) = (prog_a(), prog_b());
    let sc = script([("A", &a), ("B", &b)], &Traverse::default());
    assert!(!sc.truncated && sc.connectors == [1]);
    let ix = plan(&[("A", &a), ("B", &b)]).index();
    assert_eq!(read(&ix, &sc, sc.cum[0]), (1, 0.0), "the connector is air");
    assert_eq!(read(&ix, &sc, sc.cum[1]).0, 1);
    assert_eq!(read(&ix, &sc, sc.cum[2]).0, 2);
    let (k, f) = read(&ix, &sc, sc.cum[2] + 0.5 * sc.segs[3].secs);
    assert!(k == 2 && (f - 0.5).abs() < 1e-6, "mid B's last move: {k} {f}");
    assert_eq!(read(&ix, &sc, sc.total), (3, 0.0));
}

#[test]
fn a_multileg_connector_cuts_nothing_and_keeps_move_indices_aligned() {
    // A opens at clearance Z15 and ends at cutting depth Z8 without retracting;
    // B starts across the block at (-5, 10, 8), so the connector routes in
    // 3 legs (lift Z8->Z15, XY across, drop Z15->Z8) while staying 1 logical
    // connector segment for progress / index_at / position_at.
    let a = path(&[
        (Point3::new(30.0, 30.0, 15.0), Point3::new(30.0, 30.0, 8.0)),
        (Point3::new(30.0, 30.0, 8.0), Point3::new(31.0, 30.0, 8.0)),
    ]);
    let b = prog_b();
    let sc = script([("A", &a), ("B", &b)], &Traverse::default());
    assert!(!sc.truncated);
    assert_eq!((sc.segs.len(), sc.connectors.as_slice()), (5, &[2][..]));
    let legs = sc.connector_legs(2).expect("connector legs recorded");
    assert_eq!(legs.len(), 3);

    let ix = plan(&[("A", &a), ("B", &b)]).index();
    let mut play = FieldPlay::from_seed(plan(&[("A", &a), ("B", &b)])).expect("playback builds");
    let c_start = sc.cum[1];
    let t_leg0 = c_start + 0.5 * legs[0].secs;
    let t_leg1 = c_start + legs[0].secs + 0.5 * legs[1].secs;
    let t_leg2 = c_start + legs[0].secs + legs[1].secs + 0.5 * legs[2].secs;
    assert!((sc.at(t_leg1).pos.z - 15.0).abs() < 1e-9);
    assert!((sc.at(t_leg2).pos.x - (-5.0)).abs() < 1e-9);
    for (leg_idx, t) in [t_leg0, t_leg1, t_leg2].into_iter().enumerate() {
        let (k, f) = read(&ix, &sc, t);
        assert_eq!((k, f), (2, 0.0), "connector leg {leg_idx} must cut nothing of B");
        play.seek_to(k, f).expect("seek during connector");
        assert!(play.view().stock.distance(KEPT_CUT) < 0.0, "leg {leg_idx} left B's first slot uncut");
    }

    let (k0, f0) = read(&ix, &sc, sc.cum[2] + 0.5 * sc.segs[3].secs);
    assert!(k0 == 2 && (f0 - 0.5).abs() < 1e-6, "mid B's first move: {k0} {f0}");
    play.seek_to(k0, f0).expect("seek mid B0");
    assert!(play.view().stock.distance(KEPT_CUT) > 0.0, "mid B0 cut its slot");
    assert!(play.view().stock.distance(ONLY_DROPPED) < 0.0, "mid B0 did not skip ahead to B1");

    let (k1, f1) = read(&ix, &sc, sc.cum[3] + 0.5 * sc.segs[4].secs);
    assert!(k1 == 3 && (f1 - 0.5).abs() < 1e-6, "mid B's second move: {k1} {f1}");
}
