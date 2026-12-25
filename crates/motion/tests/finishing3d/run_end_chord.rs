//! #8118: no raster move of a 3D Finish passes deeper into the model than
//! the program check allows, the move to a run's end included. The last
//! chord of a run went to the edge of the ground untested: on this relief
//! it passed 0.0176 mm under a fold, its two ends right.
//!
//! The depth is measured here, over the model's own triangles: the ball's
//! radius less the distance from its centre to the nearest facet. No part of
//! the march, its supports or the program check has a say in it.
//!
//! Gate map (#8118): covers camcraft_motion::finishing3d (march, raster).
//! Provenance: the issue's formula surface; point-to-triangle distance is
//! textbook geometry (Ericson); no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::finishing3d::{parallel, parallel_with_angle, Finish3DParams, FinishPattern, GapLink};
use camcraft_motion::geometry::{Point3, Triangle};

const R: f64 = 1.5875;
/// The simulator's `DEV_TOL`, mm: the program check holds a cut deeper than this.
const DEV_TOL: f64 = 0.01;

type V = [f64; 3];

fn height(x: f64, y: f64) -> f64 {
    use std::f64::consts::TAU;
    let (u, v) = (x / 90.0 - 0.5, y / 90.0 - 0.5);
    let dome = (1.0 - (u / 0.45).powi(2) - (v / 0.45).powi(2)).max(0.0).sqrt();
    let ripple = 0.10 * (TAU * x / 11.0).sin() * (TAU * y / 9.0).cos()
        + 0.05 * (TAU * (x + y) / 5.0).sin()
        + 0.03 * (TAU * (x - 2.0 * y) / 3.0).cos();
    8.0 + 8.0 * (dome * (0.85 + ripple)).max(0.0)
}

/// The top of the relief's 10 x 8 mm window at (36, 8), on a 0.4 mm mesh.
fn relief() -> Vec<Triangle> {
    const S: f64 = 0.4;
    let top = |i: usize, j: usize| {
        let (x, y) = (i as f64 * S, j as f64 * S);
        // The micron-free f32 heights of an STL are not needed: the surface is the fixture.
        Point3::new(x, y, height(36.0 + x, 8.0 + y))
    };
    let mut f = Vec::new();
    for i in 0..25 {
        for j in 0..20 {
            f.push(Triangle::new(top(i, j), top(i + 1, j), top(i + 1, j + 1)));
            f.push(Triangle::new(top(i, j), top(i + 1, j + 1), top(i, j + 1)));
        }
    }
    f
}

fn params(stepover: f64) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: Some(stepover),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: 16.0,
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

/// The deepest that any cutting move of `path` takes the ball into `facets`:
/// (depth, the move's index), read at 21 stations of each move.
fn deepest(path: &Toolpath, facets: &[Triangle]) -> (f64, usize) {
    let v = |p: Point3| [p.x, p.y, p.z];
    let tris: Vec<[V; 3]> = facets.iter().map(|t| [v(t.a), v(t.b), v(t.c)]).collect();
    let mut worst = (f64::NEG_INFINITY, 0);
    for (i, m) in path.moves.iter().enumerate().filter(|(_, m)| m.kind == MoveKind::Feed) {
        let (a, e) = (v(m.from), sub(v(m.to), v(m.from)));
        for k in 0..=20 {
            let mut c = along(a, e, f64::from(k) / 20.0);
            c[2] += R;
            let near = tris
                .iter()
                .filter(|t| t.iter().all(|q| (q[0] - c[0]).abs() < R + 0.8 && (q[1] - c[1]).abs() < R + 0.8))
                .map(|t| to_triangle(c, *t))
                .fold(f64::INFINITY, f64::min);
            if R - near > worst.0 {
                worst = (R - near, i);
            }
        }
    }
    worst
}

/// Red before #8118: 0.0176 mm on the move to a run's end at y 2.4605.
/// The raster holds the middle of a chord to 0.005 mm and counts on twice
/// that, `DEV_TOL`, beside the middle; so that is what a move may reach.
#[test]
fn no_raster_move_of_the_relief_passes_deeper_than_the_check_allows() {
    let facets = relief();
    let path = parallel(&facets, &params(0.506)).expect("the relief finishes");
    let cuts = path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
    assert!(cuts > 300, "the window is cut: {cuts} feeds");
    let (depth, i) = deepest(&path, &facets);
    let m = &path.moves[i];
    assert!(depth <= DEV_TOL, "{depth:.4} mm into the part on move {i}, {:?} -> {:?}", m.from, m.to);
}

/// The same bound where the rows fall elsewhere on the mesh, and turned.
#[test]
fn other_rows_and_directions_hold_the_same_bound() {
    let facets = relief();
    for (stepover, angle) in [(0.3, 0.0), (0.41, 0.0), (0.502, 90.0), (0.45, 30.0)] {
        let path = parallel_with_angle(&facets, &params(stepover), angle).expect("the relief finishes");
        let (depth, i) = deepest(&path, &facets);
        let m = &path.moves[i];
        assert!(depth <= DEV_TOL, "stepover {stepover} at {angle}: {depth:.4} mm on move {i}, {:?} -> {:?}", m.from, m.to);
    }
}
