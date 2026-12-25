//! The centre line of a V2 pocket with islands (#7791) as branches in cut
//! order: from the widest place on, each branch starts where another one
//! ended or passed, so that its first circle stands in cleared material.
//! Provenance: the medial axis of Blum (1967) as `Region::medial_axis`
//! gives it; a depth-first walk of a graph; our own design record
//! `docs/decisions/7791-v2-islands.md`.

use super::{GenError, geometry, refuse};
use crate::geo2d::{Point2, Region, point_segment_distance};

/// The tolerance (mm) of the centre line.
const LINE_TOL: f64 = 0.01;
/// The least angle (rad) that the walls subtend at a kept branch: 45 degrees,
/// so that a flattened arc has no branch and each corner that is sharper than
/// 135 degrees has one.
const LEAST_ANGLE: f64 = std::f64::consts::FRAC_PI_4;
/// The distance (mm) between two points of a branch.
const PITCH: f64 = 0.02;
/// Two points nearer than this (mm) are one node.
const SAME: f64 = 1e-6;

/// A piece of the centre line in the direction of the cut.
pub(super) struct Branch {
    pub line: Vec<Point2>,
    /// It starts where the branch before it ended.
    pub goes_on: bool,
}

/// The distance of `q` from the edge of `room`.
pub(super) fn radius_at(room: &Region, q: Point2) -> f64 {
    let edges = |pts: &[Point2]| (0..pts.len()).map(|i| point_segment_distance(q, pts[i], pts[(i + 1) % pts.len()])).fold(f64::INFINITY, f64::min);
    room.loops().iter().map(|l| edges(l.points())).fold(f64::INFINITY, f64::min)
}

/// The distance from `q` to the closed loop `pts`, the edge and the point.
pub(super) fn nearest(pts: &[Point2], q: Point2) -> Option<(f64, usize, Point2)> {
    (0..pts.len())
        .map(|k| {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l = dx * dx + dy * dy;
            let t = if l > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
            let foot = Point2::new(a.x + t * dx, a.y + t * dy);
            ((foot.x - q.x).hypot(foot.y - q.y), k, foot)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

fn same(a: Point2, b: Point2) -> bool {
    (a.x - b.x).hypot(a.y - b.y) <= SAME
}

/// `pts` with a point at each [`PITCH`].
fn dense(pts: &[Point2]) -> Vec<Point2> {
    let mut out: Vec<Point2> = pts.first().copied().into_iter().collect();
    for w in pts.windows(2) {
        let n = ((w[1].x - w[0].x).hypot(w[1].y - w[0].y) / PITCH).ceil().clamp(1.0, 1e6) as usize;
        out.extend((1..n).map(|i| {
            let t = i as f64 / n as f64;
            Point2::new(w[0].x + t * (w[1].x - w[0].x), w[0].y + t * (w[1].y - w[0].y))
        }));
        out.push(w[1]);
    }
    out
}

/// The widest place of `room` and the branches of its centre line.
pub(super) fn branches(room: &Region) -> Result<(Point2, Vec<Branch>), GenError> {
    let axis = geometry(room.medial_axis(LINE_TOL, LEAST_ANGLE))?;
    let mut lines: Vec<Vec<Point2>> = Vec::new();
    let mut widest: Option<(f64, usize, usize)> = None;
    for c in &axis.curves {
        let mut pts = c.points.clone();
        if c.closed && let Some(first) = pts.first().copied().filter(|f| pts.last().is_some_and(|l| !same(*f, *l))) {
            pts.push(first);
        }
        for (i, d) in c.radii.iter().enumerate() {
            if widest.is_none_or(|w| *d > w.0) {
                widest = Some((*d, lines.len(), i));
            }
        }
        lines.push(pts);
    }
    let Some((_, k, i)) = widest else {
        return Err(refuse("is refused: the pocket has no centre line"));
    };
    let line = lines.swap_remove(k);
    let seed = line[i];
    // The curve with the seed is cut in two there; both halves start at it.
    let closed = line.first().zip(line.last()).is_some_and(|(a, b)| same(*a, *b));
    if closed {
        let n = line.len() - 1;
        lines.push((0..=n).map(|j| line[(i + j) % n]).collect());
        // A closed curve that other branches touch keeps its nodes: the walk
        // below reads each point of a line that is cut.
    } else {
        lines.push(line[..=i].to_vec());
        lines.push(line[i..].to_vec());
    }
    lines.retain(|l| l.len() > 1);
    let mut out: Vec<Branch> = Vec::new();
    let mut open = vec![seed];
    let mut at = seed;
    while let Some(node) = open.last().copied() {
        let next = lines.iter().position(|l| l.first().is_some_and(|q| same(*q, node)) || l.last().is_some_and(|q| same(*q, node)));
        let Some(n) = next else {
            open.pop();
            continue;
        };
        let mut line = lines.swap_remove(n);
        if !line.first().is_some_and(|q| same(*q, node)) {
            line.reverse();
        }
        let goes_on = same(at, node);
        at = line.last().copied().unwrap_or(node);
        open.push(at);
        out.push(Branch { line: dense(&line), goes_on });
    }
    if !lines.is_empty() {
        return Err(refuse("is refused: the centre line of the pocket is not one piece"));
    }
    Ok((seed, out))
}
