//! XY index of a history's cuts (#7307).
//! Provenance: a uniform grid, the same broad-phase idea as the exact
//! read's tiles (`carry_exact`), sized for this hold check.
//!
//! A region classification and a column read used to walk every cut.
//! A close nest splits into hundreds of regions, so a long program spent
//! the hold-check budget and the post was held as "could not be judged".
//! One query now reads the cuts whose XY bounds can meet it. A cut with
//! no finite XY bound is read by every query: skipping it could change
//! the verdict. Paying that count, and walking the same cuts, never
//! reports a region clear by leaving a cut unread.
//!
//! The index fails closed: where no grid of at most [`MAX_CELLS`] cells
//! spans the cuts, every query reads every cut.

use std::sync::{Arc, PoisonError, RwLock};

use super::carry_boundary_prune::cut_current_bounds;
use super::carry_history::{Cut, History, Span};

/// First cell size, mm. Grown so the grid stays at most [`MAX_CELLS`].
const CELL_MM: f64 = 2.0;
const MAX_CELLS: usize = 4096;
/// A cut that covers more cells than this is read by every query.
const MAX_CUT_CELLS: usize = 64;
/// A point query is opened by this much so a cut stored on a cell edge is seen.
const POINT_PAD: f64 = 1e-9;

#[cfg(test)]
#[path = "cut_reach_index_tests.rs"]
mod tests;

/// The index of the cuts as they stand. Each change of the cuts clears it
/// ([`ReachCache::clear`]); the cut count is kept as a second check. A
/// clone starts empty: two histories must not share a cache after one of
/// them changes.
#[derive(Debug, Default)]
pub(super) struct ReachCache(RwLock<Option<(usize, Arc<CutIndex>)>>);

impl ReachCache {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

impl Clone for ReachCache {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// `[x0, x1, y0, y1]`, every side finite, `x0 <= x1` and `y0 <= y1`.
type Box2 = [f64; 4];

/// The cells over the cuts' joint bounds. A coordinate outside them goes
/// to the nearest edge cell, so a cell lookup never loses a cut.
#[derive(Debug)]
struct Grid {
    bounds: Box2,
    cell: f64,
    nx: usize,
    ny: usize,
}

impl Grid {
    /// The finest grid of at most [`MAX_CELLS`] cells over `bounds`, from
    /// [`CELL_MM`] up in doublings. `None` where no finite cell does it.
    fn fit(bounds: Box2) -> Option<Self> {
        let span = [bounds[1] - bounds[0], bounds[3] - bounds[2]];
        if !span.iter().all(|s| s.is_finite()) {
            return None;
        }
        let mut cell = CELL_MM;
        while cell.is_finite() {
            let [nx, ny] = span.map(|s| (s / cell).ceil().max(1.0));
            if nx * ny <= MAX_CELLS as f64 {
                return Some(Self { bounds, cell, nx: nx as usize, ny: ny as usize });
            }
            cell *= 2.0;
        }
        None
    }

    /// The cell ranges `b` covers: `(ix0, ix1, iy0, iy1)`, ends included.
    fn cells(&self, b: Box2) -> (usize, usize, usize, usize) {
        let x = |v: f64| cell_index(v, self.bounds[0], self.cell, self.nx);
        let y = |v: f64| cell_index(v, self.bounds[2], self.cell, self.ny);
        (x(b[0]), x(b[1]), y(b[2]), y(b[3]))
    }

    /// Whether `b` meets the bounds of the cuts in the grid.
    fn meets(&self, b: Box2) -> bool {
        let g = self.bounds;
        b[1] >= g[0] && b[0] <= g[1] && b[3] >= g[2] && b[2] <= g[3]
    }
}

#[derive(Debug)]
struct CutIndex {
    /// The grid and its cells' cuts. `None`: every cut is in `always`.
    grid: Option<(Grid, Vec<Vec<usize>>)>,
    /// Cuts that every query reads.
    always: Vec<usize>,
    /// [`Cut::reach`] of each cut, open where its bounds cannot be read.
    reaches: Vec<[f64; 4]>,
}

impl CutIndex {
    fn build(cuts: &[Cut]) -> Self {
        let mut reaches: Vec<[f64; 4]> = cuts.iter().map(Cut::reach).collect();
        let boxes: Vec<Option<Box2>> = cuts.iter().zip(&mut reaches).map(|(cut, reach)| insertion_box(cut, reach)).collect();
        let joint = boxes.iter().flatten().copied().reduce(join);
        let Some(grid) = joint.and_then(Grid::fit) else {
            return Self { grid: None, always: (0..cuts.len()).collect(), reaches };
        };
        let mut buckets = vec![Vec::new(); grid.nx * grid.ny];
        let mut always = Vec::new();
        for (i, bounds) in boxes.iter().enumerate() {
            let Some(b) = *bounds else {
                always.push(i);
                continue;
            };
            let (ix0, ix1, iy0, iy1) = grid.cells(b);
            if (ix1 + 1 - ix0) * (iy1 + 1 - iy0) > MAX_CUT_CELLS {
                always.push(i);
                continue;
            }
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    buckets[iy * grid.nx + ix].push(i);
                }
            }
        }
        Self { grid: Some((grid, buckets)), always, reaches }
    }

    /// Cut indices whose bounds can meet the box, in their order.
    fn ids(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<usize> {
        if ![x0, x1, y0, y1].iter().all(|v| v.is_finite()) {
            return (0..self.reaches.len()).collect();
        }
        let query = [x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1)];
        let mut ids = self.always.clone();
        if let Some((grid, buckets)) = &self.grid
            && grid.meets(query)
        {
            let (ix0, ix1, iy0, iy1) = grid.cells(query);
            for iy in iy0..=iy1 {
                for ix in ix0..=ix1 {
                    ids.extend_from_slice(&buckets[iy * grid.nx + ix]);
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }
}

impl History {
    fn index(&self) -> Arc<CutIndex> {
        let len = self.cuts.len();
        let fresh = |slot: &Option<(usize, Arc<CutIndex>)>| slot.as_ref().filter(|(n, _)| *n == len).map(|(_, idx)| Arc::clone(idx));
        if let Some(idx) = fresh(&self.reach_cache.0.read().unwrap_or_else(PoisonError::into_inner)) {
            return idx;
        }
        let mut slot = self.reach_cache.0.write().unwrap_or_else(PoisonError::into_inner);
        // Another reader can have built it between the two locks.
        if let Some(idx) = fresh(&slot) {
            return idx;
        }
        let idx = Arc::new(CutIndex::build(&self.cuts));
        *slot = Some((len, Arc::clone(&idx)));
        idx
    }

    /// Newest-first indices of cuts that can meet `[x0, x1] × [y0, y1]`.
    pub(super) fn region_cut_ids(&self, x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<usize> {
        if self.cuts.is_empty() {
            return Vec::new();
        }
        let mut ids = self.index().ids(x0, x1, y0, y1);
        ids.reverse();
        ids
    }
}

/// [`History::spans`] over the cuts that can reach `(x, y)`.
pub(super) fn spans_reaching(h: &History, x: f64, y: f64) -> Result<Vec<Span>, String> {
    if h.cuts.is_empty() {
        return h.spans_among(x, y, None);
    }
    let index = h.index();
    let ids = index.ids(x - POINT_PAD, x + POINT_PAD, y - POINT_PAD, y + POINT_PAD);
    h.spans_among(x, y, Some((&ids, &index.reaches)))
}

/// XY box a cut can affect: the union of its `reach` ([`Cut::reach`]) and
/// [`cut_current_bounds`]. `None` when a side of either is not finite: the
/// caller then reads the cut for every query. Each of the two is judged
/// before they are joined, because `f64::min` and `f64::max` drop a NaN.
/// A cut whose own bounds are NaN or inverted also gets an open `reach`,
/// so the column read meets it and refuses it by name.
fn insertion_box(cut: &Cut, reach: &mut [f64; 4]) -> Option<Box2> {
    let (lo, hi) = cut_current_bounds(cut);
    let current = [lo.x, hi.x, lo.y, hi.y];
    let ordered = |b: &[f64; 4]| b[0] <= b[1] && b[2] <= b[3];
    if !ordered(&current) || !ordered(reach) {
        *reach = Cut::OPEN;
    }
    (reach.iter().chain(&current).all(|v| v.is_finite())).then(|| join(*reach, current))
}

fn join(a: Box2, b: Box2) -> Box2 {
    [a[0].min(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].max(b[3])]
}

/// The cell of `v`, held to `0..n`. It never falls as `v` grows, so two
/// boxes that overlap always share a cell.
fn cell_index(v: f64, origin: f64, cell: f64, n: usize) -> usize {
    let i = ((v - origin) / cell).floor();
    if i >= n as f64 { n - 1 } else { i.max(0.0) as usize }
}
