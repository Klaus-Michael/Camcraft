//! The level edge and the ride proof (#6594 S3a part 2).

use super::*;

const ID: [f64; 4] = [0.0, 0.0, 0.0, 1.0];

fn edge(curve: EdgeCurve, ends: [[f64; 3]; 2]) -> BrepEdge {
    BrepEdge { curve, faces: vec![0, 1], seam: false, tolerance: 0.01, gap_mm: Some(0.001), ends }
}

fn line(a: [f64; 3], b: [f64; 3]) -> BrepEdge {
    edge(EdgeCurve::Line { a, b }, [a, b])
}

fn circle(radius: f64, start: f64, sweep: f64) -> BrepEdge {
    let at = |t: f64| [radius * t.cos(), radius * t.sin(), 5.0];
    let curve = EdgeCurve::Circle { center: [0.0, 0.0, 5.0], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius, start, sweep };
    edge(curve, [at(start), at(start + sweep)])
}

fn level(e: &BrepEdge) -> LevelEdge {
    LevelEdge::of(e, Point3::ZERO, ID).expect("a level edge")
}

fn why(e: &BrepEdge) -> &'static str {
    LevelEdge::of(e, Point3::ZERO, ID).expect_err("refused")
}

fn left(m: &Piece, e: &LevelEdge, mm: f64) -> Option<f64> {
    prove(m, &[Allowed { edge: *e, mm }], &mut 100_000, &mut |_, _| ())
}

#[test]
fn an_edge_that_cannot_carry_a_ride_is_refused_by_reason() {
    let good = line([0.0, 0.0, 5.0], [10.0, 0.0, 5.0]);
    assert!(LevelEdge::of(&good, Point3::ZERO, ID).is_ok());
    assert!(why(&BrepEdge { seam: true, ..good.clone() }).contains("seam"));
    assert!(why(&BrepEdge { gap_mm: None, ..good.clone() }).contains("not measured"));
    assert!(why(&BrepEdge { gap_mm: Some(f64::NAN), ..good.clone() }).contains("not a length"));
    assert!(why(&BrepEdge { gap_mm: Some(-1.0), ..good.clone() }).contains("not a length"));
    assert!(why(&BrepEdge { curve: EdgeCurve::Other, ..good.clone() }).contains("no line or circle"));
    assert!(why(&BrepEdge { curve: EdgeCurve::Unread, ..good.clone() }).contains("no line or circle"));
    assert!(why(&line([0.0, 0.0, 5.0], [10.0, 0.0, 5.0015])).contains("not level"));
    assert!(LevelEdge::of(&line([0.0, 0.0, 5.0], [10.0, 0.0, 5.0008]), Point3::ZERO, ID).is_ok_and(|e| (e.off_level - 0.000_4).abs() < 1e-9), "counted");
    assert!(why(&line([0.0, 0.0, 0.0], [0.0, 0.0, 5.0])).contains("no length"));
    // A curve that does not run between the edge's vertices is a wrong row.
    assert!(why(&BrepEdge { ends: [[0.0, 0.0, 5.0], [10.0, 0.1, 5.0]], ..good }).contains("vertices"));
    let mut tilted = circle(4.0, 0.0, TAU);
    if let EdgeCurve::Circle { axis, .. } = &mut tilted.curve {
        *axis = [0.0, 0.001, 1.0];
    }
    assert!(why(&tilted).contains("tilted"));
    let mut lean = circle(40.0, 0.0, TAU);
    if let EdgeCurve::Circle { axis, .. } = &mut lean.curve {
        *axis = [0.0, 1e-4, 1.0];
    }
    assert!(why(&lean).contains("not level"), "a small lean on a large circle climbs 4 um");
}

#[test]
fn a_circle_seen_from_below_keeps_its_place() {
    // Turned half a turn about X: the axis points down, the arc is mirrored in Y.
    let e = circle(4.0, 0.3, 1.1);
    let flip = LevelEdge::of(&e, Point3::ZERO, [1.0, 0.0, 0.0, 0.0]).expect("level");
    for t in [0.3_f64, 0.8, 1.4] {
        assert!(flip.dist([4.0 * t.cos(), -4.0 * t.sin()]) < 1e-9, "t {t}");
    }
    assert!(flip.dist([4.0 * 0.8_f64.cos(), 4.0 * 0.8_f64.sin()]) > 1.0);
}

#[test]
fn the_walk_starts_and_stops_on_the_vertices_and_stays_on_the_curve() {
    let e = level(&circle(4.0, 0.3, -1.1));
    let sag = 0.000_25;
    let pts = e.walk(true, sag);
    assert!(pts.iter().all(|p| e.dist(*p) < 1e-9));
    for w in pts.windows(2) {
        let mid = [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0];
        assert!(e.dist(mid) <= sag + 1e-9);
        assert_eq!(e.forward(w[0], w[1]), Some(true), "anticlockwise");
    }
    let mut back = e.walk(false, sag);
    back.reverse();
    assert_eq!(pts, back);
    assert_eq!(e.forward([4.0, 0.0], [-4.0, 0.0001]), None, "half a turn fits both ways");
}

#[test]
fn a_ride_on_the_edge_is_proved_and_a_shifted_one_is_not() {
    let e = level(&line([0.0, 0.0, 5.0], [10.0, 0.0, 5.0]));
    let ride = |y: f64| Piece::Line { a: [0.0, y], b: [10.0, y] };
    assert!(left(&ride(0.0), &e, 0.005).is_some_and(|l| (l - 0.005).abs() < 1e-9));
    assert!(left(&ride(0.004), &e, 0.005).is_some_and(|l| (l - 0.001).abs() < 1e-9));
    assert_eq!(left(&ride(0.006), &e, 0.005), None);
    assert_eq!(left(&ride(0.0), &e, 0.0), None, "no allowance, no ride");
    // Past the end of the edge is off the edge.
    assert_eq!(left(&Piece::Line { a: [0.0, 0.0], b: [10.02, 0.0] }, &e, 0.005), None);
}

#[test]
fn a_chord_is_judged_by_its_belly_not_by_its_ends() {
    let e = level(&circle(4.0, 0.0, TAU));
    let chord = |half: f64| {
        let (c, s) = (4.0 * half.cos(), 4.0 * half.sin());
        Piece::Line { a: [c, -s], b: [c, s] }
    };
    let sag = |half: f64| 4.0 * (1.0 - half.cos());
    assert!(sag(0.04) < 0.005 && sag(0.06) > 0.005);
    assert!(left(&chord(0.04), &e, 0.005).is_some());
    assert_eq!(left(&chord(0.06), &e, 0.005), None, "both ends lie on the circle, the middle does not");
}

#[test]
fn an_arc_move_is_judged_over_its_whole_turn() {
    let e = level(&circle(4.0, 0.0, TAU));
    let half = |c: P2, r: f64| Piece::arc([c[0] + r, c[1]], [c[0] - r, c[1]], c, true).expect("arc");
    assert!(left(&half([0.0, 0.0], 4.0), &e, 0.005).is_some());
    assert!(left(&half([0.0, 0.0], 4.004), &e, 0.005).is_some());
    assert_eq!(left(&half([0.0, 0.0], 4.006), &e, 0.005), None);
    // Ends within 2 um, top 8 um out: a moved centre.
    assert_eq!(left(&half([0.0, 0.008], 4.0), &e, 0.005), None);
    // The other way round a quarter arc is three quarters of a circle that is not there.
    let q = level(&circle(4.0, 0.0, FRAC_PI_2));
    assert!(left(&Piece::arc([4.0, 0.0], [0.0, 4.0], [0.0, 0.0], true).expect("arc"), &q, 0.005).is_some());
    assert_eq!(left(&Piece::arc([4.0, 0.0], [0.0, 4.0], [0.0, 0.0], false).expect("arc"), &q, 0.005), None);
}

#[test]
fn an_arc_that_ends_off_its_start_radius_is_judged_with_that_ramp() {
    // The start stands 1000 mm from the centre, the end a few um more: an arc
    // from a point of the line with its centre far below.
    let e = level(&line([-5.0, 0.0, 5.0], [5.0, 0.0, 5.0]));
    let c = [0.0, -1000.0];
    let arc = |up: f64| Piece::arc([0.0, 0.0], [0.5, up], c, false).expect("arc");
    assert!(left(&arc(0.004), &e, 0.005).is_some());
    assert_eq!(left(&arc(0.006), &e, 0.005), None, "the end is 0.006 mm off the line");
}

#[test]
fn numbers_too_far_out_for_the_budget_prove_nothing() {
    let far = 1e15;
    let mut big = circle(4.0, 0.0, FRAC_PI_2);
    if let EdgeCurve::Circle { radius, .. } = &mut big.curve {
        *radius = far;
    }
    big.ends = [[far, 0.0, 5.0], [0.0, far, 5.0]];
    assert!(why(&big).contains("too far out"));
    assert!(why(&line([2e5, 0.0, 5.0], [2e5, 10.0, 5.0])).contains("too far out"));
    assert_eq!(Piece::arc([0.0, 0.0], [0.0, 1.0], [far, 0.0], true), None);
    assert!(Piece::arc([0.0, 0.0], [0.0, 1.0], [500.0, 0.5], true).is_some());
}

#[test]
fn a_ride_passes_from_edge_to_edge_and_never_across_a_hole_in_the_list() {
    let (a, b) = (level(&line([0.0, 0.0, 5.0], [5.0, 0.0, 5.0])), level(&line([5.0, 0.0, 5.0], [10.0, 0.0, 5.0])));
    let gone = level(&line([5.1, 0.0, 5.0], [10.0, 0.0, 5.0]));
    let ride = Piece::Line { a: [0.0, 0.0], b: [10.0, 0.0] };
    let all = |e: [LevelEdge; 2]| e.map(|edge| Allowed { edge, mm: 0.002 });
    assert!(prove(&ride, &all([a, b]), &mut 100_000, &mut |_, _| ()).is_some());
    assert_eq!(prove(&ride, &all([a, gone]), &mut 100_000, &mut |_, _| ()), None);
    assert_eq!(prove(&ride, &all([a, b]), &mut 3, &mut |_, _| ()), None, "a spent budget proves nothing");
}

#[test]
fn the_bound_is_never_under_a_dense_sample() {
    // Random-looking pieces near a quarter arc and its tangent line.
    let edges = [level(&circle(4.0, 0.0, FRAC_PI_2)), level(&line([0.0, 4.0, 5.0], [-6.0, 4.0, 5.0]))];
    let mut x = 0.37_f64;
    let mut next = || {
        x = (x * 997.13).fract();
        x
    };
    for _ in 0..400 {
        let p = |t: f64, s: f64| [(4.0 + s) * t.cos(), (4.0 + s) * t.sin()];
        let (a, b) = (p(next() * 2.0, next() * 0.02), p(next() * 2.0, next() * 0.02));
        let c = [next() * 0.5, next() * 0.5];
        for m in [Some(Piece::Line { a, b }), Piece::arc(a, b, c, next() > 0.5)].into_iter().flatten() {
            if matches!(m, Piece::Arc { turn, .. } if turn.abs() > FRAC_PI_2) {
                continue;
            }
            for e in &edges {
                let seen = (0..=500).map(|i| e.dist(m.at(f64::from(i) / 500.0))).fold(0.0, f64::max);
                assert!(e.farthest(&m) >= seen - 1e-9, "{m:?} on {e:?}: {} < {seen}", e.farthest(&m));
            }
        }
    }
}
