//! Implements the branches of a front (#4895 step b1, design 4.2): the pieces of one front joined end to end where they meet with a tangent, each chain ending on a wall or at the cut locus (where two shortest paths meet at an angle), or closed; an end that is neither is refused by name (the Prime Directive of AGENTS.md: a result that cannot be judged blocks).

use super::walls::{Walls, cross, dist};
use super::{Branch, DIST_GEOMETRY, End, Piece};
use crate::verdict::{Refusal, Stage};
use crate::{KERNEL_TOL, Point2};
use std::collections::HashMap;

/// Two piece ends closer than this (mm) are one point: the cuts of a front
/// are exact, so they meet within the rounding of the numbers.
pub(super) const JOIN_TOL: f64 = KERNEL_TOL;
/// Two directions within this (rad) are one direction.
const ANGLE_TOL: f64 = 1e-6;

/// One end of a piece: the piece, the side (0 start, 1 end), the point and
/// the direction that leaves the piece there.
#[derive(Clone, Copy)]
struct Tip {
    piece: usize,
    side: usize,
    at: Point2,
    out: Point2,
}

fn tips(pieces: &[Piece]) -> Vec<Tip> {
    let mut out = Vec::with_capacity(2 * pieces.len());
    for (k, c) in pieces.iter().enumerate() {
        for side in 0..2 {
            #[allow(clippy::cast_precision_loss)]
            let t = side as f64;
            let a = c.start + t * c.sweep;
            // The direction of travel at the angle a, and its reverse at the start.
            let s = if (side == 1) == (c.sweep > 0.0) { 1.0 } else { -1.0 };
            out.push(Tip { piece: k, side, at: c.point(t), out: Point2::new(-s * a.sin(), s * a.cos()) });
        }
    }
    out
}

fn cell(p: Point2) -> (i64, i64) {
    #[allow(clippy::cast_possible_truncation)] // coordinates are below 1e12, JOIN_TOL is 1e-6
    let k = |v: f64| (v / (4.0 * JOIN_TOL)).floor() as i64;
    (k(p.x), k(p.y))
}

/// The pieces of one front chained into branches.
pub(super) fn chain(w: &Walls, pieces: &[Piece], tol: f64) -> Result<Vec<Branch>, Refusal> {
    let tips = tips(pieces);
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, t) in tips.iter().enumerate() {
        grid.entry(cell(t.at)).or_default().push(k);
    }
    let near = |k: usize| -> Vec<usize> {
        let (cx, cy) = cell(tips[k].at);
        let mut v = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                v.extend(grid.get(&(cx + dx, cy + dy)).into_iter().flatten().copied().filter(|&o| o != k && dist(tips[o].at, tips[k].at) <= JOIN_TOL));
            }
        }
        v
    };
    let mut mate: Vec<Option<usize>> = vec![None; tips.len()];
    for k in 0..tips.len() {
        if mate[k].is_some() {
            continue;
        }
        // The next piece goes on in the direction that leaves this one.
        let best = near(k).into_iter().filter(|&o| mate[o].is_none()).filter(|&o| {
            let (a, b) = (tips[k].out, tips[o].out);
            cross(a, b).abs() <= ANGLE_TOL && a.x * b.x + a.y * b.y < 0.0
        });
        if let Some(o) = best.min_by(|&a, &b| dist(tips[a].at, tips[k].at).total_cmp(&dist(tips[b].at, tips[k].at))) {
            mate[k] = Some(o);
            mate[o] = Some(k);
        }
    }
    let mut kind = vec![End::Wall; tips.len()];
    for k in 0..tips.len() {
        if mate[k].is_some() {
            continue;
        }
        if near(k).into_iter().any(|o| mate[o].is_none()) {
            kind[k] = End::CutLocus;
        } else if w.to_wall(tips[k].at) > tol {
            return Err(Refusal::new(Stage::Distance, DIST_GEOMETRY).at(tips[k].at));
        }
    }
    let mut seen = vec![false; pieces.len()];
    let mut out = Vec::new();
    let starts: Vec<usize> = (0..tips.len()).filter(|&k| mate[k].is_none()).collect();
    for k in starts.into_iter().chain(0..tips.len()) {
        if seen[tips[k].piece] {
            continue;
        }
        let open = mate[k].is_none();
        let (mut cur, mut list) = (k, Vec::new());
        loop {
            let t = tips[cur];
            seen[t.piece] = true;
            list.push(if t.side == 0 { pieces[t.piece] } else { pieces[t.piece].reversed() });
            let exit = 2 * t.piece + 1 - t.side;
            match mate[exit] {
                Some(n) if !seen[tips[n].piece] => cur = n,
                Some(_) => break out.push(Branch { pieces: list, ends: None }),
                None => break out.push(Branch { pieces: list, ends: open.then_some([kind[k], kind[exit]]) }),
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    //! #4895 step b1: the refusal of an end that cannot be judged.
    use super::*;
    use crate::distance::About;
    use crate::{Loop, Region};

    #[test]
    fn an_end_inside_the_region_with_no_mate_is_refused_by_name() {
        let sq = Loop::new(vec![Point2::new(0.0, 0.0), Point2::new(10.0, 0.0), Point2::new(10.0, 10.0), Point2::new(0.0, 10.0)]).unwrap();
        let w = Walls::new(&Region::new(vec![sq]).unwrap(), Point2::new(5.0, 5.0)).unwrap();
        let half = Piece { centre: Point2::new(5.0, 5.0), radius: 2.0, start: 0.0, sweep: std::f64::consts::PI, about: About::Seed };
        let e = chain(&w, &[half], 0.001).unwrap_err();
        assert_eq!((e.stage(), e.reason()), (Stage::Distance, DIST_GEOMETRY));
        let full = Piece { sweep: std::f64::consts::TAU, ..half };
        let b = chain(&w, &[full], 0.001).unwrap();
        assert_eq!((b.len(), b[0].ends()), (1, None), "a full circle closes on itself");
    }
}
