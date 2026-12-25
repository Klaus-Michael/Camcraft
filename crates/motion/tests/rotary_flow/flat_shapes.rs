//! The flat-face pose law of Rotary Flow (#7344) through the kernel on
//! shapes the #7380 reviews probed: a groove across a flat, and two
//! overlapping shells (a multi-body mesh never booleaned) whose flat
//! edges cross. Every feed whose pose leaves the radial must stand
//! where the mesh's own section of the flat's plane exists, and every
//! held feed's contact must lie on that section - read from the facets,
//! never from the planner.
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_flat,
//! rotary_flow_flat_face) on this crate's own fixtures.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::{AxisControl, rotary_flow};

use crate::fixture::*;

/// The ball: 1/4 in.
const D: f64 = 6.35;
const N: usize = 240;

/// A circle of radius `rr` cut by y = `h`, its x clipped to `c`.
fn ring(rr: f64, h: f64, c: f64) -> Vec<(f64, f64)> {
    (0..N)
        .map(|k| {
            let t = std::f64::consts::TAU * k as f64 / N as f64;
            ((rr * t.cos()).min(c), (rr * t.sin()).min(h))
        })
        .collect()
}

/// Consecutive rings lofted into walls; degenerate facets dropped.
fn loft(rings: &[(f64, &Vec<(f64, f64)>)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    for w in rings.windows(2) {
        let ((z0, s0), (z1, s1)) = (w[0], w[1]);
        for k in 0..N {
            let j = (k + 1) % N;
            let (a0, b0, a1, b1) = (p3(s0[k].0, s0[k].1, z0), p3(s0[j].0, s0[j].1, z0), p3(s1[k].0, s1[k].1, z1), p3(s1[j].0, s1[j].1, z1));
            for t in [Triangle::new(a0, b0, b1), Triangle::new(a0, b1, a1)] {
                let n = (t.b - t.a).cross(t.c - t.a);
                if n.dot(n) > 1e-24 {
                    f.push(t);
                }
            }
        }
    }
    f
}

/// Plans a flow pass between two guide sections (closed, on the part),
/// proves it gouge-free, and checks every off-radial feed against the
/// mesh's own section of the plane y = `h`. Returns the held feeds.
fn plan_and_check(facets: &[Triangle], g0: (f64, &[(f64, f64)]), g1: (f64, &[(f64, f64)]), h: f64, last: f64) -> usize {
    let guide = |(z, s): (f64, &[(f64, f64)])| (0..=N).map(|k| p3(s[k % N].0, s[k % N].1, z)).collect::<Vec<_>>();
    let t = ball(D);
    let mut p = params(&t, Some(2.0));
    p.tolerance = 0.05;
    p.clearance = 40.0;
    let path: Toolpath = rotary_flow(&[guide(g0), guide(g1)], facets, &stated_axis(), &p, &AxisControl::default()).expect("the part plans and the guard proves it");
    let plane: Vec<&Triangle> = facets.iter().filter(|t| [t.a, t.b, t.c].iter().all(|v| (v.y - h).abs() < 1e-9)).collect();
    let section = |z: f64| {
        let mut xs = plane.iter().flat_map(|t| [(t.a, t.b), (t.b, t.c), (t.c, t.a)]).filter(|(p, q)| (p.z - z) * (q.z - z) <= 0.0 && (q.z - p.z).abs() > 1e-12);
        xs.try_fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (p, q)| {
            let x = p.x + (q.x - p.x) * (z - p.z) / (q.z - p.z);
            Some((a.min(x), b.max(x)))
        })
        .filter(|(a, b)| a <= b)
    };
    let r = 0.5 * D;
    let mut held = 0;
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        let a = m.axis.expect("a 4-axis pose");
        let c = p3(m.to.x + r * a[0], m.to.y + r * a[1], m.to.z + r * a[2]);
        let dev = (c.x * a[1] - c.y * a[0]).abs() / c.x.hypot(c.y);
        if dev <= 1e-9 && c.x * a[0] + c.y * a[1] > 0.0 {
            continue;
        }
        assert!(c.z <= last + 1e-9, "a feed at z {} poses off the radial past z {last}", c.z);
        let s = section(c.z).unwrap_or_else(|| panic!("a feed at z {} poses off the radial with no flat there", c.z));
        if (a[1] - 1.0).abs() < 1e-12 {
            held += 1;
            assert!(c.x >= s.0 - 1e-9 && c.x <= s.1 + 1e-9, "a held feed's contact x {} off the section {s:?} at z {}", c.x, c.z);
        }
    }
    no_gouge(&path, facets, r);
    no_swept_gouge(&path, facets, r);
    held
}

#[test]
fn a_groove_across_a_flat_keeps_the_radial_over_the_groove() {
    // A D flat y = 11 on R 15 over z 5 to 35 with a groove R 10 across
    // it over z 15 to 25 (a retaining-ring groove), on a bar z 0 to 40.
    // The flat holds over one piece (z 5 to 15) only.
    let (c, d, g) = (ring(15.0, 99.0, 99.0), ring(15.0, 11.0, 99.0), ring(10.0, 99.0, 99.0));
    let f = loft(&[(0.0, &c), (5.0, &c), (5.0, &d), (15.0, &d), (15.0, &g), (25.0, &g), (25.0, &d), (35.0, &d), (35.0, &c), (40.0, &c)]);
    assert!(plan_and_check(&f, (2.0, &c), (38.0, &c), 11.0, 15.0) > 0, "no feed holds the flat's pose");
}

#[test]
fn overlapping_shells_whose_flat_edges_cross_hold_only_on_the_face() {
    // Two D(20, y = 15) shells over z 0 to 10: one's right edge runs
    // x 13 to 5, the other's 5 to 13, so the face (their union) ends at
    // x 9 at z 5; both continue into a plain D over z 10 to 30. The
    // #7380 round-4 probe held x 12.99 there (35.45 degrees of lean).
    let (a0, a1, d) = (ring(20.0, 15.0, 13.0), ring(20.0, 15.0, 5.0), ring(20.0, 15.0, 99.0));
    let mut f = loft(&[(0.0, &a0), (10.0, &a1)]);
    f.extend(loft(&[(0.0, &a1), (10.0, &a0)]));
    f.extend(loft(&[(10.0, &d), (30.0, &d)]));
    plan_and_check(&f, (0.0, &a0), (29.0, &d), 15.0, 30.0);
}
