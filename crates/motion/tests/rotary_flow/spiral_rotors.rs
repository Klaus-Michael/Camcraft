//! The continuous spiral on the ROTORS that lie down: an X-axis rotor
//! winds in YZ, a Y-axis rotor in XZ. Since #6324 a fitted run whose
//! radial pose turns - every posed run about the axis - emits straight
//! chords, so these rotors pin that no arc turns the rotary and that
//! the chords still ride the stated origin's own circle: an asymmetric
//! Y-axis origin reads one wall radius about (x, z), never a hand-swapped
//! (z, x), and the X-axis wind keeps it over the top and the bottom of
//! its circle. A tilted axis control - lead or lag - keeps every station
//! a straight chord, the fitted circle being a pure-radial law. The arc
//! center read and the Z-extremum split have no posed fixture left that
//! reaches them (#6324's decision record).
//!
//! Gate map: covers camcraft_motion::multiaxis (rotary_flow_spiral,
//! rotary_flow_helix, rotary_flow_emit) on this crate's own fixtures.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::multiaxis::axis::Axis;
use camcraft_motion::multiaxis::{AxisControl, RotaryLinkStyle, rotary_flow};

use crate::fixture::*;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A cylinder's wall about the X axis through `origin`: `n` side quads
/// with stations `v0..v1` along X. An open channel by design - the
/// kernel reads facets as the gouge oracle, never as a wrap.
fn cylinder_x(origin: Point3, n: usize, r: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let pt = |th: f64, x: f64| {
        p(
            x,
            origin.y + r * th.cos(),
            origin.z + r * th.sin(),
        )
    };
    let mut t = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (pt(t0, v0), pt(t1, v0));
        let (b0, b1) = (pt(t0, v1), pt(t1, v1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

/// A closed ring of `n` corners at radius `r` about the X axis
/// `origin`, at station `v` (the closing span carried).
fn ring_x(origin: Point3, n: usize, r: f64, v: f64) -> Vec<Point3> {
    (0..=n)
        .map(|k| {
            let th = TAU * (k % n) as f64 / n as f64;
            p(v, origin.y + r * th.cos(), origin.z + r * th.sin())
        })
        .collect()
}

/// A cylinder's wall about the Y axis through `origin`.
fn cylinder_y(origin: Point3, n: usize, r: f64, v0: f64, v1: f64) -> Vec<Triangle> {
    let pt = |th: f64, y: f64| {
        p(
            origin.x + r * th.cos(),
            y,
            origin.z + r * th.sin(),
        )
    };
    let mut t = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (pt(t0, v0), pt(t1, v0));
        let (b0, b1) = (pt(t0, v1), pt(t1, v1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

/// A closed ring of `n` corners at radius `r` about the Y axis
/// `origin`, at station `v`.
fn ring_y(origin: Point3, n: usize, r: f64, v: f64) -> Vec<Point3> {
    (0..=n)
        .map(|k| {
            let th = TAU * (k % n) as f64 / n as f64;
            p(origin.x + r * th.cos(), v, origin.z + r * th.sin())
        })
        .collect()
}

/// A cylinder's wall about the world Z axis through the origin.
fn cylinder_z(n: usize, r: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    let pt = |th: f64, z: f64| p(r * th.cos(), r * th.sin(), z);
    let mut t = Vec::with_capacity(2 * n);
    for j in 0..n {
        let (t0, t1) = (TAU * j as f64 / n as f64, TAU * (j + 1) as f64 / n as f64);
        let (a0, a1) = (pt(t0, z0), pt(t1, z0));
        let (b0, b1) = (pt(t0, z1), pt(t1, z1));
        t.push(Triangle::new(a0, a1, b1));
        t.push(Triangle::new(a0, b1, b0));
    }
    t
}

fn axis_x(origin: Point3) -> Axis {
    Axis { origin, dir: p(1.0, 0.0, 0.0) }
}

fn axis_y(origin: Point3) -> Axis {
    Axis { origin, dir: p(0.0, 1.0, 0.0) }
}

/// The retraction-count minimum of a one-band spiral: one plunge in,
/// one rapid (the opening pose; the exit feeds out, #6323).
fn retraction_counts(path: &Toolpath) -> (usize, usize) {
    let plunges = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Plunge)
        .count();
    let rapids = path.moves.iter().filter(|m| m.kind == MoveKind::Rapid).count();
    (plunges, rapids)
}

/// A point's axial station and radial vector about the rotor's stated
/// axis (its radius in the rotor's own plane, its angle by direction).
fn cyl(ax: &Axis, q: Point3) -> (f64, Point3) {
    let d = q - ax.origin;
    let v = d.dot(ax.dir);
    (v, d - p(ax.dir.x * v, ax.dir.y * v, ax.dir.z * v))
}

/// Every cutting feed chord's two ends read the wall's own radius `r`
/// about the rotor's stated axis: the wind keeps its circle with no arc
/// to carry it. The exit is no cutting chord (#6323): it is the feed
/// that leaves the last cutting chord's end, with only a rapid (or
/// nothing) after it, and it must run out along that end's own radial -
/// same axial station, same angle - from `r` to `exit_r`, the
/// clearance cylinder's tip radius.
fn feeds_ride_radius(path: &Toolpath, ax: &Axis, r: f64, exit_r: f64) {
    let feeds: Vec<_> = path
        .moves
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MoveKind::Feed)
        .collect();
    let Some((&(at, exit), cuts)) = feeds.split_last() else {
        panic!("the wind posted no feed chord: {:?}", path.notes);
    };
    assert!(!cuts.is_empty(), "the wind posted no cutting chord: {:?}", path.notes);
    for (_, m) in cuts {
        for q in [m.from, m.to] {
            let w = cyl(ax, q).1;
            let rho = w.dot(w).sqrt();
            assert!(
                (rho - r).abs() < 0.05,
                "a cutting feed station read radius {rho:.4} - not the wall's own circle {r}"
            );
        }
    }
    let last_cut = cuts.last().expect("a cutting chord").1;
    assert!(
        (exit.from - last_cut.to).dot(exit.from - last_cut.to) < 1e-18,
        "the exit does not leave the last cutting chord's end: {:?}",
        path.notes
    );
    assert!(
        path.moves[at + 1..].iter().all(|m| m.kind == MoveKind::Rapid),
        "the exit feed is not the last move before the rapid out: {:?}",
        path.notes
    );
    let ((v0, w0), (v1, w1)) = (cyl(ax, exit.from), cyl(ax, exit.to));
    let (r0, r1) = (w0.dot(w0).sqrt(), w1.dot(w1).sqrt());
    assert!(
        (v1 - v0).abs() < 1e-6 && (w0.dot(w1) / (r0 * r1) - 1.0).abs() < 1e-9,
        "the exit left its station's radial: axial {v0:.4} -> {v1:.4}, radius {r0:.4} -> {r1:.4}"
    );
    assert!(
        (r0 - r).abs() < 0.05 && (r1 - exit_r).abs() < 0.05,
        "the exit fed from radius {r0:.4} to {r1:.4}, not {r} to the clearance tip {exit_r}"
    );
}

#[test]
fn the_y_axis_rotor_s_wind_rides_chords_about_its_own_center() {
    // The review's own numbers: a Y-axis rotor stated at origin
    // (10, 0, 0), wall R 10, ball centers riding R 13. An XZ center's
    // words are (x, z) = (10, 0) but the (u, v) frame reads (z, x): a
    // hand swap measured hypot(z - 10, x - 0) - 20 mm off at the seam.
    // Since #6324 the posed wind rides chords, so the pin reads every
    // feed station about the stated (x, z) center instead of an arc's.
    let origin = p(10.0, 0.0, 0.0);
    let facets = cylinder_y(origin, 180, 10.0, 0.0, 20.0);
    let chains = vec![
        ring_y(origin, 180, 10.0, 0.0),
        ring_y(origin, 180, 10.0, 20.0),
    ];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = RotaryLinkStyle::Spiral;
    let path = rotary_flow(&chains, &facets, &axis_y(origin), &q, &AxisControl::default())
        .expect("the Y-axis rotor's full band spirals");
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    let (plunges, rapids) = retraction_counts(&path);
    assert_eq!(plunges, 1, "the spiral re-entered the band: {:?}", path.notes);
    assert_eq!(rapids, 1, "the spiral indexed mid-pass: {:?}", path.notes);
    // #6324: every fitted run turns the radial pose - the rotary the
    // post reads it as - so the wind rides straight chords, never an
    // arc.
    let arcs = path.moves.iter().filter(|m| m.arc.is_some()).count();
    assert_eq!(
        arcs, 0,
        "the Y-axis rotor's helix rode {arcs} arcs that turn the rotary: {:?}",
        path.notes
    );
    // The chords ride the stated origin's own circle: every cutting feed
    // station reads one radius about (x, z) = (10, 0), never about a
    // hand-swapped (z, x) center.
    // No stock stated: the exit feeds out to clearance 20 less the
    // ball's radius 3 - a tip radius of 17 (#6323).
    feeds_ride_radius(&path, &axis_y(origin), 10.0, 17.0);
}

#[test]
fn the_x_axis_rotor_s_wind_rides_chords_over_its_z_extremum() {
    // An X-axis rotor winds in YZ, where Z is the circle's own v: a
    // full wind crosses the top and the bottom of the circle. A posed
    // arc there once had to split at its Z extremum; since #6324 the
    // posed wind rides chords, each carrying the poses of its own two
    // ends, so the swept pin reads every vertex's own pose and the
    // chords keep the wall's circle over both extrema.
    let origin = p(0.0, 2.0, 3.0);
    let facets = cylinder_x(origin, 180, 10.0, 0.0, 20.0);
    let chains = vec![
        ring_x(origin, 180, 10.0, 0.0),
        ring_x(origin, 180, 10.0, 20.0),
    ];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = RotaryLinkStyle::Spiral;
    let path = rotary_flow(&chains, &facets, &axis_x(origin), &q, &AxisControl::default())
        .expect("the X-axis rotor's full band spirals");
    no_gouge(&path, &facets, 3.0);
    // The swept pin reads every chord's own interpolated poses - the
    // split vertex's own pose included.
    no_swept_gouge(&path, &facets, 3.0);
    let (plunges, rapids) = retraction_counts(&path);
    assert_eq!(plunges, 1, "the spiral re-entered the band: {:?}", path.notes);
    assert_eq!(rapids, 1, "the spiral indexed mid-pass: {:?}", path.notes);
    // #6324: no posed arc turns the rotary - the wind rides chords,
    // so no G2/G3 spans a Z extremum at all.
    let arcs = path.moves.iter().filter(|m| m.arc.is_some()).count();
    assert_eq!(
        arcs, 0,
        "the X-axis rotor's helix rode {arcs} arcs that turn the rotary: {:?}",
        path.notes
    );
    // The chords ride the stated origin's own circle in YZ, over the
    // top and the bottom of the wind alike.
    // No stock stated: the exit feeds out to clearance 20 less the
    // ball's radius 3 - a tip radius of 17 (#6323).
    feeds_ride_radius(&path, &axis_x(origin), 10.0, 17.0);
}

#[test]
fn a_tilted_control_keeps_the_spiral_s_stations_chords() {
    // A lean law with lead turns every pose off the radial, so the
    // tips leave the circle the fit read: the fitted center no longer
    // carries the ball centers it was fitted on (the review's read:
    // the plunge's pure-radial 10.000 against the first tilted arc's
    // 10.233 about the stated center). Arcs ride only the pure-radial
    // wind; the tilted control keeps every station its own straight
    // chord, and the path still proves. Since #7342 the tool turns to
    // the first cut pose in the air, on the clearance cylinder over the
    // first station (one more rapid, no turn), and plunges under it; the
    // pin's law - no arcs under tilt - holds at any lead.
    let facets = cylinder_z(180, 10.0, 0.0, 20.0);
    let chains = vec![
        ring(180, 10.0, 0.0),
        ring(180, 10.0, 20.0),
    ];
    let tool = ball(6.0);
    let mut q = params(&tool, Some(2.0));
    q.clearance = 20.0;
    q.link_style = RotaryLinkStyle::Spiral;
    let c = AxisControl {
        lead_deg: 2.0,
        ..AxisControl::default()
    };
    let path = rotary_flow(&chains, &facets, &stated_axis(), &q, &c)
        .expect("the tilted spiral plans");
    no_gouge(&path, &facets, 3.0);
    no_swept_gouge(&path, &facets, 3.0);
    let arcs = path
        .moves
        .iter()
        .filter(|m| m.arc.is_some())
        .count();
    assert_eq!(
        arcs, 0,
        "a tilted control posted {} fitted arcs - the fitted circle is a pure-radial law: {:?}",
        arcs, path.notes
    );
    let (plunges, rapids) = retraction_counts(&path);
    assert_eq!(plunges, 1, "the spiral re-entered the band: {:?}", path.notes);
    assert_eq!(rapids, 2, "the opening and its in-air turn, no index mid-pass: {:?}", path.notes);
}
