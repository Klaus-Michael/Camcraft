//! Continuous stock carried through quarter turns (#1805).
//! Provenance: rigid transforms, interval CSG, and the Lipschitz distance bound.

use std::sync::Arc;

use super::carry::{Body, LatticeTurn};
use super::carry_history::{Cut, History, Span};
use super::carry_side::SideTurn;
use super::carry_tilt::TiltTurn;
use super::dexel::Dexel;
use super::kernel::{cells_across, MAX_CELLS_PER_AXIS};
use crate::geometry::Point3;

/// The exact read's refusal past its whole-lattice budget: the side-on
/// carry falls back to the column hull on it ([`Body::carry_side`]).
pub(super) const READ_BUDGET: &str =
    "exact side-on carry exceeds its read budget - use a coarser stock grid";

/// The whole-lattice budget: (column, cut) pairs the read may test.
const READ_PAIRS: usize = 10_000_000;

/// The broad phase's tile, in columns a side: each cut is listed in the
/// tiles its reach touches, and a column tests only its tile's cuts.
const TILE: usize = 8;

/// A signed permutation and translation, from an object's frame to the reader.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) q: [[f64; 3]; 3],
    pub(super) t: Point3,
}

impl Frame {
    pub(super) const IDENTITY: Self =
        Self { q: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: Point3 { x: 0.0, y: 0.0, z: 0.0 } };

    /// Does this frame leave every point where it stands (#8309)? Exact:
    /// a composed signed permutation and translation either equals the
    /// identity or is not it. A frame that only nearly is one reads as not
    /// the identity, and a caller that refuses on it stays on its safe side.
    pub(super) fn is_identity(&self) -> bool {
        let id = Frame::IDENTITY;
        (0..3).all(|i| (0..3).all(|j| self.q[i][j] == id.q[i][j]))
            && self.t.x == 0.0
            && self.t.y == 0.0
            && self.t.z == 0.0
    }

    pub(super) fn lattice(turn: &LatticeTurn) -> Self {
        let (m, s) = turn.linear();
        Self {
            q: [
                [f64::from(m[0][0]), f64::from(m[0][1]), 0.0],
                [f64::from(m[1][0]), f64::from(m[1][1]), 0.0],
                [0.0, 0.0, f64::from(s)],
            ],
            t: turn.shift(),
        }
    }

    pub(super) fn side(turn: &SideTurn) -> Self {
        Self { q: turn.q.map(|r| r.map(f64::from)), t: Point3::new(turn.t[0], turn.t[1], turn.t[2]) }
    }

    /// Any rigid turn (#5435): its rays run slanted through the old frame.
    pub(super) fn tilted(turn: &TiltTurn) -> Self {
        Self { q: turn.r, t: Point3::new(turn.t[0], turn.t[1], turn.t[2]) }
    }

    pub(super) fn apply(self, p: Point3) -> Point3 {
        let c = [p.x, p.y, p.z];
        let at = |i: usize| self.q[i].iter().zip(c).map(|(a, b)| a * b).sum::<f64>();
        Point3::new(at(0) + self.t.x, at(1) + self.t.y, at(2) + self.t.z)
    }

    pub(super) fn back(self, p: Point3) -> Point3 {
        let c = [p.x - self.t.x, p.y - self.t.y, p.z - self.t.z];
        let at = |j: usize| (0..3).map(|i| self.q[i][j] * c[i]).sum::<f64>();
        Point3::new(at(0), at(1), at(2))
    }

    pub(super) fn ray(self, x: f64, y: f64) -> (Point3, [f64; 3]) {
        (self.back(Point3::new(x, y, 0.0)), self.q[2])
    }

    pub(super) fn then(self, next: Self) -> Self {
        let mut q = [[0.0; 3]; 3];
        for (i, row) in q.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                *v = (0..3).map(|k| next.q[i][k] * self.q[k][j]).sum();
            }
        }
        Self { q, t: next.apply(self.t) }
    }
}

/// The intersection of a vertical reader ray with a box in another frame.
pub(super) fn box_span(frame: Frame, lo: Point3, hi: Point3, x: f64, y: f64) -> Option<Span> {
    let (a, direction) = frame.ray(x, y);
    let (a, lo, hi) = ([a.x, a.y, a.z], [lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
    let (mut enter, mut exit) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in 0..3 {
        let d = direction[i];
        if d == 0.0 {
            if a[i] < lo[i] || a[i] > hi[i] {
                return None;
            }
        } else {
            let (u, v) = ((lo[i] - a[i]) / d, (hi[i] - a[i]) / d);
            enter = enter.max(u.min(v));
            exit = exit.min(u.max(v));
        }
    }
    (enter <= exit).then_some((enter, exit))
}

impl History {
    pub(super) fn turned(&self, turn: Frame) -> Self {
        let mut out = self.clone();
        out.frame = out.frame.then(turn);
        for cut in &mut out.cuts {
            cut.frame = cut.frame.then(turn);
        }
        for clip in &mut out.clips {
            clip.frame = clip.frame.then(turn);
        }
        out.entry = self.entry.as_ref().map(|h| Arc::new(h.turned(turn)));
        out
    }

    /// The stock box's bounds in the reader's frame: all eight corners,
    /// as a tilted frame turns the box off its axes (#5435).
    pub(super) fn bounds(&self) -> (Point3, Point3) {
        let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for i in 0..8 {
            let pick = |bit: usize, a: f64, b: f64| if i & bit == 0 { a } else { b };
            let p = self.frame.apply(Point3::new(
                pick(1, self.lo.x, self.hi.x),
                pick(2, self.lo.y, self.hi.y),
                pick(4, self.lo.z, self.hi.z),
            ));
            lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        (lo, hi)
    }

    pub(super) fn read(&self, floor_judged: bool) -> Result<Body, String> {
        let (lo, hi) = self.bounds();
        if !(lo.is_finite() && hi.is_finite()) || hi.x <= lo.x || hi.y <= lo.y || hi.z < lo.z {
            return Err("exact carry needs a finite stock floor and bounds".into());
        }
        let count = |span: f64| -> Result<usize, String> {
            // `Dexel::block`'s own count, so the read keeps the block's columns.
            let n = cells_across(span, self.cell).max(1) as f64;
            if !n.is_finite() || n > MAX_CELLS_PER_AXIS as f64 {
                return Err(format!(
                    "exact carry lattice limit: the machined stock is {n} cells tall - at most {MAX_CELLS_PER_AXIS} cells on one axis"
                ));
            }
            Ok(n as usize)
        };
        let (nx, ny) = (count(hi.x - lo.x)?, count(hi.y - lo.y)?);
        let n = nx.checked_mul(ny).ok_or("exact carry lattice is too large")?;
        let (x0, y0) = (
            lo.x - (nx as f64 * self.cell - (hi.x - lo.x)) * 0.5,
            lo.y - (ny as f64 * self.cell - (hi.y - lo.y)) * 0.5,
        );
        // The broad phase: a cut is tested only on the columns of the tiles
        // its reach touches, and the budget counts those pairs, never more
        // than every column against every cut.
        let reach: Vec<[f64; 4]> = self.cuts.iter().map(Cut::reach).collect();
        let cell = self.cell;
        let tiles_over = |a: f64, b: f64, o: f64, n: usize| {
            let first = ((a - o) / cell - 0.5).ceil().max(0.0);
            let last = ((b - o) / cell - 0.5).floor().min(n as f64 - 1.0);
            (first <= last).then_some((first as usize / TILE, last as usize / TILE))
        };
        let tx = nx.div_ceil(TILE);
        let mut pairs = n.saturating_mul(self.clips.len().saturating_add(1));
        let mut tiles: Vec<Vec<usize>> = vec![Vec::new(); tx * ny.div_ceil(TILE)];
        for (i, b) in reach.iter().enumerate() {
            let Some(((t0, t1), (s0, s1))) = tiles_over(b[0], b[1], x0, nx).zip(tiles_over(b[2], b[3], y0, ny)) else {
                continue;
            };
            let cols = ((t1 + 1) * TILE).min(nx) - t0 * TILE;
            let rows = ((s1 + 1) * TILE).min(ny) - s0 * TILE;
            pairs = pairs.saturating_add(cols * rows);
            if pairs > READ_PAIRS {
                return Err(READ_BUDGET.into());
            }
            for row in tiles.chunks_mut(tx).take(s1 + 1).skip(s0) {
                for tile in &mut row[t0..=t1] {
                    tile.push(i);
                }
            }
        }
        let mut tops = Vec::with_capacity(n);
        let mut floors = Vec::with_capacity(n);
        for iy in 0..ny {
            for ix in 0..nx {
                let (x, y) = (x0 + (ix as f64 + 0.5) * self.cell, y0 + (iy as f64 + 0.5) * self.cell);
                let ids = &tiles[(iy / TILE) * tx + ix / TILE];
                let spans = self.spans_among(x, y, Some((ids, &reach)))?;
                let entry = if spans.is_empty() {
                    // Cuts are only ever appended, so the entry's cuts are
                    // this history's first ones: its tile list is a prefix.
                    self.entry
                        .as_ref()
                        .filter(|h| h.cuts.len() != self.cuts.len() || h.clips.len() != self.clips.len())
                        .map(|h| h.spans_among(x, y, Some((&ids[..ids.partition_point(|&i| i < h.cuts.len())], &reach))))
                        .transpose()?
                        .unwrap_or_default()
                } else {
                    Vec::new()
                };
                // A cut-through column is convicted only if this setup
                // received material there. Earlier gouges were judged before
                // the side turn; charging an empty entry ray would measure
                // the whole new height as that old gouge's depth.
                let empty_top = entry.first().map_or(f64::NEG_INFINITY, |s| s.0);
                let empty_floor = entry.last().map_or(f64::INFINITY, |s| s.1);
                floors.push(spans.first().map_or(empty_floor, |s| s.0));
                tops.push(spans.last().map_or(empty_top, |s| s.1));
            }
        }
        let mut dex = Dexel::from_grid(x0, y0, self.cell, nx, ny, hi.z, tops);
        dex.history = Some(Arc::new(self.clone()));
        Body::from_parts(dex, floors, floor_judged)
    }
}

impl Body {
    pub(super) fn exact_side(&self, turn: &SideTurn) -> Option<Result<Body, String>> {
        self.exact_turned(Frame::side(turn))
    }

    /// The retained history read through `frame` along the new tool axis
    /// (a side-on turn, #874; any rigid turn, #5435). A record-free
    /// prior (#8212) answers no exact read: it acts as no history, and
    /// the caller takes the column hull.
    pub(super) fn exact_turned(&self, frame: Frame) -> Option<Result<Body, String>> {
        self.dex.history.as_ref().filter(|h| h.record).map(|h| {
            let mut h = h.turned(frame);
            h.active = true;
            h.entry = None;
            h.entry = Some(Arc::new(h.clone()));
            h.read(false)
        })
    }

    /// The retained cuts seen through a side-on turn, unread: the column
    /// hull keeps them ([`Body::carry_side`]), so the next turn reads them
    /// again and a cavity the hull filled comes back. A record-free prior
    /// (#8212) carries no receipts through: the hull stays without one.
    pub(super) fn history_through(&self, turn: &SideTurn) -> Option<Arc<History>> {
        self.dex.history.as_ref().filter(|h| h.record).map(|h| {
            let mut h = h.turned(Frame::side(turn));
            h.active = false;
            h.side_hull = true;
            h.entry = None;
            Arc::new(h)
        })
    }

    pub(super) fn exact_lattice(&self, turn: &LatticeTurn) -> Option<Result<Body, String>> {
        self.dex
            .history
            .as_ref()
            .filter(|h| h.active && h.record)
            .map(|h| h.turned(Frame::lattice(turn)).read(self.floor_judged() || turn.flips()))
    }

    /// The occupied intervals on a column, preserving a carried cavity.
    /// A failed exact read refuses instead of treating unread stock as air.
    ///
    /// # Errors
    /// An exact ray that exceeds its budget, an invalid column index,
    /// or a non-finite geometric reading.
    pub fn material_spans_at(&self, k: usize) -> Result<Vec<Span>, String> {
        if let Some(h) = self.dex.history.as_ref().filter(|h| h.active && h.record) {
            if k >= self.dex.cells() {
                return Err("stock column index is outside the lattice".into());
            }
            let c = self.dex.center(k % self.dex.nx, k / self.dex.nx);
            return h.spans(c.x, c.y);
        }
        Ok(if self.empty_at(k) { Vec::new() } else { vec![(self.floor_at(k), self.dex.top_at(k))] })
    }
}

impl Dexel {
    /// Highest remaining material Z over the XY disk (`q`, `r`), reading
    /// retained continuous carried spans when finite bounds exist so an
    /// undercut air gap or cut-through overhang is seen as air (#5622).
    ///
    /// Returns `None` when this grid has no finite continuous history (e.g. a
    /// plain single-setup block), a record-free prior (#8212: its receipts
    /// were dropped, so the column tops are the only honest read) or invalid
    /// disk inputs, `Some(Ok(top))` when every covered column was read
    /// (`None` if no column is covered, `-inf` if every covered column is
    /// air), and `Some(Err(_))` when a ray failed or hit its budget so
    /// callers fail closed to the conservative column top.
    pub(crate) fn carried_top_in_disk(
        &self,
        q: crate::geo2d::Point2,
        r: f64,
        z_slack: f64,
    ) -> Option<Result<Option<f64>, String>> {
        if !(r.is_finite()
            && r >= 0.0
            && self.cell.is_finite()
            && self.cell > 0.0
            && q.x.is_finite()
            && q.y.is_finite()
            && z_slack.is_finite()
            && z_slack >= 0.0)
        {
            return None;
        }
        let h = self.history.as_deref().filter(|h| h.record)?;
        let (lo, hi) = h.bounds();
        if !(lo.is_finite() && hi.is_finite()) {
            return None;
        }
        let rr = r + self.cell * 0.5;
        let reach: Vec<[f64; 4]> = h.cuts.iter().map(Cut::reach).collect();
        let (bx0, bx1, by0, by1) = (q.x - rr, q.x + rr, q.y - rr, q.y + rr);
        let ids: Vec<usize> = reach
            .iter()
            .enumerate()
            .filter(|(_, b)| !(b[1] < bx0 || b[0] > bx1 || b[3] < by0 || b[2] > by1))
            .map(|(i, _)| i)
            .collect();
        let per_col_pairs = ids.len().saturating_add(h.clips.len()).saturating_add(1);
        let mut pairs = 0usize;
        let mut read_col = |ix: usize, iy: usize| -> Result<f64, String> {
            pairs = pairs.saturating_add(per_col_pairs);
            if pairs > READ_PAIRS {
                return Err(READ_BUDGET.into());
            }
            let c = self.center(ix, iy);
            let spans = h.spans_among(c.x, c.y, Some((&ids, &reach)))?;
            let mut z = f64::NEG_INFINITY;
            for (a, b) in spans {
                if !(a.is_finite() && b.is_finite()) {
                    return Err("carried span is not finite".into());
                }
                if b - a > z_slack {
                    z = z.max(b);
                }
            }
            Ok(z)
        };
        let mut top: Option<f64> = match self.col(q) {
            Some(k) => match read_col(k % self.nx, k / self.nx) {
                Ok(z) => Some(z),
                Err(e) => return Some(Err(e)),
            },
            None => None,
        };
        let lo_i = |v: f64, o: f64| ((v - rr - o) / self.cell).floor().max(0.0);
        let hi_i = |v: f64, o: f64, n: usize| ((v + rr - o) / self.cell).ceil().min(n as f64);
        let (ix0, ix1) = (lo_i(q.x, self.x0), hi_i(q.x, self.x0, self.nx));
        let (iy0, iy1) = (lo_i(q.y, self.y0), hi_i(q.y, self.y0, self.ny));
        let r2 = r * r;
        let mut iy = iy0;
        while iy < iy1 {
            let mut ix = ix0;
            while ix < ix1 {
                let c = self.center(ix as usize, iy as usize);
                let (ex, ey) = (c.x - q.x, c.y - q.y);
                if ex * ex + ey * ey <= r2 {
                    match read_col(ix as usize, iy as usize) {
                        Ok(z) => top = Some(top.map_or(z, |t| t.max(z))),
                        Err(e) => return Some(Err(e)),
                    }
                }
                ix += 1.0;
            }
            iy += 1.0;
        }
        Some(Ok(top))
    }

    #[cfg(test)]
    pub(crate) fn force_hull_fallback_for_test(&mut self, fill_top: f64) {
        if let Some(arc) = &mut self.history {
            std::sync::Arc::make_mut(arc).active = false;
        }
        let keep = self.history.clone();
        for k in 0..self.cells() {
            if self.top_at(k).is_finite() {
                self.set(k, fill_top);
            }
        }
        self.history = keep;
    }
}
