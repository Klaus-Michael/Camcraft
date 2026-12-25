//! The fit of a blended lap (#8184): never nearer the part walls than the
//! fit of the sharp lap. The one fit of the whole blended lap comes first
//! (off the turns it takes the sharp lap as the sharp fit does); where an
//! arc of it runs from a blend over a short sharp stretch and bows past the
//! sharp lap, the fit piece by piece between the joints of the blends and
//! the sharp lap; where a piece of that still comes nearer as emitted, that
//! piece on its chords; where all come nearer, the blend is refused. Each fit
//! is measured as the path emits it: each arc about its centre on the
//! lattice of the path (`camcraft_cl::cl::lattice`), at the radius of its
//! start and at that of its end, the nearer of the two.
//! Provenance: the distance of a segment to an arc from the foot of the
//! centre on the segment's line and the end points, as in O'Rourke,
//! "Computational Geometry in C" (2nd ed., 1998), ch. 7; no vendor material
//! consulted.

use std::f64::consts::TAU;

use super::{Carry, ContourRefusal, fit_run};
use crate::finish::BLEND_CUTS_WALL;
use crate::fit::{FitArc, FitPart, fit_lap};
use crate::verdict::{Refusal, Stage};
use crate::{Point2, Selection};

/// Two distances of the measure this near are one (mm): the round-off of the
/// arc evaluation, far under the lattice of the geometry.
const ROUND_OFF: f64 = 1e-10;

/// The fit of the blended lap `run` of lap `k`, with its `joints`, no nearer
/// the `walls` (the segments of the selection) than the fit of its `sharp` lap.
pub(super) fn blended_fit(c: &mut Carry, run: &[(Point2, f64)], sharp: &[(Point2, f64)], joints: &[usize], walls: &[(Point2, Point2)], k: usize) -> Result<Vec<FitPart>, ContourRefusal> {
    let trial = |r: &[(Point2, f64)]| fit_lap(r).ok().and_then(|v| v.out().cloned());
    let Some(floor) = trial(sharp).map(|p| nearest_emitted(&p, walls) - ROUND_OFF) else {
        return fit_pieces(c, run, joints, k, None);
    };
    if trial(run).is_some_and(|p| nearest_emitted(&p, walls) >= floor) {
        return fit_run(c, run, "the lap", k, fit_lap);
    }
    let pieces = fit_pieces(&mut Carry::default(), run, joints, k, None).ok();
    if pieces.is_some_and(|p| nearest_emitted(&p, walls) >= floor) {
        return fit_pieces(c, run, joints, k, None);
    }
    // A piece whose arcs, as emitted, come nearer (an arc centre on the
    // lattice moves its circle by up to 1e-6 mm) runs on its chords.
    let lined = fit_pieces(&mut Carry::default(), run, joints, k, Some((walls, floor))).ok();
    if lined.is_some_and(|p| nearest_emitted(&p, walls) >= floor) {
        return fit_pieces(c, run, joints, k, Some((walls, floor)));
    }
    let at = run.get(joints.first().copied().unwrap_or(0)).map_or(run[0].0, |q| q.0);
    Err(Refusal::new(Stage::Finish, BLEND_CUTS_WALL).at(at).fix("the fitted lap, as the path emits it, would come nearer the wall than the sharp lap; try another blend radius").into())
}

/// The fit of the lap `run`, piece by piece between its `joints`; with
/// none, the one fit of the whole run. With `lined` (the walls and the
/// floor), a piece whose fit as emitted comes nearer the walls than the
/// floor runs on its chords, the points of the run, as lines.
pub(super) fn fit_pieces(c: &mut Carry, run: &[(Point2, f64)], joints: &[usize], k: usize, lined: Option<(&[(Point2, Point2)], f64)>) -> Result<Vec<FitPart>, ContourRefusal> {
    let piece = |c: &mut Carry, r: &[(Point2, f64)]| -> Result<Vec<FitPart>, ContourRefusal> {
        let parts = fit_run(c, r, "the lap", k, fit_lap)?;
        match lined {
            Some((walls, floor)) if nearest_emitted(&parts, walls) < floor => {
                Ok(r.windows(2).filter(|w| w[0].0 != w[1].0).map(|w| FitPart::Line(w[0].0, w[1].0)).collect())
            }
            _ => Ok(parts),
        }
    };
    let inner: Vec<usize> = joints.iter().copied().filter(|&j| j > 0 && j + 1 < run.len()).collect();
    if inner.is_empty() {
        return piece(c, run);
    }
    let (mut parts, mut a) = (Vec::new(), 0);
    for j in inner.into_iter().chain([run.len() - 1]) {
        if j > a {
            parts.extend(piece(c, &run[a..=j])?);
            a = j;
        }
    }
    Ok(parts)
}

/// The segments of the chains of the `selection`: the part walls.
pub(super) fn wall_edges(selection: &Selection) -> Vec<(Point2, Point2)> {
    let chain = |ch: &crate::selection::Chain| {
        let p = ch.points().to_vec();
        let n = if ch.is_closed() { p.len() } else { p.len().saturating_sub(1) };
        (0..n).map(move |i| (p[i], p[(i + 1) % p.len()]))
    };
    selection.chains().iter().flat_map(chain).collect()
}

/// The least distance (mm) of the `parts` to the `edges`: exact for lines
/// and for the arcs of the fit (the measure that the emitted one is held to).
#[cfg(test)]
pub(super) fn nearest(parts: &[FitPart], edges: &[(Point2, Point2)]) -> f64 {
    let part = |f: &FitPart| {
        let to = |&(c, d): &(Point2, Point2)| match f.arc() {
            Some(a) => arc_seg(&Circ::of(&a), c, d),
            None => seg_seg(f.from(), f.to(), c, d),
        };
        edges.iter().map(to).fold(f64::INFINITY, f64::min)
    };
    parts.iter().map(part).fold(f64::INFINITY, f64::min)
}

/// The lattice (mm) of the arc centres of a path: `camcraft_cl::cl::lattice`,
/// which `Move::with_arc` applies to each centre it emits.
fn lattice(v: f64) -> f64 {
    if v.is_finite() { (v * 1e6).round() / 1e6 } else { v }
}

/// The chord (mm) under which the path emits an arc of at most a half turn
/// as its line: `camcraft_cl::cl::ARC_FLOOR_CHORD`.
const ARC_FLOOR_CHORD: f64 = 0.001;

/// The least distance (mm) of the `parts` to the `edges` as the path emits
/// them: a line as it is; an arc about its centre on the lattice, from its
/// start to its end, at the radius of its start and at that of its end (a
/// control may run either), the nearer; an arc under the chord floor also
/// as its line. Exact for each of these.
pub(super) fn nearest_emitted(parts: &[FitPart], edges: &[(Point2, Point2)]) -> f64 {
    let part = |f: &FitPart| {
        let line = |&(c, d): &(Point2, Point2)| seg_seg(f.from(), f.to(), c, d);
        let Some(a) = f.arc() else {
            return edges.iter().map(line).fold(f64::INFINITY, f64::min);
        };
        let circs = Circ::emitted(&a);
        let short = a.sweep().abs() <= std::f64::consts::PI && dist(a.from(), a.to()) < ARC_FLOOR_CHORD;
        let to = |e: &(Point2, Point2)| {
            let arcs = circs.iter().map(|k| arc_seg(k, e.0, e.1)).fold(f64::INFINITY, f64::min);
            if short || circs.is_empty() { arcs.min(line(e)) } else { arcs }
        };
        edges.iter().map(to).fold(f64::INFINITY, f64::min)
    };
    parts.iter().map(part).fold(f64::INFINITY, f64::min)
}

/// An arc to measure: its centre, radius, start angle, signed sweep and ends.
struct Circ {
    o: Point2,
    r: f64,
    a0: f64,
    sw: f64,
    from: Point2,
    to: Point2,
}

impl Circ {
    /// The arc of the fit itself.
    #[cfg(test)]
    fn of(a: &FitArc) -> Self {
        Circ { o: a.centre(), r: a.radius(), a0: a.start_angle(), sw: a.sweep(), from: a.from(), to: a.to() }
    }

    /// The arc as the path emits it: its centre on the lattice, the sweep
    /// from its start to its end about that centre in its sense, at the
    /// radius of its start and at that of its end.
    fn emitted(a: &FitArc) -> Vec<Self> {
        let o = Point2::new(lattice(a.centre().x), lattice(a.centre().y));
        let (from, to) = (a.from(), a.to());
        let (a0, a1) = ((from.y - o.y).atan2(from.x - o.x), (to.y - o.y).atan2(to.x - o.x));
        let mut sw = if a.ccw() { (a1 - a0).rem_euclid(TAU) } else { -(a0 - a1).rem_euclid(TAU) };
        if sw == 0.0 {
            sw = if a.ccw() { TAU } else { -TAU };
        }
        [dist(from, o), dist(to, o)].into_iter().filter(|r| *r > 0.0 && r.is_finite()).map(|r| Circ { o, r, a0, sw, from, to }).collect()
    }
}

fn sub(a: Point2, b: Point2) -> Point2 {
    Point2::new(a.x - b.x, a.y - b.y)
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.x * b.y - a.y * b.x
}

/// The parameter of the foot of `q` on the line of `a b` (0 at `a`, 1 at `b`).
fn foot(q: Point2, a: Point2, b: Point2) -> f64 {
    let (d, w) = (sub(b, a), sub(q, a));
    let n = d.x * d.x + d.y * d.y;
    if n > 0.0 { (w.x * d.x + w.y * d.y) / n } else { 0.0 }
}

/// The parameter (0 to 1) of the nearest point of the segment `a b` to `q`.
fn param(q: Point2, a: Point2, b: Point2) -> f64 {
    foot(q, a, b).clamp(0.0, 1.0)
}

fn at(a: Point2, b: Point2, t: f64) -> Point2 {
    Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

fn dist(a: Point2, b: Point2) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn pt_seg(q: Point2, a: Point2, b: Point2) -> f64 {
    dist(q, at(a, b, param(q, a, b)))
}

fn seg_seg(a: Point2, b: Point2, c: Point2, d: Point2) -> f64 {
    let (d1, d2) = (cross(sub(b, a), sub(c, a)), cross(sub(b, a), sub(d, a)));
    let (d3, d4) = (cross(sub(d, c), sub(a, c)), cross(sub(d, c), sub(b, c)));
    if (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0) && d1 * d2 * d3 * d4 != 0.0 {
        return 0.0;
    }
    pt_seg(a, c, d).min(pt_seg(b, c, d)).min(pt_seg(c, a, b)).min(pt_seg(d, a, b))
}

/// True when the direction of `q` from the centre lies in the sweep.
fn in_sweep(a: &Circ, q: Point2) -> bool {
    let t = (q.y - a.o.y).atan2(q.x - a.o.x);
    let s = a.sw;
    if s > 0.0 { (t - a.a0).rem_euclid(TAU) <= s } else { (a.a0 - t).rem_euclid(TAU) <= -s }
}

/// The distance of `q` to the arc: radial in the sweep, else to the nearer
/// end. The ends count in the sweep too: on an emitted arc they may sit
/// off its radius.
fn pt_arc(q: Point2, a: &Circ) -> f64 {
    let ends = dist(q, a.from).min(dist(q, a.to));
    if in_sweep(a, q) && dist(q, a.o) > 0.0 { (dist(q, a.o) - a.r).abs().min(ends) } else { ends }
}

fn arc_seg(a: &Circ, c: Point2, d: Point2) -> f64 {
    let (o, r) = (a.o, a.r);
    // A crossing of the segment and the arc.
    let (e, f) = (sub(d, c), sub(c, o));
    let (qa, qb, qc) = (e.x * e.x + e.y * e.y, 2.0 * (f.x * e.x + f.y * e.y), f.x * f.x + f.y * f.y - r * r);
    let disc = qb * qb - 4.0 * qa * qc;
    if qa > 0.0 && disc >= 0.0 {
        for t in [(-qb - disc.sqrt()) / (2.0 * qa), (-qb + disc.sqrt()) / (2.0 * qa)] {
            if (0.0..=1.0).contains(&t) && in_sweep(a, at(c, d, t)) {
                return 0.0;
            }
        }
    }
    let ends = pt_arc(c, a).min(pt_arc(d, a)).min(pt_seg(a.from, c, d)).min(pt_seg(a.to, c, d));
    // The inner case: the arc point on the normal of the segment through the
    // centre, when the foot of the centre falls inside the segment.
    let t = foot(o, c, d);
    let g = at(c, d, t);
    let (h, toward) = (dist(g, o), sub(g, o));
    if (0.0..=1.0).contains(&t) && h > 0.0 {
        let p = Point2::new(o.x + toward.x * r / h, o.y + toward.y * r / h);
        if in_sweep(a, p) {
            return ends.min((h - r).abs());
        }
    }
    ends
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts of a fit of 40 chords of a circle about `o` of radius `r`
    /// from angle `a0` over `sw`.
    fn arc_parts(o: Point2, r: f64, a0: f64, sw: f64) -> Vec<FitPart> {
        let pts: Vec<(Point2, f64)> = (0..=40).map(|k| a0 + sw * f64::from(k) / 40.0).map(|t| (Point2::new(o.x + r * t.cos(), o.y + r * t.sin()), 0.0)).collect();
        let parts = fit_lap(&pts).expect("fit").out().cloned().expect("out");
        assert!(parts.iter().all(|p| p.arc().is_some()), "an arc fit");
        parts
    }

    fn square(h: f64, at: Point2) -> Vec<(Point2, Point2)> {
        let xy = [(-h, -h), (h, -h), (h, h), (-h, h)];
        let sel = Selection::points(xy.iter().map(|&(x, y)| Point2::new(at.x + x, at.y + y)).collect(), true).expect("selection");
        wall_edges(&sel)
    }

    /// The distance by 20001 points of each arc: never below the exact one,
    /// and above it by little.
    fn sampled(parts: &[FitPart], edges: &[(Point2, Point2)]) -> f64 {
        let pts = parts.iter().filter_map(FitPart::arc).flat_map(|a| (0..=20_000).map(move |k| a.point(f64::from(k) / 20_000.0).0));
        pts.map(|q| edges.iter().map(|&(c, d)| pt_seg(q, c, d)).fold(f64::INFINITY, f64::min)).fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_blended_lap_whose_one_fit_and_pieces_both_come_nearer_the_wall_is_refused_by_name() {
        // The sharp lap runs 1 mm off a wall; the blended run bows 0.003 mm
        // toward it between its joints, so the one fit and the fit piece by
        // piece both come nearer than the sharp fit.
        let wall = [(Point2::new(-5.0, 1.0), Point2::new(15.0, 1.0))];
        let sharp: Vec<(Point2, f64)> = (0..=10).map(|k| (Point2::new(f64::from(k), 0.0), 0.0)).collect();
        let mut run = sharp.clone();
        run[5].0.y = 0.003;
        let floor = nearest(&fit_run(&mut Carry::default(), &sharp, "the lap", 0, fit_lap).expect("sharp fit"), &wall);
        let piecewise = fit_pieces(&mut Carry::default(), &run, &[4, 6], 0, None).expect("pieces");
        assert!(nearest(&piecewise, &wall) < floor, "the pieces come nearer");
        let e = blended_fit(&mut Carry::default(), &run, &sharp, &[4, 6], &wall, 0).expect_err("nearer than the sharp lap");
        assert_eq!(e.reason(), BLEND_CUTS_WALL);
        // The sharp run itself, with the same joints, fits.
        blended_fit(&mut Carry::default(), &sharp, &sharp, &[4, 6], &wall, 0).expect("the sharp run");
    }

    #[test]
    fn the_nearest_of_an_arc_to_the_walls_is_exact() {
        let o = Point2::new(0.0, 0.0);
        // Inside a square, outside one, across one, and a box whose corner is nearest.
        let cases = [
            (arc_parts(o, 3.0, 0.2, 1.0), square(10.0, o)),
            (arc_parts(o, 3.0, -0.5, 1.0), square(1.0, Point2::new(6.0, 0.0))),
            (arc_parts(o, 3.0, -0.5, 1.0), square(1.0, Point2::new(3.0, 0.0))),
            (arc_parts(o, 3.0, 3.0, -1.0), square(1.0, Point2::new(-3.0, 4.0))),
            (arc_parts(o, 3.0, 2.0, 1.5), square(0.5, Point2::new(0.0, 0.5))),
        ];
        for (k, (parts, walls)) in cases.iter().enumerate() {
            let exact = nearest(parts, walls);
            let s = sampled(parts, walls);
            // At a crossing the samples miss 0 by up to half their spacing.
            let slack = if exact == 0.0 { 2e-4 } else { 1e-6 };
            assert!(exact <= s + 1e-12 && s - exact < slack, "case {k}: exact {exact}, sampled {s}");
            // As emitted (the centre on the lattice) the arc moves by under 1e-6.
            let emitted = nearest_emitted(parts, walls);
            assert!((emitted - exact).abs() < 2e-6, "case {k}: emitted {emitted}, exact {exact}");
        }
        assert!(nearest(&cases[2].0, &cases[2].1) == 0.0, "a crossing is 0");
        assert!((nearest(&cases[1].0, &cases[1].1) - 2.0).abs() < 1e-9, "the normal case");
    }
}
