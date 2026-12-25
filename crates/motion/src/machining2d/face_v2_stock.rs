//! The box stock of the V2 Face (#4885): its reader for the load stage, the
//! proof that the rows' flat sweeps the whole stock rectangle, and the last
//! look at the emitted moves. The proof reads the stock rectangle and the
//! rows only: it never reads the verdict of the row guide (answer of the
//! owner of the kernel on #4885).
//! Provenance: our own design record `docs/decisions/4885-v2-face.md`; the
//! union of the bands of parallel rows as plain interval arithmetic.

use camcraft_pathkernel::load::StockRead;

use crate::machining2d::face::GenError;
use crate::machining2d::v2_shared::refused;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2};

/// The solid box of the stock at each level: material stands in the
/// rectangle `[x0, y0, x1, y1]` and nowhere else.
pub(super) struct BoxStock {
    rect: [f64; 4],
    outline: Loop,
}

impl BoxStock {
    pub(super) fn new(lead: &str, rect: [f64; 4]) -> Result<Self, GenError> {
        let [x0, y0, x1, y1] = rect;
        let ring = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
        let outline = Loop::new(ring).map_err(|e| refused(lead, &format!("cannot read the stock outline ({e})")))?;
        Ok(Self { rect, outline })
    }
}

impl StockRead for BoxStock {
    fn material_at(&self, p: Point2) -> Option<bool> {
        let [x0, y0, x1, y1] = self.rect;
        Some(p.x >= x0 && p.x <= x1 && p.y >= y0 && p.y <= y1)
    }

    fn boundary(&self) -> Vec<&Loop> {
        vec![&self.outline]
    }
}

/// The first place of the stock rectangle that the flat of the rows does
/// not sweep, as text; `None` when it sweeps all of it. `rows` are the
/// straight rows `(y, x_from, x_to)`; the flat is `flat_r` each side of a
/// row. Each row must run over the whole length of the stock.
pub(super) fn uncovered(rows: &[(f64, f64, f64)], stock: [f64; 4], flat_r: f64) -> Option<String> {
    // The rows come from the lattice of the kernel, so the last one can stand a little under its exact place.
    const EPS: f64 = super::rows::LATTICE_TOL;
    let [x0, y0, x1, y1] = stock;
    if let Some(&(y, a, b)) = rows.iter().find(|&&(_, a, b)| a.min(b) > x0 + EPS || a.max(b) < x1 - EPS) {
        return Some(format!("a row at Y{y:.3} stops short of the stock edge (X{:.3} to X{:.3})", a.min(b), a.max(b)));
    }
    let mut bands: Vec<(f64, f64)> = rows.iter().map(|&(y, ..)| (y - flat_r, y + flat_r)).collect();
    bands.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut reach = y0;
    for (lo, hi) in bands {
        if lo > reach + EPS {
            return Some(format!("the flat leaves the band Y{reach:.3} to Y{lo:.3} of the stock uncut"));
        }
        reach = reach.max(hi);
    }
    (reach < y1 - EPS).then(|| format!("the flat leaves the band Y{reach:.3} to Y{y1:.3} of the stock uncut"))
}

/// The last look at the emitted moves, from the moves alone: no tip under
/// `floor`, and no rapid whose tool disc of radius `r` reaches the stock
/// rectangle below `top`. A move that fails is a refusal, never a path.
pub(super) fn check_moves(lead: &str, path: &Toolpath, stock: [f64; 4], top: f64, floor: f64, r: f64) -> Result<(), GenError> {
    let [x0, y0, x1, y1] = stock;
    let near = |p: Point2| (x0 - p.x).max(p.x - x1).max(0.0).hypot((y0 - p.y).max(p.y - y1).max(0.0)) < r;
    for (i, m) in path.moves.iter().enumerate() {
        if m.from.z.min(m.to.z) < floor - 1e-6 {
            return Err(refused(lead, &format!("planned a move under the face (move {})", i + 1)));
        }
        if m.kind == MoveKind::Rapid && m.from.z.min(m.to.z) < top - 1e-6 {
            let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
            let steps = (((b.x - a.x).hypot(b.y - a.y)) / 0.25).ceil().max(1.0) as usize;
            let through = (0..=steps).any(|k| {
                let t = k as f64 / steps as f64;
                near(Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)))
            });
            if through {
                return Err(refused(lead, &format!("planned a rapid move through the stock (move {})", i + 1)));
            }
        }
    }
    Ok(())
}
