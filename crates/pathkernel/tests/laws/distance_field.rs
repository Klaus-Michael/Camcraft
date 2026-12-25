//! #4895 step b1, law `distance_field`: the island-aware distance field
//! stage (`docs/design/path-kernel-k0-rev3.md` 4.2). Control 4 against the
//! closed form within 0.001 at 10 000 sample points; a fast-marching grid of
//! 0.1 mm as an independent check within 0.15; the fronts 1.6 apart within
//! 0.001. The closed form is computed here, on its own, from the two circles
//! of control 4: `|p - S|` where S sees p, else `T + 19.2 w + L` on the
//! shorter side of the pin (design 4.2).
//!
//! Exact and sampled: g of the stage is exact on the clearing region that it
//! gets (the flattened circles); the law samples it at points, and samples
//! each exact front piece at points.

use super::boundary_field::{S4, STEP, TOL, control4, p, pick, pocket, poly};
use super::distance_grid::march;
use camcraft_pathkernel::distance::{About, DistInput, DistanceField, End, Piece, distance_field};
use camcraft_pathkernel::{KernelRegion, Point2};
use std::f64::consts::TAU;
use std::sync::OnceLock;

/// The first front of control 4 (design 6.4: rho = 21.6 .. , step 1.6).
pub(super) const RHO0: f64 = 21.6;
const PIN: (f64, f64) = (0.0, 5.0);
const R_PIN: f64 = 19.2;
const R_OUT: f64 = 45.8;

pub(super) fn input(step: f64, first: f64) -> DistInput {
    DistInput::new(step, first, TOL).unwrap()
}

pub(super) fn run(r: &KernelRegion, at: Point2, step: f64, first: f64) -> DistanceField {
    let v = distance_field(r, &pick(r, at, 3.0), &input(step, first)).unwrap();
    assert!(v.postable(), "the field is a done verdict");
    v.out().unwrap().clone()
}

/// The field of control 4, built one time for the tests of this file.
fn field4() -> &'static DistanceField {
    static F: OnceLock<DistanceField> = OnceLock::new();
    F.get_or_init(|| run(&control4(), p(S4.0, S4.1), STEP, RHO0))
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn in_annulus(q: Point2) -> bool {
    q.x.hypot(q.y) <= R_OUT && dist(q, p(PIN.0, PIN.1)) >= R_PIN
}

/// The closed form of control 4 (design 4.2, the three forms).
fn closed_4(q: Point2) -> f64 {
    let (s, c) = (p(S4.0, S4.1), p(PIN.0, PIN.1));
    let len = dist(q, s);
    // A wall point of the flattened pin lies up to its flattening inside the circle.
    let (d, e) = (dist(s, c), dist(q, c).max(R_PIN));
    let (a1, a2) = ((R_PIN / d).acos(), (R_PIN / e).acos());
    let turn = ((q.y - c.y).atan2(q.x - c.x) - (s.y - c.y).atan2(s.x - c.x)).rem_euclid(TAU);
    let dphi = turn.min(TAU - turn);
    // S sees q when the angle at the pin centre is within the two tangents.
    if dphi <= a1 + a2 {
        return len;
    }
    let (tan_s, tan_q) = ((d * d - R_PIN * R_PIN).sqrt(), (e * e - R_PIN * R_PIN).sqrt());
    tan_s + R_PIN * (dphi - a1 - a2) + tan_q
}

/// 10 000 points of the control 4 clearing region, from a fixed sequence.
fn samples(f: &DistanceField) -> Vec<Point2> {
    let (mut seed, mut out) = (0x2545_f491_4f6c_dd1d_u64, Vec::new());
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    while out.len() < 10_000 {
        let q = p(-R_OUT + 2.0 * R_OUT * next(), -R_OUT + 2.0 * R_OUT * next());
        if in_annulus(q) && f.g(q).is_some() {
            out.push(q);
        }
    }
    out
}

/// The largest g of control 4: on the outer wall, on the line from S
/// through the pin centre (the cut locus).
fn largest_4() -> f64 {
    let (s, c) = (p(S4.0, S4.1), p(PIN.0, PIN.1));
    let d = dist(s, c);
    let u = p((c.x - s.x) / d, (c.y - s.y) / d);
    let b = s.x * u.x + s.y * u.y;
    let t = -b + (b * b - (s.x * s.x + s.y * s.y - R_OUT * R_OUT)).sqrt();
    closed_4(p(s.x + t * u.x, s.y + t * u.y))
}

#[test]
fn distance_field_control_4_matches_the_closed_form_at_10000_points() {
    let f = field4();
    let mut worst = (0.0_f64, p(0.0, 0.0));
    for q in samples(f) {
        let off = (f.g(q).unwrap() - closed_4(q)).abs();
        if off > worst.0 {
            worst = (off, q);
        }
    }
    assert!(worst.0 <= TOL, "g is off the closed form by {} at {:?}", worst.0, worst.1);
    assert!(f.g(p(0.0, 5.0)).is_none() && f.g(p(50.0, 0.0)).is_none(), "no g inside the pin or outside the pocket");
    assert!(f.g(f.at()).is_some_and(|v| v.abs() <= 1e-12), "g(S) = 0");
}

/// The largest difference of a grid of spacing `h` from the field over
/// the nodes of a 1 mm lattice away from the walls; `seen` keeps only the
/// nodes that S sees. Also the count of nodes.
fn grid_off(f: &DistanceField, h: f64, seen: bool) -> (f64, usize, Point2) {
    let step = (1.0 / h).round() as usize;
    let grid = march(in_annulus, f.at(), -46.0, -46.0, h, (92.0 / h).round() as usize + 1, 1.0);
    let (mut worst, mut count, mut at) = (0.0_f64, 0, p(0.0, 0.0));
    for i in (0..grid.n).step_by(step) {
        for j in (0..grid.n).step_by(step) {
            let q = grid.node(i, j);
            if !grid.deep(i, j) || (seen && closed_4(q) != dist(q, f.at())) {
                continue;
            }
            let Some(g) = f.g(q) else { continue };
            let off = (grid.vals[i * grid.n + j] - g).abs();
            if off > worst {
                (worst, at) = (off, q);
            }
            count += 1;
        }
    }
    (worst, count, at)
}

#[test]
fn distance_field_control_4_agrees_with_a_fast_marching_grid() {
    // The grid of 0.1 of design 4.2, where S sees the node: its own error
    // there is about 0.02. In the shadow of the pin its staircase wall
    // costs it 0.27 (first order: 0.13 at 0.05), so the whole region is
    // checked on a grid of 0.05 (`docs/decisions/4895-b1-distance-field.md`).
    let f = field4();
    for (h, seen, least) in [(0.1, true, 1500), (0.05, false, 3000)] {
        let (worst, count, at) = grid_off(f, h, seen);
        assert!(count > least, "grid {h}: {count} nodes compared");
        assert!(worst <= 0.15, "grid {h}: the grid and the field differ by {worst} at {at:?}");
    }
}

/// The distance from `q` to the exact arc of `c`.
fn to_piece(q: Point2, c: &Piece) -> f64 {
    let a = (q.y - c.centre().y).atan2(q.x - c.centre().x);
    let (lo, sweep) = if c.sweep() >= 0.0 { (c.start(), c.sweep()) } else { (c.start() + c.sweep(), -c.sweep()) };
    if (a - lo).rem_euclid(TAU) <= sweep { (dist(q, c.centre()) - c.radius()).abs() } else { dist(q, c.point(0.0)).min(dist(q, c.point(1.0))) }
}

#[test]
fn distance_field_control_4_fronts_are_exact_and_one_step_apart() {
    let f = field4();
    let n = ((largest_4() - RHO0) / STEP).floor() as usize + 1;
    assert_eq!(f.fronts().len(), n, "the fronts rho0 .. up to the largest g {}", largest_4());
    let clearing = control4();
    let clearing = clearing.planar().unwrap().center();
    let mut stepped = 0;
    for (k, front) in f.fronts().iter().enumerate() {
        assert!((front.rho() - (RHO0 + k as f64 * STEP)).abs() <= 1e-9, "front {k}: rho {}", front.rho());
        let next = f.fronts().get(k + 1);
        for piece in front.branches().iter().flat_map(|b| b.pieces()) {
            assert!(piece.radius() > 0.0 && piece.sweep() != 0.0, "front {k}: {piece:?}");
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let q = piece.point(t);
                assert!((closed_4(q) - front.rho()).abs() <= TOL, "front {k}: g {} at {q:?} for rho {}", closed_4(q), front.rho());
                let on_wall = q.x.hypot(q.y) <= R_OUT + TOL && dist(q, p(PIN.0, PIN.1)) >= R_PIN - TOL;
                assert!(clearing.contains(q) || on_wall, "front {k}: {q:?} outside the clearing region");
                // One step along the gradient (away from the centre of the piece).
                let u = p((q.x - piece.centre().x) / piece.radius(), (q.y - piece.centre().y) / piece.radius());
                let ahead = p(q.x + STEP * u.x, q.y + STEP * u.y);
                // A step that crosses the cut locus meets the other branch first.
                let same_path = (closed_4(ahead) - front.rho() - STEP).abs() <= TOL;
                let inside = (1..=16).all(|i| in_annulus(p(q.x + STEP * u.x * f64::from(i) / 16.0, q.y + STEP * u.y * f64::from(i) / 16.0)));
                if let (Some(nf), true, 0.1..=0.9) = (next, same_path && inside && clearing.contains(ahead), t) {
                    let gap = nf.branches().iter().flat_map(|b| b.pieces()).map(|c| to_piece(ahead, c)).fold(f64::INFINITY, f64::min);
                    assert!(gap <= TOL, "front {k}: the next front is not 1.6 along the gradient from {q:?} (off by {gap})");
                    stepped += 1;
                }
            }
        }
    }
    assert!(stepped > 1000, "{stepped} steps checked");
}

#[test]
fn distance_field_control_4_splits_each_front_at_the_pin_into_two_tangent_branches() {
    let f = field4();
    let (s, c) = (f.at(), p(PIN.0, PIN.1));
    let mut cut = 0;
    let mut kinds = [false; 2];
    for front in f.fronts() {
        assert_eq!(front.branches().len(), 2, "rho {}: two branches, one on each side of the pin", front.rho());
        for b in front.branches() {
            let ends = b.ends().expect("an open branch");
            cut += ends.iter().filter(|e| **e == End::CutLocus).count();
            for w in b.pieces().windows(2) {
                let (a, z) = (w[0].point(1.0), w[1].point(0.0));
                assert!(dist(a, z) <= 1e-6, "rho {}: a gap between pieces", front.rho());
                let ta = (w[0].start() + w[0].sweep()).sin_cos();
                let tz = w[1].start().sin_cos();
                let cross = ta.1 * tz.0 - ta.0 * tz.1;
                assert!(cross.abs() <= 1e-6, "rho {}: the pieces join with a break of {cross}", front.rho());
            }
            for piece in b.pieces() {
                kinds[usize::from(piece.about() == About::Vertex)] = true;
            }
        }
    }
    assert!(kinds[0] && kinds[1], "arcs about S and about the pin vertices (the involute)");
    assert!(cut >= 2, "the two branches meet at the cut locus");
    // The cut locus of control 4: the line from S through the pin centre, beyond the pin.
    let u = p((c.x - s.x) / dist(s, c), (c.y - s.y) / dist(s, c));
    for q in f.cut_points() {
        let off = ((q.x - c.x) * u.y - (q.y - c.y) * u.x).abs();
        assert!(off <= TOL && (q.x - c.x) * u.x + (q.y - c.y) * u.y > R_PIN, "a cut point {q:?} off the line by {off}");
    }
}

#[test]
fn distance_field_without_an_island_is_the_straight_distance() {
    let r = pocket(poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)]), vec![]);
    let at = p(3.0, -2.0);
    let f = run(&r, at, STEP, 4.0);
    for q in [p(10.0, 10.0), p(-15.0, 15.0), p(0.0, 0.0), p(15.0, -15.0)] {
        assert!((f.g(q).unwrap() - dist(q, at)).abs() <= 1e-9, "{q:?}");
    }
    assert!(!f.fronts().is_empty());
    for front in f.fronts() {
        for b in front.branches() {
            assert!(b.pieces().iter().all(|c| c.about() == About::Seed && dist(c.centre(), at) <= 1e-12));
            assert!(b.ends().is_none_or(|e| e == [End::Wall, End::Wall]), "rho {}: {:?}", front.rho(), b.ends());
        }
    }
    // Rho 4 and 5.6 lie inside the square: one closed circle each.
    assert!(f.fronts()[..2].iter().all(|fr| fr.branches().len() == 1 && fr.branches()[0].ends().is_none()));
    let full: f64 = f.fronts()[0].branches()[0].pieces().iter().map(|c| c.sweep().abs()).sum();
    assert!((full - TAU).abs() <= 1e-9, "a full circle, sweep {full}");
}

#[test]
fn distance_field_is_pure() {
    let r = control4();
    let at = p(S4.0, S4.1);
    assert_eq!(run(&r, at, 6.4, 40.0), run(&r, at, 6.4, 40.0));
}
