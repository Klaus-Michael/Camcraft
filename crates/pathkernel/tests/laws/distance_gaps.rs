//! #7646, law `distance_gaps`: the three gaps of the distance stage (step b1,
//! `docs/decisions/7646-distance-gaps.md`).
//!
//! 1. Control 3 (the T pocket, S X0 Y28, tool D8, leave 0.2): the stage gives its
//!    fronts. S sees the whole clearing region of the T (the flattened rounds of
//!    the two concave corners lie in the material), so the closed form is
//!    `g = |p - S|`, and the largest g is the distance of the far corner of the
//!    stem. The closed form is computed here, on its own, from the T.
//! 2. `g` has a value on a wall edge (the ends of the front pieces, the vertices
//!    and the middles of the edges).
//! 3. `g` is the true length on a shadow ray (the joint of two front pieces):
//!    front 10 of control 4 at (-8.287, -13.150) is 37.6, not 48.26.

use super::boundary_field::{S4, STEP, TOL, control4, p, pick, pocket};
use super::distance_field::{RHO0, input};
use super::finish_lap::t_pocket;
use camcraft_pathkernel::distance::{DistanceField, distance_field};
use camcraft_pathkernel::{KernelRegion, Point2};

const S3: (f64, f64) = (0.0, 28.0);
/// The tool radius 4 and the leave 0.2.
const INSET: f64 = 4.2;

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn run(r: &KernelRegion, at: Point2, first: f64) -> DistanceField {
    let v = distance_field(r, &pick(r, at, 3.0), &input(STEP, first)).unwrap();
    assert!(v.postable(), "the field is a done verdict");
    v.out().unwrap().clone()
}

fn field3() -> DistanceField {
    run(&pocket(t_pocket(), vec![]), p(S3.0, S3.1), RHO0)
}

fn field4() -> DistanceField {
    run(&control4(), p(S4.0, S4.1), RHO0)
}

/// The T of control 3 as its own polygon, to measure the clearing region against.
fn edges_of_t() -> Vec<[Point2; 2]> {
    let t = t_pocket();
    (0..t.len()).map(|k| [t[k], t[(k + 1) % t.len()]]).collect()
}

fn to_edge(q: Point2, [a, b]: [Point2; 2]) -> f64 {
    let (d, f) = ((b.x - a.x, b.y - a.y), (q.x - a.x, q.y - a.y));
    let u = ((f.0 * d.0 + f.1 * d.1) / (d.0 * d.0 + d.1 * d.1)).clamp(0.0, 1.0);
    (f.0 - u * d.0).hypot(f.1 - u * d.1)
}

/// True when `q` is inside the T by the parity of the crossings, and at least `INSET + margin` from each edge.
fn in_clearing_t(q: Point2, margin: f64) -> bool {
    let t = t_pocket();
    let inside =
        t.iter().zip(t.iter().cycle().skip(1)).filter(|(a, b)| (a.y > q.y) != (b.y > q.y) && q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y)).count() % 2
            == 1;
    inside && edges_of_t().into_iter().all(|e| to_edge(q, e) >= INSET + margin)
}

fn samples(n: usize) -> Vec<Point2> {
    let (mut seed, mut out) = (0x2545_f491_4f6c_dd1d_u64, Vec::new());
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    while out.len() < n {
        let q = p(-46.0 + 92.0 * next(), -46.0 + 92.0 * next());
        if in_clearing_t(q, 0.001) {
            out.push(q);
        }
    }
    out
}

#[test]
fn distance_gaps_control_3_t_pocket_gives_fronts_that_reach_the_whole_clearing_region() {
    let f = field3();
    let s = p(S3.0, S3.1);
    // The far corner of the clearing region of the T: the stem foot, 4.2 from the walls.
    let far = dist(s, p(10.8, -45.8));
    let n = ((far - RHO0) / STEP).floor() as usize + 1;
    assert_eq!(f.fronts().len(), n, "the fronts RHO0 .. up to the largest g {far}");
    for (k, front) in f.fronts().iter().enumerate() {
        assert!((front.rho() - (RHO0 + k as f64 * STEP)).abs() <= 1e-9, "front {k}: rho {}", front.rho());
        assert!(!front.branches().is_empty(), "front {k} has a branch");
    }
    let mut worst = (0.0_f64, s);
    for q in samples(10_000) {
        let Some(g) = f.g(q) else { panic!("g has no value at {q:?}, inside the clearing region") };
        if (g - dist(s, q)).abs() > worst.0 {
            worst = ((g - dist(s, q)).abs(), q);
        }
    }
    assert!(worst.0 <= TOL, "g is off the closed form by {} at {:?}", worst.0, worst.1);
    // The corner vertices of the flattened round at X10.8 Y20.0 are on the region: g is |p - S| there too.
    for q in [p(10.8, 20.0), p(-10.8, 20.0)] {
        assert!(f.g(q).is_some_and(|g| (g - dist(s, q)).abs() <= TOL), "g at {q:?}: {:?}", f.g(q));
    }
}

#[test]
fn distance_gaps_g_has_a_value_on_a_wall_edge() {
    // The T: the vertices and the middles of the walls of the clearing region, the closed form |p - S|.
    let r = pocket(t_pocket(), vec![]);
    let f = field3();
    let s = p(S3.0, S3.1);
    let mut n = 0;
    for l in r.planar().unwrap().center().loops() {
        let pts = l.points();
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            for q in [*a, p(0.5 * (a.x + b.x), 0.5 * (a.y + b.y)), p(0.25 * a.x + 0.75 * b.x, 0.25 * a.y + 0.75 * b.y)] {
                let g = f.g(q).unwrap_or_else(|| panic!("g has no value on the wall edge at {q:?}"));
                assert!((g - dist(s, q)).abs() <= TOL, "g {g} on the wall at {q:?}, |p - S| {}", dist(s, q));
                n += 1;
            }
        }
    }
    assert!(n > 100, "{n} wall points");
}

#[test]
fn distance_gaps_g_equals_rho_on_each_front_piece_of_control_4_ends_and_shadow_rays_included() {
    let f = field4();
    let (mut n, mut worst) = (0, (0.0_f64, p(0.0, 0.0)));
    for (k, front) in f.fronts().iter().enumerate() {
        for piece in front.branches().iter().flat_map(|b| b.pieces()) {
            for i in 0..=10 {
                let q = piece.point(f64::from(i) / 10.0);
                let g = f.g(q).unwrap_or_else(|| panic!("front {k}: g has no value at {q:?}"));
                if (g - front.rho()).abs() > worst.0 {
                    worst = ((g - front.rho()).abs(), q);
                }
                n += 1;
            }
        }
    }
    assert!(n > 100_000, "{n} points");
    assert!(worst.0 <= TOL, "g is off its front by {} at {:?}", worst.0, worst.1);
}

#[test]
fn distance_gaps_g_on_a_shadow_ray_is_the_true_length_not_a_longer_one() {
    // Front 10 of control 4 (rho 37.6): the joint of two pieces, where no root saw the point before.
    let f = field4();
    let q = p(-8.287_384_428_318_452, -13.150_390_259_815_506);
    let g = f.g(q).unwrap();
    assert!((f.fronts()[10].rho() - 37.6).abs() <= 1e-9);
    assert!((g - 37.6).abs() <= TOL, "g is {g} on the shadow ray, the front is 37.6 (it was 48.259)");
}
