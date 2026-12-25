//! Implements the material reading of the load limit (#4895 step a5, design `docs/design/path-kernel-k0-rev3.md` 5.2; `docs/decisions/4895-a5-load-limit.md`): the radial width ae of the new material across the feed direction (the radial depth of cut, Altintas, "Manufacturing Automation", 2000, ch. 2), read on the diameter of the tool normal to its motion, on the stock that the earlier cuts leave as a union of tool discs (Choy & Chan, Computer-Aided Design 35, 2003).
//!
//! - The places of the walk are one eighth of the tool radius of path apart
//!   (the read spacing of `law.rs`), and the last point of each cut; each place is also a
//!   tool disc that clears the stock for the later reads.
//! - The read at a place counts the discs of the places at least one tool
//!   diameter of path behind it: the path within that length is the same
//!   stroke, and its material is the material of this read.
//! - The cleared part of the diameter is exact (each disc gives one
//!   interval). The rest is read from the stock reader in pieces of at most
//!   `delta`; a piece counts as material when either end is material, and an
//!   unknown point is material, so a band reads high, never low. A piece of
//!   material thinner than `delta` between two samples can be missed, as
//!   the raster misses slivers (#4615); the construction reading covers it.

use crate::Point2;
use crate::load::StockRead;
use std::collections::HashMap;

/// One place of the walk: the tool centre, the unit direction of its move,
/// and the path length from the start of the walk (a jump between two cuts
/// counts as path).
#[derive(Clone, Copy, Debug)]
pub(super) struct Place {
    pub at: Point2,
    pub dir: Point2,
    pub s: f64,
}

/// The places of `cuts` in order, one at the start of each cut and then
/// one each `gap` of path along it; the last point of each cut is a place
/// too. `None` above `max` places (counted before any is made). Each point
/// must be finite: the caller checks it.
pub(super) fn walk(cuts: &[Vec<Point2>], gap: f64, max: usize) -> Option<Vec<Place>> {
    let len = |a: Point2, b: Point2| (b.x - a.x).hypot(b.y - a.y);
    let path: f64 = cuts.iter().map(|c| c.windows(2).map(|w| len(w[0], w[1])).sum::<f64>()).sum();
    let total = (path / gap).ceil() + 2.0 * cuts.len() as f64;
    if !(total.is_finite() && total <= max as f64) {
        return None;
    }
    let mut out: Vec<Place> = Vec::with_capacity(total as usize);
    let mut s = 0.0;
    let mut last: Option<Point2> = None;
    for c in cuts {
        if let (Some(l), Some(f)) = (last, c.first()) {
            s += len(l, *f);
        }
        let (mut next, mut dir) = (s, None);
        for w in c.windows(2) {
            let (a, b, l) = (w[0], w[1], len(w[0], w[1]));
            if l <= 0.0 {
                continue;
            }
            let d = Point2::new((b.x - a.x) / l, (b.y - a.y) / l);
            while next < s + l {
                let t = (next - s) / l;
                out.push(Place { at: Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)), dir: d, s: next });
                next += gap;
            }
            s += l;
            dir = Some(d);
        }
        if let (Some(d), Some(&e)) = (dir, c.last()) {
            out.push(Place { at: e, dir: d, s });
        }
        last = c.last().copied().or(last);
    }
    Some(out)
}

/// The places in square cells of side `side`, for the reads near a place.
pub(super) struct Cells {
    side: f64,
    map: HashMap<(i64, i64), Vec<usize>>,
}

impl Cells {
    pub fn new(places: &[Place], side: f64) -> Self {
        let mut map: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        let mut me = Self { side, map: HashMap::new() };
        for (i, p) in places.iter().enumerate() {
            map.entry(me.key(p.at)).or_default().push(i);
        }
        me.map = map;
        me
    }
    fn key(&self, p: Point2) -> (i64, i64) {
        ((p.x / self.side).floor() as i64, (p.y / self.side).floor() as i64)
    }
    /// The places in the cell of `p` and its eight neighbours.
    fn near(&self, p: Point2) -> impl Iterator<Item = usize> + '_ {
        let (i, j) = self.key(p);
        (-1..=1)
            .flat_map(move |a| (-1..=1).map(move |b| (i.saturating_add(a), j.saturating_add(b))))
            .flat_map(|k| self.map.get(&k).into_iter().flatten().copied())
    }
}

/// The read of one place: the width of new material on the diameter normal
/// to the motion, and whether the whole diameter is material (full width).
#[derive(Clone, Copy, Debug)]
pub(super) struct Width {
    pub ae: f64,
    pub full: bool,
}

/// The parts of the diameter at place `i` that the discs of the places at
/// least `lag` of path behind it do not clear, as `(from, to)` along the
/// normal of the move, in order. No stock is read.
fn open_pieces(places: &[Place], cells: &Cells, i: usize, r: f64, lag: f64) -> Vec<(f64, f64)> {
    let Some(me) = places.get(i) else { return Vec::new() };
    let (c, n) = (me.at, Point2::new(-me.dir.y, me.dir.x));
    let mut cut: Vec<(f64, f64)> = cells
        .near(c)
        .filter_map(|j| places.get(j))
        .filter(|q| q.s <= me.s - lag)
        .filter_map(|q| {
            let (wx, wy) = (c.x - q.at.x, c.y - q.at.y);
            let b = wx * n.x + wy * n.y;
            let disc = b * b - (wx * wx + wy * wy - r * r);
            (disc > 0.0).then(|| (-b - disc.sqrt(), -b + disc.sqrt())).map(|(lo, hi)| (lo.max(-r), hi.min(r))).filter(|(lo, hi)| lo < hi)
        })
        .collect();
    cut.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut from = -r;
    for (lo, hi) in cut {
        if lo > from {
            out.push((from, lo));
        }
        from = from.max(hi);
    }
    if r > from {
        out.push((from, r));
    }
    out
}

/// The number of pieces of one open part of the diameter: at most `delta` each.
fn piece_count(a: f64, b: f64, delta: f64) -> usize {
    ((b - a) / delta).ceil().clamp(1.0, 1e9) as usize
}

/// The number of stock queries that `width` makes at place `i`, counted from
/// the discs alone (no stock is read): one at the start of each open part and
/// one at the end of each piece. A float, so that the sum over many places
/// cannot overflow.
pub(super) fn queries(places: &[Place], cells: &Cells, i: usize, r: f64, lag: f64, delta: f64) -> f64 {
    open_pieces(places, cells, i, r, lag).iter().map(|&(a, b)| 1.0 + piece_count(a, b, delta) as f64).sum()
}

/// The read at place `i` for a tool of radius `r`: the discs of the places
/// at least `lag` of path behind it clear the stock of `stock`; the rest of
/// the diameter is read in pieces of at most `delta`.
pub(super) fn width(places: &[Place], cells: &Cells, i: usize, r: f64, lag: f64, delta: f64, stock: &dyn StockRead) -> Width {
    let Some(me) = places.get(i) else { return Width { ae: 0.0, full: false } };
    let (c, n) = (me.at, Point2::new(-me.dir.y, me.dir.x));
    let mut ae = 0.0;
    for (a, b) in open_pieces(places, cells, i, r, lag) {
        let k = piece_count(a, b, delta);
        let at = |u: f64| stock.material_at(Point2::new(c.x + u * n.x, c.y + u * n.y)).unwrap_or(true);
        let mut prev = at(a);
        for m in 1..=k {
            let (u0, u1) = (a + (b - a) * (m - 1) as f64 / k as f64, a + (b - a) * m as f64 / k as f64);
            let next = at(u1);
            if prev || next {
                ae += u1 - u0;
            }
            prev = next;
        }
    }
    Width { ae, full: ae >= 2.0 * r - crate::KERNEL_TOL }
}
