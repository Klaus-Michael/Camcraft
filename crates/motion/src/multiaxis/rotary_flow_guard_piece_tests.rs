//! The sub-chord pins of the swept-ball guard (#7343). A chord of an
//! arc whose pose blends over the whole move is NOT bounded by the
//! drift between its own end poses: on a piece the normalized blend
//! runs ahead of the straight line between them, along the chord too.
//! The first pin is the counter-example the old law passed; the second
//! checks the new per-piece law against dense sampling on random chords.
//!
//! Provenance: our own hand-built arc, poses and facet; the bound is
//! elementary vector geometry (decision 7343). No vendor material.

use super::rotary_flow_guard::prove_path;
use super::rotary_flow_guard_sweep::{arc_dev, axis_drift, center, piece_drift, pose_at};
use super::rotary_flow_pass::{TOUCH, boxes_of};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::finishing3d::seg_tri;
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn add(a: Point3, b: Point3, s: f64) -> Point3 {
    p3(a.x + b.x * s, a.y + b.y * s, a.z + b.z * s)
}

fn unit(a: Point3) -> Point3 {
    let l = a.dot(a).sqrt();
    p3(a.x / l, a.y / l, a.z / l)
}

/// The distance from `q` to the segment `a -> b`, and its foot.
fn seg_dist(q: Point3, a: Point3, b: Point3) -> (f64, Point3) {
    let d = b - a;
    let t = ((q - a).dot(d) / d.dot(d)).clamp(0.0, 1.0);
    let foot = add(a, d, t);
    let e = q - foot;
    (e.dot(e).sqrt(), foot)
}

/// The ball center at fraction `u` of a move whose tip runs `tip(u)`
/// and whose pose blends `p0` into `p1`.
fn ball(tip: Point3, p0: [f64; 3], p1: [f64; 3], u: f64, r: f64) -> Point3 {
    center(tip, pose_at(p0, p1, u).expect("no pivot"), r)
}

#[test]
fn a_turning_arc_chord_past_its_end_pose_drift_is_refused() {
    // A 1/4 in ball on a 40 mm arc of radius 100 m (nearly straight, 4
    // chords at 1.3e-4, sagitta 1.25e-4), its pose turning 30 deg off
    // UP (oval move 643's turn) after a move that holds UP. On chord 4
    // the true ball center stands 0.4 um farther off its proof segment
    // than the old demand (end-pose drift + sagitta). A small facet set
    // inside that gap passes the old reads; the sampled sweep enters it.
    let (r, big, half) = (3.175, 100_000.0, 2e-4);
    let arc_at = |u: f64| {
        let a = -half + 2.0 * half * u;
        p3(big * a.cos() - big, big * a.sin(), 0.0)
    };
    let s30 = 30f64.to_radians();
    let (p0, p1) = ([0.0, 0.0, 1.0], [s30.sin(), 0.0, s30.cos()]);
    let arc = Move::new(MoveKind::Feed, arc_at(0.0), arc_at(1.0), Some(100.0))
        .with_arc(Point2::new(-big, 0.0), true)
        .attach_axis(Some(p1));
    let approach = Move::new(
        MoveKind::Plunge,
        add(arc_at(0.0), p3(0.0, 0.0, 10.0), 1.0),
        arc_at(0.0),
        None,
    )
    .attach_axis(Some(p0));
    let tol = 1.3e-4;
    let segs = arc.segments3(tol);
    assert_eq!(segs.len(), 4, "the pin wants four chords");
    let sag = arc_dev(&arc, 4, false);
    // The worst excess of the true center over the old demand, sampled.
    let (mut excess, mut worst, mut foot) = (f64::NEG_INFINITY, arc_at(0.0), arc_at(0.0));
    let mut old_need = Vec::new();
    for (j, &(a, b)) in segs.iter().enumerate() {
        let (t0, t1) = (j as f64 / 4.0, (j + 1) as f64 / 4.0);
        let (pa, pb) = (
            pose_at(p0, p1, t0).expect("blend"),
            pose_at(p0, p1, t1).expect("blend"),
        );
        let (c0, c1) = (center(a, pa, r), center(b, pb, r));
        old_need.push((c0, c1, r - TOUCH + axis_drift(pa, pb, r) + sag));
        for k in 0..=4000 {
            let u = t0 + (t1 - t0) * k as f64 / 4000.0;
            let q = ball(arc_at(u), p0, p1, u, r);
            let (d, f) = seg_dist(q, c0, c1);
            if d - axis_drift(pa, pb, r) - sag > excess {
                (excess, worst, foot) = (d - axis_drift(pa, pb, r) - sag, q, f);
            }
        }
    }
    assert!(
        excess > 3e-4,
        "the old demand under-states the sweep by {excess:.2e} mm"
    );
    // A small facet square to the excess, `eta` inside the gap.
    let eta = excess / 2.0;
    let m = unit(worst - foot);
    let f = add(worst, m, r - TOUCH - eta);
    let e1 = unit(m.cross(p3(0.0, 1.0, 0.0)));
    let e2 = m.cross(e1);
    let s = 1e-3;
    let facet = Triangle::new(
        add(f, e1, s),
        add(add(f, e1, -s / 2.0), e2, s * 0.866),
        add(add(f, e1, -s / 2.0), e2, -s * 0.866),
    );
    let facets = vec![facet];
    let boxes = boxes_of(&facets);
    // The old proof's reads: every chord clears its old demand.
    for &(c0, c1, need) in &old_need {
        let got = super::rotary_flow_guard::seg_clearance(c0, c1, &facets, &boxes, need + 1e-6);
        assert!(
            got >= need,
            "the old proof reads {got:.7} against {need:.7}"
        );
    }
    // The true sweep, sampled densely, enters the ball's clearance.
    let true_min = (0..=16_000)
        .map(|k| {
            let u = k as f64 / 16_000.0;
            let q = ball(arc_at(u), p0, p1, u, r);
            seg_tri(q, q, &facet)
        })
        .fold(f64::INFINITY, f64::min);
    assert!(
        true_min < r - TOUCH,
        "the sweep stands {true_min:.7} off the facet"
    );
    // The per-piece law refuses it, by name.
    let path = Toolpath {
        moves: vec![approach, arc],
        ..Toolpath::default()
    };
    let err = prove_path("Rotary Flow", &path, &facets, &boxes, r, tol)
        .expect_err("a turning chord's true sweep must be demanded");
    assert!(err.to_string().contains("(a feed move)"), "{err}");
}

/// A small xorshift: the property test is deterministic.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn signed(&mut self) -> f64 {
        2.0 * self.next() - 1.0
    }
    fn unit(&mut self) -> [f64; 3] {
        let v = unit(p3(self.signed(), self.signed(), self.signed()));
        [v.x, v.y, v.z]
    }
}

#[test]
fn the_piece_bound_covers_the_sampled_sweep_of_random_chords() {
    // Random unit poses up to 170 deg apart, 1..=8 pieces and random
    // straight tip lines: on every piece the ball center stays within
    // `piece_drift` of the segment between its two read ends. The old
    // end-pose drift fails somewhere in the same draw, so the test
    // tells the two laws apart.
    let r = 3.175;
    let mut rng = Rng(0x7343_9e37_79b9_7f4a);
    let (mut old_short, mut worst) = (0usize, 0.0f64);
    for _ in 0..1500 {
        let p0 = rng.unit();
        let mut p1 = rng.unit();
        let c: f64 = (0..3).map(|i| p0[i] * p1[i]).sum();
        if c < -0.996 {
            p1 = [-p1[0], -p1[1], -p1[2]];
        }
        let k = 1 + (rng.next() * 8.0) as usize;
        let a = p3(
            10.0 * rng.signed(),
            10.0 * rng.signed(),
            10.0 * rng.signed(),
        );
        let d = p3(
            10.0 * rng.signed(),
            10.0 * rng.signed(),
            10.0 * rng.signed(),
        );
        for j in 0..k {
            let (t0, t1) = (j as f64 / k as f64, (j + 1) as f64 / k as f64);
            let (c0, c1) = (
                ball(add(a, d, t0), p0, p1, t0, r),
                ball(add(a, d, t1), p0, p1, t1, r),
            );
            let dev = (0..=400)
                .map(|s| {
                    let u = t0 + (t1 - t0) * s as f64 / 400.0;
                    seg_dist(ball(add(a, d, u), p0, p1, u, r), c0, c1).0
                })
                .fold(0.0, f64::max);
            let bound = piece_drift(p0, p1, t0, t1, r);
            assert!(
                bound >= dev - 1e-12,
                "k {k} piece {j}: bound {bound:.3e} under the sweep {dev:.3e}"
            );
            worst = worst.max(dev / bound.max(1e-300));
            let pa = pose_at(p0, p1, t0).expect("blend");
            let pb = pose_at(p0, p1, t1).expect("blend");
            old_short += usize::from(axis_drift(pa, pb, r) < dev - 1e-12);
        }
    }
    assert!(old_short > 0, "the draw must catch the old law short");
    assert!(
        worst > 0.5,
        "the bound must stay near the sweep: worst ratio {worst:.3}"
    );
}

#[test]
fn a_whole_move_keeps_the_exact_end_pose_drift() {
    // One piece over the whole blend: the old law is exact, and the
    // piece law returns it unchanged - the guard never asks more there.
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let (p0, p1) = ([0.0, 0.0, 1.0], [s, 0.0, s]);
    assert!((piece_drift(p0, p1, 0.0, 1.0, 2.0) - axis_drift(p0, p1, 2.0)).abs() < 1e-15);
    assert!((piece_drift(p0, p0, 0.25, 0.5, 2.0) - axis_drift(p0, p0, 2.0)).abs() < 1e-15);
}
