//! Implements the stock readers of the pocket recipe (#4895 step c3, `docs/decisions/4895-c3-pocket-recipes.md`): the stock after the helix and the flat circle, and the stock that the rows before a row left, for the material reading of the load stage (a5); our own design record.

use std::collections::HashMap;

use crate::load::StockRead;
use crate::{KERNEL_TOL, Loop, Point2, finite};

/// The stock after the helix and the flat circle: no material within the
/// reach of the flat bottom of the tool about S (reads high, never low;
/// the rule of `recipe_spiral`).
pub(super) struct Bored<'a> {
    pub(super) stock: &'a dyn StockRead,
    pub(super) at: Point2,
    pub(super) radius: f64,
}

impl StockRead for Bored<'_> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        if (q.x - self.at.x).hypot(q.y - self.at.y) <= self.radius { Some(false) } else { self.stock.material_at(q) }
    }

    /// The bore is air and owns no loop: the boundary is the inner stock's
    /// (as `recipe_spiral::Bored`, #4555).
    fn boundary(&self) -> Vec<&Loop> {
        self.stock.boundary()
    }
}

/// The stock that the cuts made so far left: the base stock, less what
/// lies within `reach` (the flat bottom of the tool: reads high, never low)
/// of a cut already made. The cuts are in a grid of cells of `cell`, so a
/// read looks at its neighbour cells only.
pub(super) struct Cleared<'a> {
    base: &'a dyn StockRead,
    reach: f64,
    cell: f64,
    cells: HashMap<(i64, i64), Vec<(Point2, Point2)>>,
}

impl<'a> Cleared<'a> {
    /// `reach`: the distance from a cut within which the stock is gone.
    /// `None` for a reach or a cell that is not finite or not above 0.
    pub(super) fn new(base: &'a dyn StockRead, reach: f64) -> Option<Self> {
        let cell = reach.max(KERNEL_TOL * 1e3);
        (finite(&[reach]) && reach >= 0.0).then(|| Self { base, reach, cell, cells: HashMap::new() })
    }

    fn key(&self, q: Point2) -> Option<(i64, i64)> {
        let (x, y) = ((q.x / self.cell).floor(), (q.y / self.cell).floor());
        (finite(&[x, y]) && x.abs() < 1e15 && y.abs() < 1e15).then_some((x as i64, y as i64))
    }

    /// Takes a cut (a polyline) into the cleared stock. `false` when a
    /// point has no cell: the cut is not taken.
    pub(super) fn add(&mut self, cut: &[Point2]) -> bool {
        if self.reach <= KERNEL_TOL {
            return true;
        }
        let mut put = Vec::new();
        for w in cut.windows(2) {
            let (a, b) = (w[0], w[1]);
            let n = ((b.x - a.x).hypot(b.y - a.y) / (self.cell / 2.0)).ceil().clamp(1.0, 1e6) as usize;
            for i in 0..=n {
                let t = i as f64 / n as f64;
                let Some(k) = self.key(Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))) else {
                    return false;
                };
                put.push((k, (a, b)));
            }
        }
        for (k, s) in put {
            let v = self.cells.entry(k).or_default();
            if v.last() != Some(&s) {
                v.push(s);
            }
        }
        true
    }
}

fn to_segment(q: Point2, (a, b): (Point2, Point2)) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

impl StockRead for Cleared<'_> {
    fn material_at(&self, q: Point2) -> Option<bool> {
        let Some((kx, ky)) = self.key(q) else {
            return self.base.material_at(q);
        };
        for (dx, dy) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))) {
            let near = self.cells.get(&(kx.saturating_add(dx), ky.saturating_add(dy)));
            if near.is_some_and(|v| v.iter().any(|s| to_segment(q, *s) <= self.reach)) {
                return Some(false);
            }
        }
        self.base.material_at(q)
    }

    /// The cleared cuts only take material away, and a read may be high,
    /// never low: the boundary is the base stock's (#4555).
    fn boundary(&self) -> Vec<&Loop> {
        self.base.boundary()
    }
}
