//! The flat-face law's shape pins (#7344, the #7380 reviews): a face
//! that narrows along the axis, a face with something standing over
//! its plane, a groove across it, and the frozen chord near a flat's
//! axial end.

use super::*;
use crate::multiaxis::rotary_flow_frame::{station_radial, tool_axis};
use crate::multiaxis::rotary_flow_unwrap::basis;

const PI: f64 = std::f64::consts::PI;
const R: f64 = 3.175;
const TOL: f64 = 0.01;
const N: usize = 240;

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn ax() -> Axis {
    Axis { origin: Point3::ZERO, dir: p3(0.0, 0.0, 1.0) }
}

fn framed(facets: &[Triangle]) -> Basis {
    let mut b = basis(&ax()).unwrap();
    b.flats = FlatLaw::of(facets, &ax(), &b, R, TOL, &AxisControl::default());
    b
}

/// A circle of radius `rr` cut by the plane y = `h` (counter-clockwise).
fn d_section(rr: f64, h: f64) -> Vec<(f64, f64)> {
    (0..N)
        .map(|k| {
            let t = 2.0 * PI * k as f64 / N as f64;
            (rr * t.cos(), (rr * t.sin()).min(h))
        })
        .collect()
}

/// Consecutive rings (one vertex count, counter-clockwise) lofted into
/// outward walls; degenerate facets dropped.
fn loft(rings: &[(f64, Vec<(f64, f64)>)]) -> Vec<Triangle> {
    let mut f = Vec::new();
    for w in rings.windows(2) {
        let ((z0, s0), (z1, s1)) = (&w[0], &w[1]);
        for k in 0..s0.len() {
            let j = (k + 1) % s0.len();
            let (a0, b0, a1, b1) = (p3(s0[k].0, s0[k].1, *z0), p3(s0[j].0, s0[j].1, *z0), p3(s1[k].0, s1[k].1, *z1), p3(s1[j].0, s1[j].1, *z1));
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

/// Every station of a ring at `z`, radius `rho`, reads the radial.
fn radial_ring(b: &Basis, z: f64, rho: f64) {
    for k in 0..3600 {
        let t = 2.0 * PI * k as f64 / 3600.0;
        let w = p3(rho * t.cos(), rho * t.sin(), z);
        assert_eq!(tool_axis(&ax(), b, w), station_radial(&ax(), b, w), "z {z}, azimuth {t}");
    }
}

/// Every flat of `b` holds only where the mesh's own section of its
/// plane covers its held span: at 200 axial stations over its extent,
/// the facets on the plane (read from the mesh, never from a formula)
/// cross the station from `lo` to `hi` on the centre line.
fn covers(facets: &[Triangle], b: &Basis) {
    for f in b.flats.iter().flat_map(|l| &l.flats) {
        let n = p3(f.pose[0], f.pose[1], f.pose[2]);
        // The plane: the farthest facet facing along the pose.
        let faces = |t: &&Triangle| {
            let m = (t.b - t.a).cross(t.c - t.a);
            m.dot(n) > (1.0 - 1e-9) * m.dot(m).sqrt()
        };
        let h = facets.iter().filter(faces).map(|t| n.dot(t.a)).fold(f64::NEG_INFINITY, f64::max);
        let plane: Vec<&Triangle> = facets.iter().filter(|t| [t.a, t.b, t.c].iter().all(|v| (n.dot(*v) - h).abs() < 1e-6)).collect();
        let rel = |w: Point3| p3(0.0, 0.0, 1.0).cross(n).dot(w).atan2(n.dot(w) + R + TOL);
        for k in 0..=200 {
            let z = f.z0 + (f.z1 - f.z0) * k as f64 / 200.0;
            let (mut a, mut c) = (f64::INFINITY, f64::NEG_INFINITY);
            for t in &plane {
                for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                    if (p.z - z) * (q.z - z) <= 0.0 && (q.z - p.z).abs() > 1e-12 {
                        let s = (z - p.z) / (q.z - p.z);
                        let x = rel(p3(p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s, z));
                        (a, c) = (a.min(x), c.max(x));
                    }
                }
            }
            assert!(a <= f.lo + 1e-9 && c >= f.hi - 1e-9, "held span {:?} past the face's section {:?} at z {z}", (f.lo, f.hi), (a, c));
        }
    }
}

fn run(b: &Basis) -> Option<(f64, f64)> {
    b.flats.as_ref().map(|l| (l.flats[0].z0, l.flats[0].z1))
}

fn near(r: Option<(f64, f64)>, z0: f64, z1: f64) -> bool {
    r.is_some_and(|(a, b)| (a - z0).abs() < 1e-9 && (b - z1).abs() < 1e-9)
}

#[test]
fn a_flat_holds_only_where_its_section_is_whole() {
    // A cone from R 20 (z 0) to R 14 (z 40), cut by the plane y = 15:
    // the flat narrows all along the axis. Its widest span held over
    // the whole length leaned a ball past its real edge 35.5 degrees.
    let cone = |r0: f64, k: f64| -> Vec<Triangle> { loft(&(0..=80).map(|i| 0.5 * i as f64).map(|z| (z, d_section(r0 + k * z, 15.0))).collect::<Vec<_>>()) };
    let (f, b) = { let f = cone(20.0, -0.15); let b = framed(&f); (f, b) };
    // It holds only at its wide end, where it is within a cap of whole,
    // and only on the narrowest section of that run.
    assert!(near(run(&b), 0.0, 11.5), "the cone's run: {:?}", run(&b));
    covers(&f, &b);
    // At z 22.8 the reviewer's ball (11.50, 16.11) reads the radial.
    radial_ring(&b, 22.8, 11.50f64.hypot(16.11));
    // The mirrored cone (R 14 to R 20) holds at its wide end, z 40.
    let f = cone(14.0, 0.15);
    let b = framed(&f);
    assert!(run(&b).is_some_and(|(z0, z1)| z0 > 25.0 && z1 == 40.0), "the mirrored cone's run: {:?}", run(&b));
    covers(&f, &b);
    // A shaft stepped from R 20 to R 15 at z 20, cut by y = 14 over z 5 to 35.
    let (c20, c15) = (d_section(20.0, 99.0), d_section(15.0, 99.0));
    let (d20, d15) = (d_section(20.0, 14.0), d_section(15.0, 14.0));
    let rings = [(0.0, c20.clone()), (5.0, c20), (5.0, d20.clone()), (20.0, d20), (20.0, d15.clone()), (35.0, d15), (35.0, c15.clone()), (40.0, c15)];
    // It holds over its wide run (z 5 to 20) only; past the step every
    // station reads the radial.
    let f = loft(&rings);
    let b = framed(&f);
    assert!(near(run(&b), 5.0, 20.0), "the stepped flat's run: {:?}", run(&b));
    covers(&f, &b);
    for z in [20.0, 22.0, 28.0, 34.9] {
        radial_ring(&b, z, 14.0 + R + TOL);
    }
    let held = tool_axis(&ax(), &b, p3(5.0, 14.0 + R + TOL, 12.0)).unwrap();
    assert!(held[0].abs() < 1e-12 && (held[1] - 1.0).abs() < 1e-12, "over the wide run: {held:?}");
}

#[test]
fn a_groove_across_a_flat_breaks_its_run() {
    // A D flat y = 14 on R 20 over z 5 to 35, with a groove R 13 over
    // z 15 to 25 (a retaining-ring groove): the flat's facets have no
    // station inside the groove, and no facet of it spans the gap.
    let (c, d, g) = (d_section(20.0, 99.0), d_section(20.0, 14.0), d_section(13.0, 99.0));
    let rings = [(0.0, c.clone()), (5.0, c.clone()), (5.0, d.clone()), (15.0, d.clone()), (15.0, g.clone()), (25.0, g), (25.0, d.clone()), (35.0, d), (35.0, c.clone()), (40.0, c)];
    let f = loft(&rings);
    let b = framed(&f);
    assert!(near(run(&b), 5.0, 15.0), "the grooved flat's run: {:?}", run(&b));
    covers(&f, &b);
    for z in [15.0, 20.0, 25.0, 30.0] {
        radial_ring(&b, z, 13.0 + R + TOL);
        radial_ring(&b, z, 14.0 + R + TOL);
    }
}

#[test]
fn a_face_holds_its_run_only_while_both_edges_stay_whole() {
    // A flat y = 15 on R 20 whose right edge retreats along the axis
    // (x <= 12 - 0.3 z) while its left edge stays: the run ends where
    // the right edge has retreated a cap, about z 9.
    let ring = |z: f64| d_section(20.0, 15.0).into_iter().map(|(x, y)| (x.min(12.0 - 0.3 * z), y)).collect::<Vec<_>>();
    let f = loft(&(0..=60).map(|i| 0.5 * i as f64).map(|z| (z, ring(z))).collect::<Vec<_>>());
    let b = framed(&f);
    assert!(run(&b).is_some_and(|(z0, z1)| z0 == 0.0 && z1 > 5.0 && z1 < 12.0), "the one-sided taper's run: {:?}", run(&b));
    covers(&f, &b);
    // One face over one gap (z 0 to 30), its right edge x 12 to 11.5:
    // within a cap of whole, so it holds over the gap, on the far
    // end's width.
    let (a, c) = (p3(-10.0, 15.0, 0.0), p3(12.0, 15.0, 0.0));
    let f = vec![Triangle::new(a, p3(-10.0, 15.0, 30.0), c), Triangle::new(c, p3(-10.0, 15.0, 30.0), p3(11.5, 15.0, 30.0))];
    let b = framed(&f);
    assert!(near(run(&b), 0.0, 30.0), "the one-gap face's run: {:?}", run(&b));
    covers(&f, &b);
}

#[test]
fn a_run_narrower_than_a_cap_is_no_flat() {
    // A cone R 20 to R 19.84 over z 0 to 30 cut by y = 19.8: the flat
    // spans about two caps at z 0 and narrows to under one at z 30.
    // Every station is within a cap of whole, so the run is the whole
    // length, but its narrowest section is already one radial chord.
    let f = loft(&(0..=60).map(|i| 0.5 * i as f64).map(|z| (z, d_section(20.0 - 0.16 / 30.0 * z, 19.8))).collect::<Vec<_>>());
    assert_eq!(framed(&f).flats, None, "a run under a cap wide froze");
}

#[test]
fn a_facet_rising_only_past_the_flats_end_keeps_it() {
    // A D flat y = 11 on R 15 over z 0 to 30, and one facet that starts
    // beside it (z 20) and rises out of its plane only past its end
    // (y 12 at z 40): over the flat it stands 2 mm under the plane.
    let d = d_section(15.0, 11.0);
    let mut f = loft(&[(0.0, d.clone()), (30.0, d)]);
    f.push(Triangle::new(p3(12.0, 6.0, 20.0), p3(13.0, 5.0, 22.0), p3(9.0, 12.0, 40.0)));
    let b = framed(&f);
    assert!(near(run(&b), 0.0, 30.0), "the flat beside the long facet: {:?}", run(&b));
    covers(&f, &b);
}

#[test]
fn a_ridge_a_tenth_proud_of_a_flat_unfreezes_it() {
    // A D flat y = 11 with a ridge 0.1 mm proud along its middle: every
    // facet of the ridge has a vertex 40 tol/4 outside the flat's plane
    // and one on it.
    let mut s: Vec<(f64, f64)> = d_section(15.0, 11.0);
    let at = s.iter().position(|p| p.1 >= 11.0 && p.0 < 1.0).unwrap();
    s.retain(|p| !(p.1 >= 11.0 && p.0.abs() < 1.0));
    s.splice(at..at, [(1.0, 11.0), (0.0, 11.1), (-1.0, 11.0)]);
    assert_eq!(framed(&loft(&[(0.0, s.clone()), (30.0, s)])).flats, None, "the flat under the ridge froze");
    // The same flat without the ridge freezes.
    let d = loft(&[(0.0, d_section(15.0, 11.0)), (30.0, d_section(15.0, 11.0))]);
    let b = framed(&d);
    assert!(b.flats.is_some(), "the plain D flat did not freeze");
    covers(&d, &b);
}

#[test]
fn a_chord_freezes_only_away_from_the_flats_axial_ends() {
    let d = d_section(15.0, 11.0);
    let b = framed(&loft(&[(0.0, d.clone()), (30.0, d)]));
    let law = b.flats.as_ref().expect("the D flat freezes");
    let y = 11.0 + R + TOL;
    for (z, frozen) in [(1.0, false), (29.0, false), (15.0, true)] {
        assert_eq!(law.frozen(&ax(), &b, p3(-3.0, y, z), p3(3.0, y, z)), frozen, "z {z}");
    }
}

#[test]
fn overlapping_shells_whose_flat_edges_cross_hold_only_on_the_face() {
    // Two D(20, y = 15) shells over z 0 to 10 whose right edges cross
    // inside one vertex-free gap (x 13 to 5 and 5 to 13): the face ends
    // at x 9 at z 5, though both gap ends read x 13. Both continue into
    // a plain D over z 10 to 30.
    let clip = |c: f64| d_section(20.0, 15.0).into_iter().map(|(x, y)| (x.min(c), y)).collect::<Vec<_>>();
    let mut f = loft(&[(0.0, clip(13.0)), (10.0, clip(5.0))]);
    f.extend(loft(&[(0.0, clip(5.0)), (10.0, clip(13.0))]));
    f.extend(loft(&[(10.0, d_section(20.0, 15.0)), (30.0, d_section(20.0, 15.0))]));
    let b = framed(&f);
    covers(&f, &b);
    radial_ring(&b, 5.0, 12.42f64.hypot(15.0 + R + TOL));
}

#[test]
fn a_ridge_near_a_flats_end_unfreezes_it() {
    // A D flat y = 11 on R 15 over z 0 to 30, with a ridge 0.1 mm proud
    // over z 29.975 to 29.985 only (z1 - 2.5 tol to z1 - 1.5 tol: inside
    // the bounding test's range, which ends tol short of the flat's end;
    // a margin over 2.5 tol misses it).
    let d = d_section(15.0, 11.0);
    let ridge: Vec<(f64, f64)> = d.iter().map(|&(x, y)| if y >= 11.0 && x.abs() < 1.0 { (x, y + 0.1 * (1.0 - x.abs())) } else { (x, y) }).collect();
    let f = loft(&[(0.0, d.clone()), (29.975, d.clone()), (29.975, ridge.clone()), (29.985, ridge), (29.985, d.clone()), (30.0, d)]);
    assert_eq!(framed(&f).flats, None, "the flat under the ridge near its end froze");
}

#[test]
fn crossing_shells_are_read_where_their_edges_cross() {
    // Right edges x 13 to 11 and x 12.6 to 13 over z 0 to 10 (two
    // shells), then a plain D(20, y = 15) over z 10 to 30: the union's
    // right edge is narrowest where they cross, at s = 1/6 (z 1.667,
    // x 12.667), not at the gap's middle or either end.
    let clip = |c: f64| d_section(20.0, 15.0).into_iter().map(|(x, y)| (x.min(c), y)).collect::<Vec<_>>();
    let mut f = loft(&[(0.0, clip(13.0)), (10.0, clip(11.0))]);
    f.extend(loft(&[(0.0, clip(12.6)), (10.0, clip(13.0))]));
    f.extend(loft(&[(10.0, d_section(20.0, 15.0)), (30.0, d_section(20.0, 15.0))]));
    let b = framed(&f);
    assert!(near(run(&b), 0.0, 30.0), "the crossing shells' run: {:?}", run(&b));
    covers(&f, &b);
    // The held right edge (lat = -x) stands at the crossing.
    let x = -(15.0 + R + TOL) * b.flats.as_ref().unwrap().flats[0].lo.tan();
    assert!((x - 12.0 - 2.0 / 3.0).abs() < 0.01, "held right edge x {x}");
}

#[test]
fn a_two_layer_fan_reads_its_gaps_in_n_log_n() {
    // One plane y = 15 over x -10 to 10, z 0 to 30, as two coplanar
    // layers: 100 x 100 column strips (20,000 facets, 101 stations), and
    // a fan of 6,000 long facets from one apex, each edge spanning every
    // gap. Every strip edge crosses every fan edge. Reading every
    // crossing took 480 s on this shape in release (#7380 round 5).
    let q = |x: f64, z: f64| p3(x, 15.0, z);
    let mut f = Vec::new();
    for i in 0..100 {
        for j in 0..100 {
            let (x0, x1, z0, z1) = (-10.0 + 0.2 * i as f64, -9.8 + 0.2 * i as f64, 0.3 * j as f64, 0.3 * (j + 1) as f64);
            f.push(Triangle::new(q(x0, z0), q(x0, z1), q(x1, z0)));
            f.push(Triangle::new(q(x1, z0), q(x0, z1), q(x1, z1)));
        }
    }
    for k in 0..6000 {
        let x = |k: usize| -10.0 + 20.0 * k as f64 / 6000.0;
        f.push(Triangle::new(q(-10.0, 0.0), q(x(k), 30.0), q(x(k + 1), 30.0)));
    }
    let t = std::time::Instant::now();
    let b = framed(&f);
    let secs = t.elapsed().as_secs_f64();
    assert!(near(run(&b), 0.0, 30.0), "the fan's run: {:?}", run(&b));
    assert!(secs < 10.0, "the fan's flats took {secs:.1} s");
}
