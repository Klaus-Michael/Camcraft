//! #8191: every finishing curve that walks the march holds its chords to
//! what the program check allows. The raster alone capped its budget at
//! half of the check's 0.01 mm; at tolerance 0.05 the radial, spiral,
//! contour and flow curves cut up to 0.0138 mm into a plain roof with
//! chords that their own budget allowed.
//!
//! The depth is measured here, over the model's own triangles: the ball's
//! radius less the distance from its centre to the nearest facet. No part of
//! the march, its supports or the program check has a say in it.
//!
//! Gate map (#8191): covers camcraft_motion::finishing3d (march_chord_budget
//! and its callers: raster, polar, shadow, flow, drape, morph).
//! Provenance: the issue's formula roof; point-to-triangle distance is
//! textbook geometry (Ericson); no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::finishing3d::{
    Finish3DParams, FinishPattern, GapLink, MARCH_CHORD_CAP, chord_budget, contour, march_chord_budget, morph,
    morphed_spiral, parallel, project, radial, spiral,
};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::flow3d;

const R: f64 = 1.5875;
/// The simulator's `DEV_TOL`, mm: the program check holds a cut deeper than this.
const DEV_TOL: f64 = 0.01;

type V = [f64; 3];

/// The issue's 20 x 16 mm block under two planes of `degrees` that meet in
/// one ridge, a little askew. The first four facets are the two planes.
fn roof(degrees: f64) -> Vec<Triangle> {
    let (w, d, h) = (20.0, 16.0, 10.0);
    let (k0, k1) = (7.3, 8.9);
    let s = degrees.to_radians().tan();
    let rz = h + k0 * s;
    let low = rz - (w - k0) * s;
    let p = Point3::new;
    let (a, b, c, e) = (p(0.0, 0.0, h), p(w, 0.0, low), p(w, d, low), p(0.0, d, h));
    let (k, q) = (p(k0, 0.0, rz), p(k1, d, rz));
    let mut f = vec![Triangle::new(a, k, q), Triangle::new(a, q, e), Triangle::new(k, b, c), Triangle::new(k, c, q)];
    let g = |v: Point3| p(v.x, v.y, 0.0);
    let rim = [a, k, b, c, q, e];
    for i in 0..6 {
        let (u, v) = (rim[i], rim[(i + 1) % 6]);
        f.push(Triangle::new(g(u), g(v), v));
        f.push(Triangle::new(g(u), v, u));
    }
    for i in 0..4 {
        let t = f[i];
        f.push(Triangle::new(g(t.a), g(t.c), g(t.b)));
    }
    f
}

fn params(pattern: FinishPattern, stepover: f64, tolerance: f64, chord: Option<f64>) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern,
        stepover: Some(stepover),
        tool_diameter: 2.0 * R,
        tolerance,
        chord_tolerance: chord,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 13.0,
        bottom_z: 0.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: false,
    }
}

fn cut(facets: &[Triangle], p: &Finish3DParams) -> Toolpath {
    use FinishPattern as P;
    match p.pattern {
        P::Parallel => parallel(facets, p),
        P::Radial => radial(facets, p),
        P::Spiral => spiral(facets, p),
        P::MorphSpiral => morphed_spiral(facets, p),
        P::Contour => contour(facets, p),
        P::Project => project(facets, p),
        P::Flow => flow3d(facets, p),
        P::Morph => morph(facets, p),
        other => panic!("{other:?} is not in this suite"),
    }
    .unwrap_or_else(|e| panic!("{:?}: {e}", p.pattern))
}

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn along(a: V, e: V, t: f64) -> V {
    [a[0] + e[0] * t, a[1] + e[1] * t, a[2] + e[2] * t]
}

fn to_segment(p: V, a: V, b: V) -> f64 {
    let e = sub(b, a);
    let t = (dot(sub(p, a), e) / dot(e, e)).clamp(0.0, 1.0);
    let d = sub(p, along(a, e, t));
    dot(d, d).sqrt()
}

/// The distance from `p` to the triangle: its plane where `p` falls inside
/// it, else its nearest edge.
fn to_triangle(p: V, [a, b, c]: [V; 3]) -> f64 {
    let (u, v, w) = (sub(b, a), sub(c, a), sub(p, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let (nn, d) = (dot(n, n), dot(w, n));
    let f = along(w, n, -d / nn);
    let (uu, uv, vv, fu, fv) = (dot(u, u), dot(u, v), dot(v, v), dot(f, u), dot(f, v));
    let den = uu * vv - uv * uv;
    let (s, t) = ((vv * fu - uv * fv) / den, (uu * fv - uv * fu) / den);
    if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
        return d.abs() / nn.sqrt();
    }
    to_segment(p, a, b).min(to_segment(p, b, c)).min(to_segment(p, c, a))
}

/// The deepest that any cutting move of `path` takes the ball into the
/// roof's two planes: (depth, the move's index), at 41 stations of a move.
fn deepest(path: &Toolpath, facets: &[Triangle]) -> (f64, usize) {
    let v = |p: Point3| [p.x, p.y, p.z];
    let tris: Vec<[V; 3]> = facets[..4].iter().map(|t| [v(t.a), v(t.b), v(t.c)]).collect();
    let mut worst = (f64::NEG_INFINITY, 0);
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed) {
        let (a, e) = (v(m.from), sub(v(m.to), v(m.from)));
        for k in 0..=40 {
            let mut c = along(a, e, f64::from(k) / 40.0);
            c[2] += R;
            let near = tris.iter().map(|t| to_triangle(c, *t)).fold(f64::INFINITY, f64::min);
            if R - near > worst.0 {
                worst = (R - near, i);
            }
        }
    }
    worst
}

fn holds_the_check(pattern: FinishPattern, degrees: f64, stepover: f64) {
    let facets = roof(degrees);
    let path = cut(&facets, &params(pattern, stepover, 0.05, None));
    let cuts = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    assert!(cuts > 300, "{pattern:?}: the roof is cut: {cuts} feeds");
    let (depth, i) = deepest(&path, &facets);
    let m = &path.moves[i];
    assert!(depth <= DEV_TOL, "{pattern:?}: {depth:.4} mm into the part on move {i}, {:?} -> {:?}", m.from, m.to);
}

/// Red before #8191.
#[test]
fn no_radial_chord_passes_deeper_than_the_check_allows() {
    holds_the_check(FinishPattern::Radial, 15.0, 0.5);
}

/// Red before #8191. On the program check's roof (12 degrees, 0.25) one
/// chord to a run's end is deeper; that is #8118's, not the budget's.
#[test]
fn no_spiral_chord_passes_deeper_than_the_check_allows() {
    holds_the_check(FinishPattern::Spiral, 9.0, 0.3);
}

/// Red before #8191.
#[test]
fn no_contour_chord_passes_deeper_than_the_check_allows() {
    holds_the_check(FinishPattern::Contour, 9.0, 0.55);
}

/// Red before #8191.
#[test]
fn no_flow_chord_passes_deeper_than_the_check_allows() {
    holds_the_check(FinishPattern::Flow, 12.0, 0.25);
}

/// A 4.8 x 4 mm window of a rippled surface, open at its rim: folds under
/// every curve, and a boundary loop for Project to drape.
fn ripples() -> Vec<Triangle> {
    let top = |i: u32, j: u32| {
        let (x, y) = (f64::from(i) * 0.4, f64::from(j) * 0.4);
        let tau = std::f64::consts::TAU;
        Point3::new(x, y, 12.0 + 0.5 * (tau * x / 7.0).sin() * (tau * y / 5.0).cos())
    };
    let mut f = Vec::new();
    for i in 0..12 {
        for j in 0..10 {
            f.push(Triangle::new(top(i, j), top(i + 1, j), top(i + 1, j + 1)));
            f.push(Triangle::new(top(i, j), top(i + 1, j + 1), top(i, j + 1)));
        }
    }
    f
}

/// One budget for every family: at Auto and at a stated coarse chord each
/// marched path is the path of a stated 0.005 mm. The raster has had this
/// law; for each other pattern here it was red before #8191. Flat is not
/// listed: it is Contour's own pass (`shadow_pass`) on the level facets.
#[test]
fn every_marched_pattern_rides_the_same_capped_budget() {
    use FinishPattern as P;
    let facets = ripples();
    let mut wrong = Vec::new();
    for pattern in [P::Parallel, P::Radial, P::Spiral, P::MorphSpiral, P::Contour, P::Project, P::Flow, P::Morph] {
        let path = |chord| {
            let mut p = params(pattern, 0.5, 0.05, chord);
            p.waterlines = pattern == P::Morph;
            (p.top_z, p.bottom_z) = (12.5, 11.9);
            // Morph: its lofts only. Its level rings fit arcs to the finish's
            // own chord budget, and they lie at one Z.
            cut(&facets, &p)
                .moves
                .iter()
                .filter(|m| pattern != P::Morph || (m.from.z != m.to.z && m.from.x != m.to.x))
                .map(|m| (m.kind, [m.to.x, m.to.y, m.to.z]))
                .collect::<Vec<_>>()
        };
        let capped = path(Some(MARCH_CHORD_CAP));
        assert_ne!(path(Some(0.001)), capped, "{pattern:?}: a stated finer chord still refines");
        for chord in [None, Some(0.04)] {
            if path(chord) != capped {
                wrong.push((pattern, chord));
            }
        }
    }
    assert!(wrong.is_empty(), "over the cap: {wrong:?}");
}

/// The cap changes nothing at a tolerance of 0.02 mm or finer: the budget
/// there is the same number, bit for bit, so no path moves.
#[test]
fn the_cap_is_silent_at_a_tolerance_of_two_hundredths_and_finer() {
    for tolerance in [0.02, 0.01, 0.005, 0.001] {
        for chord in [None, Some(0.05), Some(0.004)] {
            let p = params(FinishPattern::Radial, 0.5, tolerance, chord);
            assert_eq!(march_chord_budget(&p).to_bits(), chord_budget(&p).to_bits(), "tolerance {tolerance}, chord {chord:?}");
        }
    }
    let p = params(FinishPattern::Radial, 0.5, 0.05, None);
    assert_eq!((march_chord_budget(&p), chord_budget(&p)), (MARCH_CHORD_CAP, 0.0125));
    assert_eq!(MARCH_CHORD_CAP * 2.0, DEV_TOL, "a fold beside the middle is up to twice as deep");
}

/// Project's drape (`drape.rs`) marches the open rim of a sheet, apart from
/// the silhouette that Contour's pass gives it. The two planes of the roof
/// alone are such a sheet, and the ridge crosses its rim twice.
#[test]
fn a_draped_rim_rides_the_capped_budget_over_a_ridge() {
    let mut over = Vec::new();
    for degrees in [9.0, 12.0, 15.0, 20.0, 25.0] {
        let sheet = &roof(degrees)[..4];
        let path = |chord| cut(sheet, &params(FinishPattern::Project, 0.5, 0.05, chord));
        let points = |t: &Toolpath| t.moves.iter().map(|m| (m.kind, [m.to.x, m.to.y, m.to.z])).collect::<Vec<_>>();
        let auto = path(None);
        let (depth, _) = deepest(&auto, sheet);
        if points(&auto) != points(&path(Some(MARCH_CHORD_CAP))) || depth > DEV_TOL {
            over.push((degrees, depth));
        }
    }
    assert!(over.is_empty(), "over the cap at (degrees, deepest mm): {over:?}");
}
