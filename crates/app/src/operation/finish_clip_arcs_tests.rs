//! #8105: the clip keeps arcs as arcs. Exact geometry on small moves.
//! Provenance: our own fixtures.

use super::super::{clip_path, lerp, runs};
use crate::finishing3d::{FinishPattern, Finish3DParams, GapLink};
use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Loop;

fn region(pts: &[(f64, f64)]) -> Region {
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("region")
}

fn half_plane(y: f64) -> Region {
    region(&[(-50.0, -50.0), (50.0, -50.0), (50.0, y), (-50.0, y)])
}

fn arc(a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64), ccw: bool) -> Move {
    let p = |q: (f64, f64, f64)| Point3::new(q.0, q.1, q.2);
    Move::new(MoveKind::Feed, p(a), p(b), Some(500.0)).with_arc(Point2::new(c.0, c.1), ccw)
}

fn cut(m: &Move, allow: &Region) -> Vec<Move> {
    pieces(&Edges::of(allow), allow, m, 0.05)
}

/// The largest distance of a piece from the circle of `m` (radius read
/// evenly between the ends), over its own true curve.
fn off_circle(piece: &Move, r: f64, c: (f64, f64)) -> f64 {
    let pts = piece.segments3(1e-7).into_iter().flat_map(|(a, b)| [a, b]);
    pts.map(|p| ((p.x - c.0).hypot(p.y - c.1) - r).abs()).fold(0.0, f64::max)
}

#[test]
fn a_crossing_arc_is_cut_on_the_outline_and_stays_on_its_circle() {
    // A half turn of radius 5 rising 1 mm, cut by y = 3: two pieces, both senses.
    for ccw in [true, false] {
        let (a, b) = if ccw { ((5.0, 0.0, 1.0), (-5.0, 0.0, 2.0)) } else { ((-5.0, 0.0, 1.0), (5.0, 0.0, 2.0)) };
        let m = arc(a, b, (0.0, 0.0), ccw);
        let got = cut(&m, &half_plane(3.0));
        assert_eq!(got.len(), 2, "{got:?}");
        for p in &got {
            assert_eq!(p.arc, m.arc, "the same centre and sense");
            assert!(off_circle(p, 5.0, (0.0, 0.0)) < 1e-6);
        }
        assert_eq!((got[0].from, got[1].to), (m.from, m.to), "the move's own ends to the bit");
        let sign = if ccw { 1.0 } else { -1.0 };
        assert!((got[0].to.x - 4.0 * sign).abs() < 1e-9 && (got[0].to.y - 3.0).abs() < 1e-9, "{:?}", got[0].to);
        assert!((got[1].from.x + 4.0 * sign).abs() < 1e-9 && (got[1].from.y - 3.0).abs() < 1e-9);
        // The height runs with the sweep: asin(3/5) of the half turn.
        let share = (3.0_f64 / 5.0).asin() / std::f64::consts::PI;
        assert!((got[0].to.z - (1.0 + share)).abs() < 1e-9 && (got[1].from.z - (2.0 - share)).abs() < 1e-9);
    }
}

#[test]
fn an_arc_that_no_edge_crosses_is_kept_or_dropped_whole() {
    let m = arc((5.0, 0.0, 1.0), (-5.0, 0.0, 1.0), (0.0, 0.0), true);
    assert_eq!(cut(&m, &half_plane(6.0)), vec![m], "whole, bit for bit");
    assert!(cut(&m, &half_plane(-1.0)).is_empty());
    // Both ends outside, the crown inside a box: one piece over the top.
    let got = cut(&m, &region(&[(-3.0, 1.0), (3.0, 1.0), (3.0, 9.0), (-3.0, 9.0)]));
    assert_eq!(got.len(), 1, "{got:?}");
    assert!((got[0].from.x - 3.0).abs() < 1e-9 && (got[0].to.x + 3.0).abs() < 1e-9 && got[0].arc.is_some());
}

#[test]
fn an_arc_on_the_round_corner_of_the_area_is_kept_whole() {
    // The clip area of a square part is its outline grown by the radius; the
    // rings ride exactly on the round corner that the outline flattens.
    let r = 1.5875;
    let allow = region(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]).offset(r).expect("offset");
    let m = arc((20.0 + r, 20.0, 1.0), (20.0, 20.0 + r, 1.0), (20.0, 20.0), true);
    assert_eq!(cut(&m, &allow), vec![m]);
    // A tenth of a millimetre further out is outside.
    let far = r + 0.1;
    assert!(cut(&arc((20.0 + far, 20.0, 1.0), (20.0, 20.0 + far, 1.0), (20.0, 20.0), true), &allow).is_empty());
}

#[test]
fn random_arcs_keep_exactly_the_part_inside() {
    // A concave outline with a hole; every point of every arc is kept or
    // dropped as the area says, but for the slack at the outline.
    let mut allow = region(&[(-9.0, -9.0), (9.0, -9.0), (9.0, 2.0), (1.0, 2.0), (1.0, 9.0), (-9.0, 9.0)]);
    allow = allow.difference(&region(&[(-5.0, -5.0), (-1.0, -5.0), (-1.0, -1.0), (-5.0, -1.0)])).expect("hole");
    let edges = Edges::of(&allow);
    let mut seed = 8105_u64;
    let mut rnd = move |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        lo + (hi - lo) * ((seed >> 33) as f64 / (1_u64 << 31) as f64)
    };
    let mut cuts = 0;
    for _ in 0..3000 {
        let (cx, cy, r) = (rnd(-10.0, 10.0), rnd(-10.0, 10.0), rnd(0.2, 9.0));
        let (a0, d) = (rnd(0.0, TAU), rnd(0.05, 6.2) * if rnd(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 });
        // The centre a lattice step off, as a fitted ring's is.
        let end = |t: f64| (cx + r * t.cos(), cy + r * t.sin(), 1.0);
        let m = arc(end(a0), end(a0 + d), (cx + 4e-7, cy), d > 0.0);
        let turn = Turn::of(&m).expect("an arc");
        let got = pieces(&edges, &allow, &m, 0.05);
        cuts += got.len();
        let spans: Vec<(f64, f64)> = got
            .iter()
            .map(|p| {
                assert!(off_circle(p, r, (cx, cy)) < 2e-6, "a piece left its circle");
                let at = |q: Point3| ((((q.y - m.arc.map_or(0.0, |a| a.center.y)).atan2(q.x - m.arc.map_or(0.0, |a| a.center.x))) - turn.a0) * d.signum()).rem_euclid(TAU) / turn.d.abs();
                (if p.from == m.from { 0.0 } else { at(p.from) }, if p.to == m.to { 1.0 } else { at(p.to) })
            })
            .collect();
        for k in 0..200 {
            let u = (f64::from(k) + 0.5) / 200.0;
            let p = turn.at(u);
            let q = Point2::new(p.x, p.y);
            if edges.segs.iter().any(|(a, b)| off_segment(q, *a, *b) < 2.0 * SLACK_MAX) {
                continue;
            }
            assert_eq!(spans.iter().any(|(a, b)| *a <= u && u <= *b), allow.contains(q), "at {q:?} of {m:?}: {spans:?}");
        }
    }
    assert!(cuts > 1500, "the case cuts arcs: {cuts}");
}

#[test]
fn straight_moves_clip_as_before_and_an_arc_run_stays_one_chain() {
    let allow = half_plane(3.0);
    let line = Move::new(MoveKind::Feed, Point3::new(-9.0, 0.0, 1.0), Point3::new(5.0, 0.0, 1.0), Some(500.0));
    let first = arc((5.0, 0.0, 1.0), (0.0, -5.0, 1.0), (0.0, 0.0), false);
    let second = arc((0.0, -5.0, 1.0), (-5.0, 0.0, 1.0), (0.0, 0.0), false);
    let path = Toolpath::new(vec![line, first, second]);
    assert_eq!(runs(&path, &allow, 0.05), vec![vec![line, first, second]]);
    // Also where the run starts on an arc: the clip once chorded it there.
    let path = Toolpath::new(vec![first, second]);
    assert_eq!(runs(&path, &allow, 0.05), vec![vec![first, second]]);
}

#[test]
fn a_ramped_re_entry_over_an_arc_stays_over_the_arc() {
    // A tool that may not plunge slides in along the kept arc from the
    // solid's top: its legs stand over the arc, not over a coarse chord.
    let fp = Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Waterline,
        stepover: None,
        tool_diameter: 6.0,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 30.0,
        retract_z: None,
        top_z: 10.0,
        bottom_z: 0.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: true,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: true,
    };
    let m = arc((5.0, 0.0, 1.0), (-5.0, 0.0, 1.0), (0.0, 0.0), true);
    let t = clip_path(Toolpath::new(vec![m]), &half_plane(9.0), &fp, 4.0).expect("clipped");
    let legs: Vec<&Move> = t.moves.iter().filter(|q| q.kind == MoveKind::Feed && q.arc.is_none()).collect();
    assert!(legs.len() > 3, "the ramp follows the arc: {:?}", t.moves);
    for q in legs {
        let mid = lerp(q.from, q.to, 0.5);
        assert!(5.0 - mid.x.hypot(mid.y) <= ARC_TOL + 1e-9, "a leg stands {} mm inside the arc", 5.0 - mid.x.hypot(mid.y));
    }
}
