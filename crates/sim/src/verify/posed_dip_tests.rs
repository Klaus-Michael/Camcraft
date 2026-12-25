//! #8197: the support point of a leaning cutter against its brute-force
//! boundary, and the dip it reads into flat, round and hollow parts.
//! Provenance: our own checks of the support mapping in `posed_dip`.

use super::*;
use std::f64::consts::TAU;

const R: f64 = 3.0;
const FL: f64 = 15.0;
const DEEP: f64 = 0.05;

fn atom(z0: f64, z1: f64, prof: Prof) -> Atom {
    Atom { z0, z1, prof, cap: false, seat: false }
}

fn bull(cr: f64, top: f64) -> Vec<Atom> {
    if cr == 0.0 {
        return vec![atom(0.0, top, Prof::Flat(R))];
    }
    let mut v = vec![atom(0.0, cr.min(top), Prof::Bull { flat: R - cr, cr })];
    if top > cr {
        v.push(atom(cr, top, Prof::Flat(R)));
    }
    v
}

fn lean(t: f64) -> [f64; 3] {
    let t = t.to_radians();
    [0.0, -t.sin(), t.cos()]
}

fn along(q: Point3, n: [f64; 3]) -> f64 {
    q.x * n[0] + q.y * n[1] + q.z * n[2]
}

#[test]
fn the_support_point_is_the_deepest_point_of_the_swept_stack() {
    let fr = Frame::new(Point3::new(1.0, -2.0, 0.5), Some(lean(25.0)));
    let d = [0.7, -0.3, 0.4];
    // A whole corner, a square end, and a flute that ends inside its corner.
    for stack in [bull(0.0, FL), bull(0.02, FL), bull(1.0, FL), bull(2.5, 1.0)] {
        for i in 0..60 {
            let (a, h) = (i as f64 * 0.7, -0.98 + 1.96 * i as f64 / 59.0);
            let s = (1.0 - h * h).sqrt();
            let n = [s * a.cos(), s * a.sin(), h];
            let Some(q) = deepest(&fr, d, &stack, n) else { panic!("a flat or bull stack has a support") };
            let mut low = f64::INFINITY;
            for at in &stack {
                for k in 0..=200 {
                    let z = at.z0 + (at.z1 - at.z0) * k as f64 / 200.0;
                    for j in 0..360 {
                        let (c, r) = (TAU * j as f64 / 360.0, at.rho(z));
                        let p = [r * c.cos(), r * c.sin(), z];
                        for e in [[0.0; 3], d] {
                            let w = plus(fr.up(0.0), fr.end([p[0] + e[0], p[1] + e[1], p[2] + e[2]]));
                            low = low.min(along(w, n));
                        }
                    }
                }
            }
            let got = along(q, n);
            assert!(got <= low + 1e-9 && got >= low - 1e-3, "n {n:?}: support {got}, brute {low}");
        }
    }
}

/// A prism along X over the section `s` (Y, Z), counter-clockwise seen
/// from +X, its ends closed by a fan about `hub`.
fn prism(s: &[[f64; 2]], hub: [f64; 2]) -> Vec<Triangle> {
    let p = |x: f64, q: [f64; 2]| Point3::new(x, q[0], q[1]);
    let mut out = Vec::new();
    for i in 0..s.len() {
        let (a, b) = (s[i], s[(i + 1) % s.len()]);
        out.push(Triangle::new(p(-20.0, a), p(20.0, b), p(20.0, a)));
        out.push(Triangle::new(p(-20.0, a), p(-20.0, b), p(20.0, b)));
        out.push(Triangle::new(p(20.0, a), p(20.0, b), p(20.0, hub)));
        out.push(Triangle::new(p(-20.0, b), p(-20.0, a), p(-20.0, hub)));
    }
    out
}

/// The square end at `t` degrees with its rim's lowest point at height `z`.
fn rim_at(t: f64, z: f64) -> Frame {
    let s = t.to_radians().sin();
    Frame::new(Point3::new(0.0, R * t.to_radians().cos(), z + R * s), Some(lean(t)))
}

fn reads(part: &[Triangle], fr: &Frame) -> bool {
    let Some(mut model) = SolidIndex::build(part) else { panic!("index") };
    dips(&mut model, fr, [0.0; 3], &bull(0.0, FL), DEEP)
}

#[test]
fn the_rim_is_judged_on_a_round_bar_too() {
    // A bar of radius 10 along X, 720 facets: its chords stand under 1e-4 mm
    // inside the circle. The rim touches the bar's top line at its lowest
    // point, where the surface is level.
    let ring: Vec<[f64; 2]> = (0..720).map(|i| TAU * (i as f64 + 0.5) / 720.0).map(|a| [10.0 * a.cos(), 10.0 * a.sin()]).collect();
    let bar = prism(&ring, [0.0, 0.0]);
    for t in [15.0, 45.0, 60.0] {
        assert!(reads(&bar, &rim_at(t, 10.0 - 1.05 * DEEP)), "lean {t}: 1.05 x the allowance is a dip");
        assert!(!reads(&bar, &rim_at(t, 10.0 - 0.95 * DEEP)), "lean {t}: 0.95 x the allowance is clean");
    }
}

#[test]
fn a_cutter_beside_or_over_the_part_reads_no_dip() {
    let block = prism(&[[-10.0, -10.0], [10.0, -10.0], [10.0, 0.0], [-10.0, 0.0]], [0.0, -5.0]);
    assert!(reads(&block, &rim_at(45.0, -0.06)), "the block's top is cut 0.06 deep");
    assert!(!reads(&block, &rim_at(45.0, 0.5)), "over the block");
    // Beside it: far under the plane of the top face, but not in the part.
    let aside = Frame::new(Point3::new(0.0, 25.0, -5.0), Some(lean(45.0)));
    assert!(!reads(&block, &aside), "beside the block");
}

#[test]
fn a_profile_without_a_support_or_a_facet_without_an_area_reads_nothing() {
    let cone = [atom(0.0, 2.0, Prof::Cone { k: 1.5, r: R })];
    let fr = rim_at(45.0, -1.0);
    assert!(deepest(&fr, [0.0; 3], &cone, [0.0, 0.0, 1.0]).is_none());
    let p = Point3::new(0.0, 0.0, 0.0);
    assert!(normal(&Triangle::new(p, p, p)).is_none());
    assert!(!reads(&[Triangle::new(p, p, p)], &fr));
}
