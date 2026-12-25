//! One sweep against one brick of the cut layers: the per-brick walk
//! of the field's cost law (M7.3), split from `field_batch` by the
//! 400-line law, with the brick's own skip proof applied again to its
//! octants (#5263).
//!
//! Provenance: the 1-Lipschitz skip bound of `field_batch`'s module
//! law (Hart's sphere-tracing bound: a distance bounds what can change
//! within it), applied at a smaller block; the ray entry's lower bound
//! from `field_ray`'s law. Our own design; nothing from vendor
//! binaries.
//!
//! ## The laws here
//!
//! - **A block is judged like a brick, at its own reach.** A cube of
//!   `s`^3 cells whose center stands `cap` + the half-diagonal of its
//!   cell centers (+ the residual slack) clear of the swept solid holds
//!   no cell the per-cell law would claim; a cube whose center is that
//!   deep inside holds only cells the law clamps to `cap` with entry 0.
//!   The brick (`s` = 8) is judged first, a mixed one by its eight
//!   4-cubes, a mixed 4-cube by its eight 2-cubes, then the cells. The
//!   bounds are the brick test's own, so a skip writes what the
//!   per-cell walk would, bit for bit. Cells are independent within
//!   one sweep's visit (one read, at most one write each), so the walk
//!   order inside a brick changes nothing.
//! - **The entry search runs only where it can lower the layer.** The
//!   ray-entry layer keeps the lowest entry (`field_ray`), and every
//!   entry the search reports is a point the solid provably covers, so
//!   it lies at least `phi - residual` up the ray. A cell that already
//!   holds an entry at or below that bound keeps it whatever the
//!   search finds: the search is skipped, the layer is unchanged.
//! - **One read of the brick per visit.** A visit reads each cell's
//!   cut and entry once, before that cell's one write, so a copy of the
//!   brick's two values taken when the visit starts answers every read
//!   exactly; the writes go through `claim_record` and `up_record` as
//!   before, only for a value that changes.

use super::field::{brick_of, center_of, in_brick, SdfField, BRICK, BRICK3};
use super::field_cut::Sweep;
use super::field_ray;

use crate::geometry::Point3;

/// sqrt(3): a cube's diagonal over its side.
const SQRT3: f64 = 1.7320508075688772;

/// How a sweep meets a block of cells, decided at its center.
#[derive(Clone, Copy)]
enum Meet {
    /// No cell of the block can be claimed.
    Clear,
    /// Every cell is `cap` deep inside: the law's clamp, wholesale.
    Deep,
    /// The surface runs through: a finer block, or the per-cell law.
    Mixed,
}

/// The cells of one block that the sweep's clipped window holds.
type Span = [(i32, i32); 3];

/// One brick's cut and entry values as the visit found them (NaN:
/// none), indexed by `in_brick` (the module law).
struct Snap {
    cut: [f64; BRICK3],
    up: [f64; BRICK3],
}

impl SdfField {
    /// One sweep against one brick: dismissed, filled, or walked.
    pub(super) fn cut_brick(&mut self, bk: [i32; 3], ax: [f64; 3], sw: &Sweep) {
        #[cfg(test)]
        if self.cost.reference {
            return self.cut_brick_reference(bk, ax, sw);
        }
        let Some(w) = self.clipped(sw.window(self.cell, self.cap, ax)) else {
            self.cost.stats.bricks_skipped += 1;
            return;
        };
        let lo = [bk[0].saturating_mul(BRICK), bk[1].saturating_mul(BRICK), bk[2].saturating_mul(BRICK)];
        let span = |a: usize| (lo[a].max(w[a].0), lo[a].saturating_add(BRICK - 1).min(w[a].1));
        let span = [span(0), span(1), span(2)];
        if span.iter().any(|s| s.0 > s.1) {
            self.cost.stats.bricks_skipped += 1;
            return;
        }
        let meet = self.block_meet(ax, sw, lo, BRICK);
        if matches!(meet, Meet::Clear) {
            self.cost.stats.bricks_skipped += 1;
            return;
        }
        self.cost.stats.bricks_touched += 1;
        let mut snap = Snap { cut: [f64::NAN; BRICK3], up: [f64::NAN; BRICK3] };
        if let Some(b) = self.cuts.get(&bk) {
            snap.cut = **b;
        }
        if let Some(b) = self.cut_ups.get(&bk) {
            snap.up = **b;
        }
        self.cut_block(ax, sw, lo, BRICK, span, meet, &snap);
    }

    /// The block test (the module law) for the `s`^3 cube at `lo`.
    fn block_meet(&self, ax: [f64; 3], sw: &Sweep, lo: [i32; 3], s: i32) -> Meet {
        let mid = |a: usize| (lo[a] as f64 + 0.5 * s as f64) * self.cell;
        let half_diag = 0.5 * (s - 1) as f64 * SQRT3;
        self.meet(ax, sw, Point3::new(mid(0), mid(1), mid(2)), half_diag)
    }

    /// Walk one judged block: skip it, fill it, split it, or run the
    /// per-cell law over its cells inside `span`.
    #[allow(clippy::too_many_arguments)]
    fn cut_block(&mut self, ax: [f64; 3], sw: &Sweep, lo: [i32; 3], s: i32, span: Span, meet: Meet, snap: &Snap) {
        match meet {
            Meet::Clear => {}
            Meet::Mixed if s > 2 => {
                let h = s / 2;
                for oz in 0..2 {
                    for oy in 0..2 {
                        for ox in 0..2 {
                            let c = [lo[0].saturating_add(ox * h), lo[1].saturating_add(oy * h), lo[2].saturating_add(oz * h)];
                            if (0..3).any(|a| c[a] > span[a].1 || c[a].saturating_add(h - 1) < span[a].0) {
                                continue; // outside the sweep's window
                            }
                            let m = self.block_meet(ax, sw, c, h);
                            self.cut_block(ax, sw, c, h, span, m, snap);
                        }
                    }
                }
            }
            Meet::Deep | Meet::Mixed => self.cut_cells(ax, sw, (lo, s), span, matches!(meet, Meet::Deep), snap),
        }
    }

    /// The per-cell law over the cells of the block at `lo` inside
    /// `span` (`block`: its low corner and side); `deep`: every one is
    /// clamped to `cap` with entry 0.
    fn cut_cells(&mut self, ax: [f64; 3], sw: &Sweep, block: ([i32; 3], i32), span: Span, deep: bool, snap: &Snap) {
        let (lo, s) = block;
        let cell = self.cell;
        let r = |a: usize| (lo[a].max(span[a].0), lo[a].saturating_add(s - 1).min(span[a].1));
        let (si, sj, sk) = (r(0), r(1), r(2));
        for k in sk.0..=sk.1 {
            for j in sj.0..=sj.1 {
                for i in si.0..=si.1 {
                    let key = [i, j, k];
                    let (cut, up) = (snap.cut[in_brick(key)], snap.up[in_brick(key)]);
                    if cut >= self.cap {
                        continue; // a full cell is final
                    }
                    let (v, u) = if deep {
                        (self.cap, 0.0)
                    } else {
                        let q = Point3::new(center_of(i, cell), center_of(j, cell), center_of(k, cell));
                        match self.claim(ax, sw, q, up) {
                            Some(vu) => vu,
                            None => continue,
                        }
                    };
                    // Each record reads again and writes only a change.
                    if u.is_finite() && (up.is_nan() || u < up) {
                        self.up_record(key, u);
                    }
                    if cut.is_nan() || v > cut {
                        self.claim_record(key, v);
                    }
                }
            }
        }
    }

    /// The per-cell law, unchanged from M7.1 B/C: the cheap stadium
    /// reject, the honest evaluation, the clamp, the ray entry.
    /// `up` is the cell's entry as the visit found it.
    fn claim(&mut self, ax: [f64; 3], sw: &Sweep, q: Point3, up: f64) -> Option<(f64, f64)> {
        if sw.stadium(q) >= self.cap {
            return None; // a window corner, by one cheap test
        }
        self.cost.stats.cells_evaluated += 1;
        let phi = sw.dist(ax, q);
        if phi >= self.cap {
            return None; // its cut could never beat the mesh's -cap
        }
        // The ray-entry companion rides every claim, no matter whether
        // its magnitude wins the max (M7.1 C's law). Two answers are
        // already in hand: a covered center enters at 0 (the entry's
        // own first test, on this same value), and a solid more than a
        // cell away (true distance >= phi - residual, 1-Lipschitz along
        // the ray) never meets the cell's ray - NaN, as the search
        // would conclude. A cell whose entry cannot be lowered skips
        // the search (the module law): NaN records nothing.
        let u = if phi < 0.0 {
            0.0
        } else if phi - sw.residual() > self.cell || entry_cannot_lower(up, phi, sw.residual(), self.cell) {
            f64::NAN
        } else {
            self.cost.stats.entry_searches += 1;
            field_ray::vertical_entry(ax, sw, q, self.cell)
        };
        Some(((-phi).min(self.cap), u))
    }

    /// Max one claim into the cut layer, counting the brick full.
    fn claim_record(&mut self, key: [i32; 3], v: f64) {
        let cap = self.cap;
        // Read first: a visit that changes nothing takes no writable
        // slot, so it copies no brick that a keyframe shares (#2194).
        let cur = self.cuts.get(&brick_of(key)).map_or(f64::NAN, |b| b[in_brick(key)]);
        if cur.is_nan() || v > cur {
            let was_full = cur >= cap;
            *self.cut_mut(key) = v;
            if v >= cap && !was_full {
                *self.cost.full.entry(brick_of(key)).or_insert(0) += 1;
            }
            // The only write into the cut layer: every value change
            // marks its brick for the next upload (M13.1) - while the
            // ledger is kept at all.
            if self.cost.track_dirty {
                self.cost.dirty.insert(brick_of(key));
            }
        }
    }

    /// The block test at its center `c`, `half_diag` cells from its
    /// farthest cell center (the module law's two bounds).
    fn meet(&self, ax: [f64; 3], sw: &Sweep, c: Point3, half_diag: f64) -> Meet {
        let reach = half_diag * self.cell;
        let slack = sw.residual() + 1e-9 * self.cell;
        if sw.stadium(c) >= self.cap + reach {
            return Meet::Clear; // the stadium is a lower bound already
        }
        let d = sw.dist(ax, c);
        if d - slack >= self.cap + reach {
            Meet::Clear
        } else if d + reach + slack <= -self.cap {
            Meet::Deep
        } else {
            Meet::Mixed
        }
    }
}

#[cfg(test)]
impl SdfField {
    /// The reference walk (#5263's equivalence pin): the brick test,
    /// then the per-cell law over every cell of a mixed brick, with
    /// every entry searched and every claim recorded - the walk as it
    /// stood before the block tests and the entry bound.
    fn cut_brick_reference(&mut self, bk: [i32; 3], ax: [f64; 3], sw: &Sweep) {
        let Some(w) = self.clipped(sw.window(self.cell, self.cap, ax)) else {
            return;
        };
        let lo = [bk[0].saturating_mul(BRICK), bk[1].saturating_mul(BRICK), bk[2].saturating_mul(BRICK)];
        let span = |a: usize| (lo[a].max(w[a].0), lo[a].saturating_add(BRICK - 1).min(w[a].1));
        let (si, sj, sk) = (span(0), span(1), span(2));
        let meet = self.block_meet(ax, sw, lo, BRICK);
        if matches!(meet, Meet::Clear) || si.0 > si.1 || sj.0 > sj.1 || sk.0 > sk.1 {
            return;
        }
        let cell = self.cell;
        for k in sk.0..=sk.1 {
            for j in sj.0..=sj.1 {
                for i in si.0..=si.1 {
                    let key = [i, j, k];
                    if self.cut_at(key) >= self.cap {
                        continue;
                    }
                    let (v, u) = if matches!(meet, Meet::Deep) {
                        (self.cap, 0.0)
                    } else {
                        let q = Point3::new(center_of(i, cell), center_of(j, cell), center_of(k, cell));
                        if sw.stadium(q) >= self.cap {
                            continue;
                        }
                        self.cost.stats.cells_evaluated += 1;
                        let phi = sw.dist(ax, q);
                        if phi >= self.cap {
                            continue;
                        }
                        let u = if phi < 0.0 {
                            0.0
                        } else if phi - sw.residual() > self.cell {
                            f64::NAN
                        } else {
                            self.cost.stats.entry_searches += 1;
                            let u = field_ray::vertical_entry(ax, sw, q, self.cell);
                            self.cost.searched.push((key, phi, sw.residual(), u));
                            u
                        };
                        ((-phi).min(self.cap), u)
                    };
                    if u.is_finite() {
                        self.up_record(key, u);
                    }
                    self.claim_record(key, v);
                }
            }
        }
    }
}

/// Whether the entry search on a center at `phi` (>= 0) can only give
/// an entry the layer already holds or undercuts (the module law):
/// `cur` is the cell's entry (NaN: none yet, so any entry lowers it),
/// and every reported entry is at least `phi - residual` up the ray.
/// The slack is the block test's own.
pub(super) fn entry_cannot_lower(cur: f64, phi: f64, residual: f64, cell: f64) -> bool {
    cur == 0.0 || (cur.is_finite() && phi - residual - 1e-9 * cell >= cur)
}

#[cfg(test)]
#[path = "field_brick_tests.rs"]
mod tests;
