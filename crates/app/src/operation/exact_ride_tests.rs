//! The exact ride rule on hand-made moves (#6594 S3a part 2): which feeds it
//! proves and what it refuses. The gate around it is pinned in the
//! `chamfer_open_edges` suite.

use camcraft_geometry::level_edge::FlatCurve;

use super::*;
use crate::cl::Move;
use crate::geo2d::Point2;

const TOP: f64 = 10.0;
const CONE: Depths = Depths::Cone { drop: 1.0 };
const OPEN: &str = "a part of a picked edge has no feed";

fn mm() -> Words {
    Words::new([0.0; 3], false)
}

/// A 25 x 15 plate with one round corner: four level lines and a quarter
/// circle.
fn edges() -> Vec<LevelEdge> {
    let e = |curve, ends| LevelEdge { curve, z: TOP, off_level: 0.0, gap: 0.001, ends };
    let line = |a, b| e(FlatCurve::Line { a, b }, [a, b]);
    vec![
        line([0.0, 0.0], [20.0, 0.0]),
        e(FlatCurve::Arc { c: [20.0, 5.0], r: 5.0, lo: -std::f64::consts::FRAC_PI_2, span: std::f64::consts::FRAC_PI_2 }, [[20.0, 0.0], [25.0, 5.0]]),
        line([25.0, 5.0], [25.0, 15.0]),
        line([25.0, 15.0], [0.0, 15.0]),
        line([0.0, 15.0], [0.0, 0.0]),
    ]
}

fn p3(v: [f64; 3]) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}

fn feed(a: [f64; 3], b: [f64; 3]) -> Move {
    Move::new(MoveKind::Feed, p3(a), p3(b), Some(500.0))
}

fn rapid(a: [f64; 3], b: [f64; 3]) -> Move {
    Move { kind: MoveKind::Rapid, feed: None, ..feed(a, b) }
}

/// Over the start, down, round the five edges at `z`, and up again; `dx`,
/// `dy` shift the whole ride. The first edge is move 2, the arc move 3.
fn ring(z: f64, dx: f64, dy: f64) -> Vec<Move> {
    let at = |x: f64, y: f64, z: f64| [x + dx, y + dy, z];
    vec![
        rapid(at(0.0, 0.0, 40.0), at(0.0, 0.0, 30.0)),
        Move { kind: MoveKind::Plunge, ..feed(at(0.0, 0.0, 30.0), at(0.0, 0.0, z)) },
        feed(at(0.0, 0.0, z), at(20.0, 0.0, z)),
        feed(at(20.0, 0.0, z), at(25.0, 5.0, z)).with_arc(Point2::new(20.0 + dx, 5.0 + dy), true),
        feed(at(25.0, 5.0, z), at(25.0, 15.0, z)),
        feed(at(25.0, 15.0, z), at(0.0, 15.0, z)),
        feed(at(0.0, 15.0, z), at(0.0, 0.0, z)),
        rapid(at(0.0, 0.0, z), at(0.0, 0.0, 40.0)),
    ]
}

fn chamfer(moves: Vec<Move>) -> Result<f64, &'static str> {
    ride(&Toolpath::new(moves), &edges(), TOP, CONE, &mm())
}

/// A Trace from the top down to `bottom`, in steps of 1 mm.
fn trace(moves: Vec<Move>, bottom: f64) -> Result<f64, &'static str> {
    ride(&Toolpath::new(moves), &edges(), TOP, Depths::Levels { bottom, step: 1.0 }, &mm())
}

/// The ring with the moves `m` put in at `at`.
fn with(at: usize, m: &[Move]) -> Vec<Move> {
    let mut v = ring(9.0, 0.0, 0.0);
    v.splice(at..at, m.iter().copied());
    v
}

#[test]
fn a_ride_on_the_edges_is_proved_with_every_share_of_the_budget_counted() {
    let left = chamfer(ring(9.0, 0.0, 0.0)).expect("proved");
    // 0.010 less the gap 0.001 and the 3 half digits of a straight word. The
    // written arc is the true one, so only its height counts.
    assert!((left - 0.007_5).abs() < 1e-6, "{left}");
    let inch = ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &edges(), TOP, CONE, &Words::new([0.0; 3], true)).expect("proved in inch");
    assert!(inch <= 0.009 - 3.0 * 0.001_77 + 1e-9 && inch > 0.0, "{inch}");
}

#[test]
fn the_level_error_of_an_edge_is_a_share_of_the_budget() {
    // 0.0082 of gap and 0.0015 of rounding leave 0.0003.
    let with = |off_level: f64| {
        let e: Vec<LevelEdge> = edges().into_iter().map(|e| LevelEdge { gap: 0.008_2, off_level, ..e }).collect();
        ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &e, TOP, CONE, &mm())
    };
    assert!(with(0.0).is_ok_and(|l| (l - 0.000_3).abs() < 1e-9));
    assert_eq!(with(0.000_4), Err("the measured gap of an edge uses the budget up"));
}

#[test]
fn a_ride_twenty_microns_beside_the_edge_is_convicted() {
    for (dx, dy) in [(0.02, 0.0), (0.0, 0.02), (-0.02, 0.0), (0.0, -0.02)] {
        assert!(chamfer(ring(9.0, dx, dy)).is_err(), "({dx}, {dy})");
    }
    assert!(chamfer(ring(9.0, 0.002, 0.0)).is_ok(), "inside the budget");
}

#[test]
fn the_other_way_round_and_every_level_of_a_trace_are_judged() {
    let back: Vec<Move> = ring(9.0, 0.0, 0.0)
        .iter()
        .rev()
        .map(|m| Move { from: m.to, to: m.from, arc: m.arc.map(|a| crate::cl::ArcMove { ccw: !a.ccw, ..a }), ..*m })
        .collect();
    assert!(chamfer(back).is_ok());
    let two = |dx| [ring(9.0, 0.0, 0.0), ring(8.0, dx, 0.0)].concat();
    assert!(trace(two(0.0), 8.0).is_ok());
    assert!(trace(two(0.02), 8.0).is_err(), "the second level is off");
    assert_eq!(trace(ring(10.5, 0.0, 0.0), 10.0), Err("a ride is not at its height"), "a level over the top");
    assert_eq!(trace(two(0.0), 7.0), Err("the last level of the operation has no ride"));
    assert_eq!(trace(ring(8.0, 0.0, 0.0), 8.0), Err("a level of the operation has no ride"), "two steps in one");
}

#[test]
fn an_edge_with_no_feed_at_a_level_is_refused() {
    // The middle of the first side is not cut: up, over, and down again.
    let hop = |z: f64, from: f64, to: f64| {
        let mut v = ring(z, 0.0, 0.0);
        let over = [[from, 0.0, z], [from, 0.0, 30.0], [to, 0.0, 30.0], [to, 0.0, z]];
        v.splice(2..3, [
            feed([0.0, 0.0, z], over[0]),
            rapid(over[0], over[1]),
            rapid(over[1], over[2]),
            feed(over[2], over[3]),
            feed(over[3], [20.0, 0.0, z]),
        ]);
        v
    };
    assert_eq!(chamfer(hop(9.0, 8.0, 12.0)), Err("a ride does not close on its own start"));
    // Two loops that each close, on two triangles with one side in common:
    // what a union of both leaves is the outer four sides.
    let line = |a: [f64; 2], b: [f64; 2]| LevelEdge { curve: FlatCurve::Line { a, b }, z: TOP, off_level: 0.0, gap: 0.001, ends: [a, b] };
    let (p, q, up, down) = ([0.0, 0.0], [10.0, 0.0], [5.0, 5.0], [5.0, -5.0]);
    let rims = [line(p, q), line(q, up), line(up, p), line(q, p), line(p, down), line(down, q)];
    let round = |pts: &[[f64; 2]]| {
        let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
        let mut v = vec![rapid(at(pts[0], 40.0), at(pts[0], 30.0)), feed(at(pts[0], 30.0), at(pts[0], 9.0))];
        v.extend((0..pts.len()).map(|i| feed(at(pts[i], 9.0), at(pts[(i + 1) % pts.len()], 9.0))));
        v.push(rapid(at(pts[0], 9.0), at(pts[0], 40.0)));
        v
    };
    let judge = |moves: Vec<Move>| ride(&Toolpath::new(moves), &rims, TOP, CONE, &mm());
    assert!(judge([round(&[p, q, up]), round(&[p, down, q])].concat()).is_ok(), "each loop on its own");
    assert_eq!(judge(round(&[p, down, q, up])), Err(OPEN), "merged: no feed on the common side");
    assert_eq!(judge(round(&[p, q, up])), Err(OPEN), "one loop of two");
    // Each level needs all of it: the second one here is a part only.
    let both = [line(p, q), line(q, up), line(up, p)];
    let deep = |pts: &[[f64; 2]]| -> Vec<Move> {
        let mut v = round(pts);
        for m in &mut v {
            for p in [&mut m.from, &mut m.to] {
                p.z = if p.z == 9.0 { 8.0 } else { p.z };
            }
        }
        v
    };
    let levels = |moves: Vec<Move>| ride(&Toolpath::new(moves), &both, TOP, Depths::Levels { bottom: 8.0, step: 1.0 }, &mm());
    assert!(levels([round(&[p, q, up]), deep(&[p, q, up])].concat()).is_ok());
    assert_eq!(levels([round(&[p, q, up]), deep(&[p, q])].concat()), Err(OPEN), "there and back on one side");
}

#[test]
fn a_ride_at_another_height_is_convicted() {
    assert_eq!(chamfer(ring(9.01, 0.0, 0.0)), Err("a ride is not at its height"));
    assert_eq!(chamfer(ring(8.99, 0.0, 0.0)), Err("a feed goes under the last level"));
    // An edge that is not at the height the operation starts from.
    let low: Vec<LevelEdge> = edges().into_iter().map(|e| LevelEdge { z: TOP - 0.02, ..e }).collect();
    assert!(ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &low, TOP, CONE, &mm()).is_err());
}

#[test]
fn no_lead_link_or_ramp_is_excused() {
    let off = Err(OFF);
    let (side, start) = ([-3.0, -3.0, 9.0], [0.0, 0.0, 9.0]);
    assert_eq!(chamfer(with(2, &[feed(start, side), feed(side, start)])), off, "a lead from the side");
    let (high, over) = ([-3.0, -3.0, 25.0], [0.0, 0.0, 25.0]);
    let up = [rapid(start, over), feed(over, high), feed(high, over), feed(over, start)];
    assert_eq!(chamfer(with(2, &up)), Err("a ride is not at its height"), "also high above the part");
    let sloped = "a feed moves sideways and down at once";
    let ramp = |z: f64| [rapid(start, [0.0, 0.0, z]), feed([0.0, 0.0, z], [5.0, 0.0, 9.0]), feed([5.0, 0.0, 9.0], start)];
    assert_eq!(chamfer(with(2, &ramp(12.0))), Err(sloped), "a ramp on the edge");
    assert_eq!(trace(with(2, &ramp(9.5)), 9.0), Err(sloped), "a ramp of a Trace, under the top and on the edge");
    let beside = [rapid(start, [5.0, 3.0, 12.0]), feed([5.0, 3.0, 12.0], [5.0, 3.0, 9.0]), rapid([5.0, 3.0, 9.0], start)];
    assert_eq!(chamfer(with(2, &beside)), off, "a plunge beside the edge");
    let mut helix = ring(9.0, 0.0, 0.0);
    helix[3].to.z = 9.5;
    assert_eq!(chamfer(helix), Err("an arc is not level"), "a helix over the arc edge");
}

#[test]
fn a_feed_under_the_last_level_is_convicted_also_on_the_edge() {
    let (start, deep) = ([0.0, 0.0, 9.0], [0.0, 0.0, -20.0]);
    assert_eq!(chamfer(with(2, &[feed(start, deep), feed(deep, start)])), Err("a feed goes under the last level"));
    let low = [ring(9.0, 0.0, 0.0), ring(-20.0, 0.0, 0.0)].concat();
    assert_eq!(trace(low, 9.0), Err("a feed goes under the last level"));
}

#[test]
fn a_feed_is_judged_from_where_the_tool_stands() {
    // Each feed lies on an edge. The second one states a start on the other
    // side, and the post writes ends only: the cut goes across the part.
    let mut v = ring(9.0, 0.0, 0.0);
    v.remove(4);
    assert_eq!(chamfer(v), Err("a feed does not start where the last move ended"));
    let mut v = ring(9.0, 0.0, 0.0);
    v[0].to = p3([0.0, 3.0, 30.0]);
    assert_eq!(chamfer(v), Err("a feed does not start where the last move ended"), "after a rapid to another place");
    assert_eq!(chamfer(ring(9.0, 0.0, 0.0)[1..].to_vec()), Err("a feed does not start where the last move ended"), "no start at all");
}

#[test]
fn a_rapid_with_a_centre_is_an_arc_in_the_program() {
    let mut v = ring(9.0, 0.0, 0.0);
    v[7] = v[7].with_arc(Point2::new(10.0, 0.0), true);
    assert_eq!(v[7].kind, MoveKind::Rapid);
    assert_eq!(chamfer(v), Err("a rapid carries an arc"));
}

#[test]
fn an_arc_is_judged_as_the_program_writes_it() {
    // The first side ends 0.0011 mm early, and a short arc about the far
    // corner joins the places. Its own numbers stand on the edge; as written
    // it is nearly a whole circle.
    let line = |a: [f64; 2], b: [f64; 2]| LevelEdge { curve: FlatCurve::Line { a, b }, z: TOP, off_level: 0.0, gap: 0.001, ends: [a, b] };
    let (a, b, far) = ([8.000_49, 2.000_51], [8.001_51, 2.000_9], [4.0, 6.0]);
    let rim = [line(a, b), line(b, far), line(far, a)];
    let at = |p: [f64; 2], z: f64| [p[0], p[1], z];
    let round = |first: Move| vec![rapid(at(a, 40.0), at(a, 30.0)), feed(at(a, 30.0), at(a, 9.0)), first, feed(at(b, 9.0), at(far, 9.0)), feed(at(far, 9.0), at(a, 9.0))];
    let judge = |first: Move| ride(&Toolpath::new(round(first)), &rim, TOP, CONE, &mm());
    let step = feed(at(a, 9.0), at(b, 9.0));
    assert!(judge(step).is_ok(), "{:?}", judge(step));
    assert_eq!(judge(step.with_arc(Point2::new(0.0, 0.0), true)), Err("the rounding of an arc turns it into another arc"));
}

#[test]
fn an_arc_the_wrong_way_or_about_another_centre_is_convicted() {
    let arc = |c: Point2, ccw: bool| {
        let mut v = ring(9.0, 0.0, 0.0);
        v[3] = feed([20.0, 0.0, 9.0], [25.0, 5.0, 9.0]).with_arc(c, ccw);
        v
    };
    assert!(chamfer(arc(Point2::new(20.0, 5.0), true)).is_ok());
    assert_eq!(chamfer(arc(Point2::new(20.0, 5.0), false)), Err(OFF));
    // Both ends stand right; the belly is 0.03 off.
    assert_eq!(chamfer(arc(Point2::new(19.9, 5.1), true)), Err(OFF));
    let chord = {
        let mut v = ring(9.0, 0.0, 0.0);
        v[3] = feed([20.0, 0.0, 9.0], [25.0, 5.0, 9.0]);
        v
    };
    assert_eq!(chamfer(chord), Err(OFF), "one chord over the arc");
}

#[test]
fn a_path_with_more_than_moves_is_not_judged() {
    let ok = Toolpath::new(ring(9.0, 0.0, 0.0));
    let judge = |t: &Toolpath| ride(t, &edges(), TOP, CONE, &mm());
    assert!(judge(&ok).is_ok());
    assert!(judge(&Toolpath { skipped: 1, ..ok.clone() }).is_err());
    let mut posed = ok.clone();
    posed.moves[2].axis = Some([0.1, 0.0, 0.995]);
    assert!(judge(&posed).is_err());
    let mut turned = ok.clone();
    turned.moves[2].rotary = Some(90.0);
    assert!(judge(&turned).is_err());
    let mut nan = ok.clone();
    nan.moves[2].to.x = f64::NAN;
    assert!(judge(&nan).is_err());
    let only_down = Toolpath::new(ring(9.0, 0.0, 0.0)[..2].to_vec());
    assert!(judge(&only_down).is_err(), "a path that rides nothing proves nothing");
    assert!(judge(&Toolpath::new(Vec::new())).is_err());
}

#[test]
fn an_edge_that_uses_the_budget_up_refuses_the_whole_ride() {
    for gap in [0.0089, 0.009_99, 0.01, 1.0] {
        let mut e = edges();
        e[0].gap = gap;
        assert!(ride(&Toolpath::new(ring(9.0, 0.0, 0.0)), &e, TOP, CONE, &mm()).is_err(), "gap {gap}");
    }
}
