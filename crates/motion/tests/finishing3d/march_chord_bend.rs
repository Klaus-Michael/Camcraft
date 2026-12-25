//! #8208: a finishing curve that bends does not cut the ground beside it.
//! The march tested a step at the curve's middle only. A Morph loft keeps
//! its height around a hill, so that test passed at any step, and the
//! straight chord went 0.024 mm into the hill's side. The program check
//! allows 0.01 mm and held the job.
//!
//! The depth is measured here, over the model's own triangles: the ball's
//! radius less the distance from its centre to the nearest facet. No part of
//! the march, its supports or the program check has a say in it. Each path
//! has a stated chord tolerance of 0.005 mm, half of what the check allows,
//! so the chord budget itself (#8191) has no part in the reading.
//!
//! Flat has no slope to cut. It changes only where a chord leaves the
//! ground, and `march_bend_tests.rs` pins that at `march_loop`, its door.
//!
//! Gate map (#8208): covers camcraft_motion::finishing3d (march, march_chord;
//! morph, shadow, polar, flow).
//! Provenance: the issue's formula relief; point-to-triangle distance is
//! textbook geometry (Ericson); no vendor material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::finishing3d::{
    Finish3DParams, FinishPattern, GapLink, contour, flow, morph, morphed_spiral, project, radial, spiral,
};
use camcraft_motion::geometry::{Point3, Triangle};

const R: f64 = 1.5875;
/// The simulator's `DEV_TOL`, mm: the program check holds a cut deeper than this.
const DEV_TOL: f64 = 0.01;
/// The stated chord tolerance of each path, mm.
const CHORD: f64 = 0.005;
const CELL: f64 = 0.4;
const NI: usize = 25;
const NJ: usize = 20;

type V = [f64; 3];

/// The issue's 10 x 8 mm window of a rippled relief, its top alone.
fn relief() -> Vec<Triangle> {
    let tau = std::f64::consts::TAU;
    let top = |i: usize, j: usize| {
        let (x, y) = (36.0 + i as f64 * CELL, 8.0 + j as f64 * CELL);
        let (u, v) = (x / 90.0 - 0.5, y / 90.0 - 0.5);
        let dome = (1.0 - (u / 0.45).powi(2) - (v / 0.45).powi(2)).max(0.0).sqrt();
        let rip = 0.10 * (tau * x / 11.0).sin() * (tau * y / 9.0).cos()
            + 0.05 * (tau * (x + y) / 5.0).sin()
            + 0.03 * (tau * (x - 2.0 * y) / 3.0).cos();
        Point3::new(i as f64 * CELL, j as f64 * CELL, 8.0 + 8.0 * (dome * (0.85 + rip)).max(0.0))
    };
    let mut f = Vec::new();
    for i in 0..NI {
        for j in 0..NJ {
            f.push(Triangle::new(top(i, j), top(i + 1, j), top(i + 1, j + 1)));
            f.push(Triangle::new(top(i, j), top(i + 1, j + 1), top(i, j + 1)));
        }
    }
    f
}

fn cut(facets: &[Triangle], pattern: FinishPattern) -> Toolpath {
    use FinishPattern as P;
    let p = Finish3DParams {
        gap_link: GapLink::Jump,
        pattern,
        stepover: Some(0.5),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: Some(CHORD),
        clearance_z: 25.0,
        retract_z: None,
        top_z: 16.0,
        bottom_z: 8.0,
        feed: 1500.0,
        plunge_feed: 300.0,
        climb: true,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: pattern == P::Morph,
    };
    match pattern {
        P::Radial => radial(facets, &p),
        P::Spiral => spiral(facets, &p),
        P::MorphSpiral => morphed_spiral(facets, &p),
        P::Contour => contour(facets, &p),
        P::Project => project(facets, &p),
        // Lines that turn around the window's middle: the shape's own field is
        // nearly straight here.
        P::Flow => flow(facets, &p, &|q| {
            let (x, y) = (q.x - 5.0, q.y - 4.0);
            let l = x.hypot(y).max(1e-9);
            (-y / l, x / l)
        }),
        P::Morph => morph(facets, &p),
        other => panic!("{other:?} is not in this suite"),
    }
    .unwrap_or_else(|e| panic!("{pattern:?}: {e}"))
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
fn to_triangle(p: V, t: &Triangle) -> f64 {
    let [a, b, c] = [t.a, t.b, t.c].map(|q| [q.x, q.y, q.z]);
    let (u, v, w) = (sub(b, a), sub(c, a), sub(p, a));
    let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let (nn, d) = (dot(n, n), dot(w, n));
    let f = along(w, n, -d / nn);
    let (uu, uv, vv, fu, fv) = (dot(u, u), dot(u, v), dot(v, v), dot(f, u), dot(f, v));
    let den = uu * vv - uv * uv;
    let (s, r) = ((vv * fu - uv * fv) / den, (uu * fv - uv * fu) / den);
    if s >= 0.0 && r >= 0.0 && s + r <= 1.0 {
        return d.abs() / nn.sqrt();
    }
    to_segment(p, a, b).min(to_segment(p, b, c)).min(to_segment(p, c, a))
}

/// How far the ball with its tip at `tip` reaches into the relief, mm.
fn into_part(tip: V, facets: &[Triangle]) -> f64 {
    let c = [tip[0], tip[1], tip[2] + R];
    let span = |v: f64, n: usize| {
        let k = (v / CELL).floor();
        ((k - 5.0).max(0.0) as usize, (k + 6.0).clamp(0.0, n as f64) as usize)
    };
    let ((i0, i1), (j0, j1)) = (span(c[0], NI), span(c[1], NJ));
    let mut near = f64::INFINITY;
    for i in i0..i1 {
        for t in &facets[2 * (i * NJ + j0)..2 * (i * NJ + j1)] {
            near = near.min(to_triangle(c, t));
        }
    }
    R - near
}

/// The straight cutting chords of `path` inside a run: the move index, and
/// the two ends. The chord to a run's end has its own law (#8118). Flow,
/// Radial and the raster walk every other line backwards, so that chord is
/// the first or the last of what is cut: both are left out.
fn chords(path: &Toolpath) -> Vec<(usize, V, V)> {
    let travels = |m: &Move| m.kind == MoveKind::Feed && (m.from.x != m.to.x || m.from.y != m.to.y);
    path.moves
        .windows(3)
        .enumerate()
        .filter(|(_, w)| w.iter().all(travels) && w[1].arc.is_none())
        .map(|(i, w)| (i + 1, [w[1].from.x, w[1].from.y, w[1].from.z], [w[1].to.x, w[1].to.y, w[1].to.z]))
        .collect()
}

/// The deepest of `chords` at `stations` equal steps of each: its depth and
/// its move index.
fn deepest(chords: &[(usize, V, V)], stations: &[f64], facets: &[Triangle]) -> (f64, usize) {
    let mut worst = (f64::NEG_INFINITY, 0);
    for &(i, a, b) in chords {
        for &t in stations {
            let d = into_part(along(a, sub(b, a), t), facets);
            if d > worst.0 {
                worst = (d, i);
            }
        }
    }
    worst
}

/// Every chord of `pattern` over the relief keeps its middle within the
/// chord budget.
fn holds_the_budget_at_its_middles(pattern: FinishPattern) {
    let facets = relief();
    let chords = chords(&cut(&facets, pattern));
    assert!(chords.len() > 100, "{pattern:?}: the relief is cut: {} chords", chords.len());
    let (depth, i) = deepest(&chords, &[0.5], &facets);
    // `march_chord::STRAIGHT` lets a bend of 0.001 mm stand, times the slope.
    assert!(depth <= CHORD + 0.001, "{pattern:?}: the middle of move {i} is {depth:.4} mm into the relief");
}

/// Red before #8208: the deepest chord goes 0.0242 mm into the relief.
#[test]
fn a_morph_loft_does_not_cut_the_hill_it_goes_around() {
    let facets = relief();
    let chords = chords(&cut(&facets, FinishPattern::Morph));
    let lofts: Vec<_> = chords.iter().copied().filter(|(_, a, b)| a[2] != b[2]).collect();
    assert!(lofts.len() > 1000, "the lofts are there: {} chords", lofts.len());
    let (depth, i) = deepest(&chords, &[0.0, 0.25, 0.5, 0.75, 1.0], &facets);
    assert!(depth <= DEV_TOL, "move {i} is {depth:.4} mm into the relief, the check allows {DEV_TOL}");
}

#[test]
fn a_morph_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::Morph);
}

#[test]
fn a_contour_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::Contour);
}

#[test]
fn a_project_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::Project);
}

#[test]
fn a_spiral_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::Spiral);
}

#[test]
fn a_morphed_spiral_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::MorphSpiral);
}

#[test]
fn a_flow_chord_holds_the_budget_at_its_middle() {
    holds_the_budget_at_its_middles(FinishPattern::Flow);
}

/// Radial's lines are straight, and they had this law: green before and after.
#[test]
fn a_radial_chord_holds_the_budget_at_its_middle_as_before() {
    holds_the_budget_at_its_middles(FinishPattern::Radial);
}
