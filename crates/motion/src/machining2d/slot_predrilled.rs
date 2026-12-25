//! Pre-drilled entry on the Slot (#1449, third slice): the deepest proved
//! hole that lies inside the slot's cutter-centre stadium re-seats the
//! slot's one walk (rows, rounded turns, wall lap) by the 2D Pocket's law
//! (`predrilled::reseat`). The walk point NEAREST the hole becomes the
//! start; the walk is split there into its tail (cut first, forward) and
//! its head (cut next, reversed, re-entered on the column the tail just
//! cleared). Being the nearest point of the whole walk, the short link
//! from the hole crosses no planned move. The ladder then plunges straight
//! down the hole on every level it is open to (`predrilled::entry`, which
//! proves that link again), and levels below the hole keep the asked
//! entry, said by name (`predrilled::unserved`).
//!
//! A full-width slot (no width beside its centre line) and a slot with no
//! proved hole in its band leave the plan as it was, said once. A tool
//! that is not centre-cutting is seated the same way: the plunge down a
//! proved hole cuts no material (`predrilled::proved_open`, #1449).
//!
//! Provenance: the shop practice of drilling a start hole at a slot and
//! plunging the end mill down it (machine-tool handbooks: slot milling
//! entry methods); the selection and split rules are this crate's. No
//! vendor material consulted.

use std::f64::consts::TAU;

use crate::cl::{PathBuilder, Toolpath, lattice};
use crate::geo2d::Point2;

use super::arcs::Seg;
use super::face::GenError;
use super::predrilled::PreHole;
use super::slots::SlotParams;

/// Mill the slot between `a` and `b` (see [`SlotParams`] for the shape
/// and the row law). One serpentine pass per level; `run_levels` lifts
/// and plunges only between levels. No pre-drilled holes.
pub fn slot(a: Point2, b: Point2, p: &SlotParams) -> Result<Toolpath, GenError> {
    super::slots::slot_drilled(a, b, p, &[])
}

/// The proved hole the slot's walk is seated on: the deepest one inside
/// the cutter-centre stadium of half-width `h` on `a -> b` (nearest the
/// pass start on a tie). `None` leaves the plan unchanged, said by name
/// where pre-drilled entry was asked and a hole was handed over.
pub(super) fn seat(
    pass: &[Point2],
    holes: &[PreHole],
    (a, b, h): (Point2, Point2, f64),
    p: &SlotParams,
    bld: &mut PathBuilder,
) -> Option<PreHole> {
    let ap = &p.links.approach;
    if !ap.predrilled || holes.is_empty() {
        return None;
    }
    let start = *pass.first()?;
    if !(h > 0.0 && h.is_finite()) {
        bld.note(
            "entry: pre-drilled entry not used - a full-width slot has no room beside its centre line to leave a hole by; the asked entry stands",
        );
        return None;
    }
    let inside = |q: &PreHole| q.at.x.is_finite() && q.at.y.is_finite() && q.floor.is_finite() && axis_dist(q.at, a, b) <= h + 1e-7;
    let d2 = |q: &PreHole| (q.at.x - start.x).powi(2) + (q.at.y - start.y).powi(2);
    let hole = holes.iter().filter(|q| inside(q)).min_by(|x, y| x.floor.total_cmp(&y.floor).then(d2(x).total_cmp(&d2(y))));
    if hole.is_none() {
        bld.note("entry: pre-drilled entry not used - no proved hole lies inside the slot's cutter-centre band; the asked entry stands");
    }
    hole.copied()
}

/// One move of a walk, from the end of the move before it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Piece {
    Line(Point2),
    Arc { center: Point2, ccw: bool, to: Point2 },
}

impl Piece {
    fn to(self) -> Point2 {
        match self {
            Piece::Line(t) | Piece::Arc { to: t, .. } => t,
        }
    }

    /// The part of this move from `from` up to `p` (a point on it).
    fn until(self, p: Point2) -> Piece {
        match self {
            Piece::Line(_) => Piece::Line(p),
            Piece::Arc { center, ccw, .. } => Piece::Arc { center, ccw, to: p },
        }
    }

    /// This move run backwards, ending at `from`.
    fn back_to(self, from: Point2) -> Piece {
        match self {
            Piece::Line(_) => Piece::Line(from),
            Piece::Arc { center, ccw, .. } => Piece::Arc { center, ccw: !ccw, to: from },
        }
    }

    fn seg(self) -> Seg {
        match self {
            Piece::Line(t) => Seg::Line(vec![t]),
            Piece::Arc { center, ccw, to } => Seg::Arc { center, ccw, to },
        }
    }
}

/// The slot's one `pass` (and its walk `runs`, when built) split on the
/// seated `hole` by the module law: `[tail, head]`, each a pass with its
/// walk. Unchanged when no hole was seated or the walk has no move.
pub(super) fn split(
    pass: Vec<Point2>,
    runs: Option<Vec<Vec<Seg>>>,
    hole: Option<PreHole>,
) -> (Vec<Vec<Point2>>, Option<Vec<Vec<Seg>>>) {
    let (Some(hole), Some(&start)) = (hole, pass.first()) else {
        return (vec![pass], runs);
    };
    let pieces = flatten(&pass, runs.as_ref().and_then(|r| r.first()).map(Vec::as_slice));
    let mut froms = Vec::with_capacity(pieces.len());
    let mut best: Option<(f64, usize, Point2)> = None;
    let mut at = start;
    for (i, pc) in pieces.iter().enumerate() {
        froms.push(at);
        let q = nearest(hole.at, at, *pc);
        let d = (q.x - hole.at.x).hypot(q.y - hole.at.y);
        if d.is_finite() && best.is_none_or(|b| d < b.0) {
            best = Some((d, i, q));
        }
        at = pc.to();
    }
    let Some((_, i, q)) = best else {
        return (vec![pass], runs);
    };
    let (Some(&pc), Some(&from)) = (pieces.get(i), froms.get(i)) else {
        return (vec![pass], runs);
    };
    let p = match pc {
        Piece::Line(_) => Point2::new(lattice(q.x), lattice(q.y)),
        Piece::Arc { .. } => q,
    };
    let mut tail = Vec::new();
    if p != pc.to() {
        tail.push(pc);
    }
    tail.extend(pieces.iter().skip(i + 1).copied());
    let mut head = Vec::new();
    if p != from {
        head.push(pc.until(p).back_to(from));
    }
    for k in (0..i).rev() {
        if let (Some(&pk), Some(&fk)) = (pieces.get(k), froms.get(k)) {
            head.push(pk.back_to(fk));
        }
    }
    let (mut passes, mut walks) = (Vec::new(), Vec::new());
    for part in [tail, head] {
        if part.is_empty() {
            continue;
        }
        passes.push(std::iter::once(p).chain(part.iter().map(|pc| pc.to())).collect());
        walks.push(part.iter().map(|pc| pc.seg()).collect());
    }
    if passes.is_empty() {
        return (vec![pass], runs);
    }
    (passes, Some(walks))
}

/// The walk past the pass start as single moves: `walk` when built,
/// else the straight run through `pass`.
fn flatten(pass: &[Point2], walk: Option<&[Seg]>) -> Vec<Piece> {
    match walk {
        Some(segs) => segs
            .iter()
            .flat_map(|s| match s {
                Seg::Line(qs) => qs.iter().map(|&q| Piece::Line(q)).collect::<Vec<_>>(),
                Seg::Arc { center, ccw, to } => vec![Piece::Arc { center: *center, ccw: *ccw, to: *to }],
            })
            .collect(),
        None => pass.iter().skip(1).map(|&q| Piece::Line(q)).collect(),
    }
}

/// The point of the move `pc` (from `f`) nearest `q`.
fn nearest(q: Point2, f: Point2, pc: Piece) -> Point2 {
    match pc {
        Piece::Line(t) => nearest_on(q, f, t),
        Piece::Arc { center: c, ccw, to: t } => {
            let r = (f.x - c.x).hypot(f.y - c.y);
            let (vx, vy) = (q.x - c.x, q.y - c.y);
            let m = vx.hypot(vy);
            if m > 0.0 && r > 0.0 && m.is_finite() && r.is_finite() {
                let on = Point2::new(c.x + vx * r / m, c.y + vy * r / m);
                if sweep(c, f, on, ccw) <= sweep(c, f, t, ccw) + 1e-12 {
                    return on;
                }
            }
            let df = (f.x - q.x).hypot(f.y - q.y);
            let dt = (t.x - q.x).hypot(t.y - q.y);
            if dt < df { t } else { f }
        }
    }
}

/// The angle swept around `c` from `f` to `t` in the arc's sense, [0, 2pi).
fn sweep(c: Point2, f: Point2, t: Point2, ccw: bool) -> f64 {
    let a0 = (f.y - c.y).atan2(f.x - c.x);
    let a1 = (t.y - c.y).atan2(t.x - c.x);
    let d = if ccw { a1 - a0 } else { a0 - a1 };
    d.rem_euclid(TAU)
}

/// The point of segment `a -> b` nearest `p`.
fn nearest_on(p: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 && dd.is_finite() { (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + t * dx, a.y + t * dy)
}

/// Distance from `q` to the segment `a -> b` (stadium membership).
fn axis_dist(q: Point2, a: Point2, b: Point2) -> f64 {
    let n = nearest_on(q, a, b);
    (q.x - n.x).hypot(q.y - n.y)
}

#[cfg(test)]
#[path = "slot_predrilled_tests.rs"]
mod tests;
