//! The machined body carried through any rigid turn (#5435): a setup
//! that tilts the part - a trunnion's 30 degrees, an angle plate - takes
//! the body the setup before it left, read again along the new tool axis.
//!
//! Provenance: our own design on #5435, after #874's side-on carry. The
//! exact read is interval CSG along a slanted line: the slab method, a
//! line-cylinder quadratic and the swept tools' distance bounds
//! (`carry_history`). The column hull walks the old grid as Amanatides
//! and Woo's voxel traversal (1987) walks a ray. No vendor material
//! consulted.
//!
//! ## The laws here
//!
//! - **Any rigid turn.** Rows orthonormal to 1e-9 and a determinant of
//!   +1; a mirror is refused in the lattice turn's words. The quarter
//!   turns stay `LatticeTurn`'s and `SideTurn`'s: `CarryTurn::from_matrix`
//!   tries them first.
//! - **Retained cuts are read exactly.** Each new column's line, back in
//!   the old frame, runs slanted; the stock box, a bar's wall, every
//!   swept tool and every clip are read along it.
//! - **Otherwise the column hull**: with no retained cuts, past the read's
//!   budgets, or over a stock mesh (read along an axis only). The real
//!   face between a column that holds material and one cut away stands
//!   anywhere up to the cut one's centre (#874's rule), so each old
//!   column is a prism, its cell from the lowest floor to the highest top
//!   of the material columns in its three by three block. A body that
//!   was tilted before (`Body::lean`) holds faces that slant between its
//!   centres, rising past a rim or a ridge by up to a cell times their
//!   slope, so each prism stands that much further out, top and floor
//!   (#8297's pre-review: home from a tilt, the pocket's rim read short
//!   by up to a quarter of a cell without it). Each new
//!   column's centre line is walked through the cells its plan crosses,
//!   its floor the first material met and its top the last. Never smaller
//!   than the stock whose faces stand between the column centres (a
//!   feather thinner than a cell between two cut centres is below the
//!   grid, as before the turn); a face level in the old frame lands exact
//!   (a part seated on a riser reads its contact); a wall moves out at
//!   most one cell past its column's cell. A lattice past the per-axis
//!   limit is refused by name.
//! - **The tilted body keeps its columns, not the turned history.** The
//!   sub-pitch boundary reads (#1580) take quarter-turn frames, so the
//!   carried body is a floor and a top per column: a cavity inside a
//!   column is filled, never dropped.
//! - **The floor is not judged after the turn**, as after a side-on turn.
//! - **The field engine does not carry a tilt yet**
//!   ([`FIELD_TILT_CARRY_REFUSAL`]).

use super::carry::Body;
use super::carry_exact::{Frame, READ_BUDGET};
use super::carry_history::{RAY_SPENT, SLANTED_MESH};
use super::dexel::Dexel;
use super::kernel::{cells_across, MAX_CELLS_PER_AXIS};
use crate::geometry::Point3;

/// The field arm's refusal of a tilted turn (the module law).
pub const FIELD_TILT_CARRY_REFUSAL: &str =
    "the field engine does not carry machined stock through a tilted turn yet - the column engine carries it";

/// How far a rotation's rows may sit from orthonormal and still be rigid.
const RIGID_EPS: f64 = 1e-9;

/// A rigid transform `p' = r * p + t` with any rotation (the module law).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltTurn {
    pub(super) r: [[f64; 3]; 3],
    pub(super) t: [f64; 3],
}

impl TiltTurn {
    /// Read a rotation matrix (row-major, `p' = r * p + t`) as a rigid
    /// turn, or refuse by name.
    ///
    /// # Errors
    /// A non-finite transform, rows that are not orthonormal, or a mirror.
    pub fn from_matrix(r: [[f64; 3]; 3], t: [f64; 3]) -> Result<Self, String> {
        if r.iter().flatten().chain(t.iter()).any(|v| !v.is_finite()) {
            return Err("the transform between the setups is not finite".into());
        }
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        for i in 0..3 {
            for j in 0..3 {
                let want = if i == j { 1.0 } else { 0.0 };
                if (dot(r[i], r[j]) - want).abs() > RIGID_EPS {
                    return Err("the transform between the setups is not a rigid turn".into());
                }
            }
        }
        let (a, b) = (r[1], r[2]);
        if dot(r[0], [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]) < 0.0 {
            return Err("the transform between the setups mirrors the part - no rigid re-clamp does that".into());
        }
        Ok(TiltTurn { r, t })
    }

    /// Map a point.
    #[must_use]
    pub fn apply(&self, p: Point3) -> Point3 {
        let at = |i: usize| self.r[i][0] * p.x + self.r[i][1] * p.y + self.r[i][2] * p.z + self.t[i];
        Point3::new(at(0), at(1), at(2))
    }
}

impl Body {
    /// The same body seen through any rigid turn (the module law): the
    /// retained cuts read exactly along each new column's slanted line,
    /// the turned history not kept; without them, past the read's budgets
    /// or over a stock mesh, the column hull.
    ///
    /// # Errors
    /// A turned lattice past the per-axis limit, or an exact read that
    /// cannot prove finite bounds, by name.
    pub fn carry_tilted(&self, turn: &TiltTurn) -> Result<Body, String> {
        match self.exact_turned(Frame::tilted(turn)) {
            Some(Ok(mut body)) => {
                body.dex.history = None;
                Ok(body)
            }
            Some(Err(e)) if e == READ_BUDGET || e == RAY_SPENT || e == SLANTED_MESH => self.column_tilted(turn),
            Some(Err(e)) => Err(e),
            None => self.column_tilted(turn),
        }
    }

    /// The column hull of any rigid turn (the module law).
    pub(super) fn column_tilted(&self, turn: &TiltTurn) -> Result<Body, String> {
        let d = &self.dex;
        let c = d.cell;
        let spans = self.reach(c * self.lean());
        // The material's box: every cell it reaches, floor to top.
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for (k, &(f, t)) in spans.iter().enumerate().filter(|(_, s)| s.0 <= s.1) {
            let (x, y) = (d.x0 + (k % d.nx) as f64 * c, d.y0 + (k / d.nx) as f64 * c);
            for (j, (a, b)) in [(x, x + c), (y, y + c), (f, t)].into_iter().enumerate() {
                lo[j] = lo[j].min(a);
                hi[j] = hi[j].max(b);
            }
        }
        let any = lo[2].is_finite();
        if !any {
            (lo, hi) = ([d.x0, d.y0, 0.0], [d.x0 + d.nx as f64 * c, d.y0 + d.ny as f64 * c, 0.0]);
        }
        // The new lattice over the turned box, centred on it as the exact
        // read's is.
        let (mut blo, mut bhi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for i in 0..8 {
            let pick = |bit: usize, j: usize| if i & bit == 0 { lo[j] } else { hi[j] };
            let p = turn.apply(Point3::new(pick(1, 0), pick(2, 1), pick(4, 2)));
            for (j, v) in [p.x, p.y].into_iter().enumerate() {
                blo[j] = blo[j].min(v);
                bhi[j] = bhi[j].max(v);
            }
        }
        let count = |span: f64| {
            let n = cells_across(span, c).max(1);
            if n > MAX_CELLS_PER_AXIS {
                return Err(format!(
                    "the machined stock turned through the tilt spans {n} cells - its lattice would pass {MAX_CELLS_PER_AXIS} cells on one axis"
                ));
            }
            Ok(n)
        };
        let (nx, ny) = (count(bhi[0] - blo[0])?, count(bhi[1] - blo[1])?);
        let x0 = blo[0] - (nx as f64 * c - (bhi[0] - blo[0])) * 0.5;
        let y0 = blo[1] - (ny as f64 * c - (bhi[1] - blo[1])) * 0.5;
        let mut top = vec![f64::NEG_INFINITY; nx * ny];
        let mut floor = vec![f64::INFINITY; nx * ny];
        if any {
            let (r, t) = (turn.r, turn.t);
            // ponytail: one walk per new column, columns x cells crossed; a
            // budget like the exact read's if a big tilt is ever slow.
            for j in 0..nx * ny {
                let (x, y) = (x0 + ((j % nx) as f64 + 0.5) * c, y0 + ((j / nx) as f64 + 0.5) * c);
                // The new column's centre line, back in the old frame.
                let v = [x - t[0], y - t[1], -t[2]];
                let a = [0, 1, 2].map(|i| r[0][i] * v[0] + r[1][i] * v[1] + r[2][i] * v[2]);
                if let Some((f, tp)) = self.walk(a, r[2], (lo[2], hi[2]), &spans) {
                    floor[j] = f;
                    top[j] = tp;
                }
            }
        }
        let stock_z = top.iter().copied().filter(|z| z.is_finite()).fold(f64::NEG_INFINITY, f64::max);
        let stock_z = if stock_z.is_finite() { stock_z } else { 0.0 };
        Body::from_parts(Dexel::from_grid(x0, y0, c, nx, ny, stock_z, top), floor, false)
    }

    /// Each column's prism reaching its eight neighbours' (the module
    /// law): the lowest floor and the highest top of the material columns
    /// in its three by three block, each `pad` further out, `(inf, -inf)`
    /// where none holds any.
    fn reach(&self, pad: f64) -> Vec<(f64, f64)> {
        let d = &self.dex;
        let (nx, ny) = (d.nx as isize, d.ny as isize);
        (0..d.nx * d.ny)
            .map(|k| {
                let (i, j) = ((k % d.nx) as isize, (k / d.nx) as isize);
                let mut span = (f64::INFINITY, f64::NEG_INFINITY);
                for (u, v) in (j - 1..=j + 1).flat_map(|v| (i - 1..=i + 1).map(move |u| (u, v))) {
                    let n = (u + v * nx) as usize;
                    if (0..nx).contains(&u) && (0..ny).contains(&v) && !self.empty_at(n) {
                        span = (span.0.min(self.floor_at(n) - pad), span.1.max(d.top_at(n) + pad));
                    }
                }
                span
            })
            .collect()
    }

    /// The first and last material the line `a + s dir` meets in the
    /// prisms `spans` (floor, top per column), walking the cells its plan
    /// crosses in order; material stands between the heights `z`.
    fn walk(&self, a: [f64; 3], dir: [f64; 3], z: (f64, f64), spans: &[(f64, f64)]) -> Option<(f64, f64)> {
        let d = &self.dex;
        let (c, n, g) = (d.cell, [d.nx, d.ny], [d.x0, d.y0]);
        // The stretch of the line over the lattice and between the heights.
        let (mut s, mut end) = (f64::NEG_INFINITY, f64::INFINITY);
        for (i, (lo, hi)) in [(g[0], g[0] + n[0] as f64 * c), (g[1], g[1] + n[1] as f64 * c), z].into_iter().enumerate() {
            if dir[i] == 0.0 {
                if a[i] < lo || a[i] > hi {
                    return None;
                }
            } else {
                let (u, w) = ((lo - a[i]) / dir[i], (hi - a[i]) / dir[i]);
                s = s.max(u.min(w));
                end = end.min(u.max(w));
            }
        }
        if s > end || s.is_nan() || end.is_nan() {
            return None;
        }
        let mut cell = [0, 1].map(|i| (((a[i] + s * dir[i] - g[i]) / c).floor().max(0.0) as usize).min(n[i] - 1));
        let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
        loop {
            // Where the line leaves this cell, across each axis.
            let exit = [0, 1].map(|i| match dir[i] {
                v if v > 0.0 => (g[i] + (cell[i] + 1) as f64 * c - a[i]) / v,
                v if v < 0.0 => (g[i] + cell[i] as f64 * c - a[i]) / v,
                _ => f64::INFINITY,
            });
            let e = exit[0].min(exit[1]).min(end);
            let k = cell[0] + cell[1] * n[0];
            let (f, t) = spans[k];
            if f <= t {
                let (u, w) = if dir[2] == 0.0 {
                    if f <= a[2] && a[2] <= t { (s, e) } else { (f64::INFINITY, f64::NEG_INFINITY) }
                } else {
                    let (p, q) = ((f - a[2]) / dir[2], (t - a[2]) / dir[2]);
                    (s.max(p.min(q)), e.min(p.max(q)))
                };
                if u <= w {
                    first = first.min(u);
                    last = last.max(w);
                }
            }
            if e >= end {
                break;
            }
            // Into the next cell across every axis this exit crosses (both
            // at a corner); off the lattice, the walk is done.
            for i in 0..2 {
                if exit[i] <= e {
                    if dir[i] > 0.0 && cell[i] + 1 < n[i] {
                        cell[i] += 1;
                    } else if dir[i] < 0.0 && cell[i] > 0 {
                        cell[i] -= 1;
                    } else {
                        return (first <= last).then_some((first, last));
                    }
                }
            }
            s = e;
        }
        (first <= last).then_some((first, last))
    }
}

#[cfg(test)]
#[path = "carry_tilt_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "carry_tilt_hull_tests.rs"]
mod hull_tests;
#[cfg(test)]
#[path = "carry_tilt_index_tests.rs"]
mod index_tests;
#[cfg(test)]
#[path = "carry_tilt_round_tests.rs"]
mod round_tests;
