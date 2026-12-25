//! A finer lattice for the column cells that hold a part wall (#2846).
//!
//! Provenance: our own design, from sampling theory of a height-field
//! (Z-map) comparison: a column verdict sees a cut only at the centres of
//! its lattice, so a band narrower than one cell beside a wall can hold
//! no centre at all. Nothing from vendor binaries or output.
//!
//! ## The law here
//!
//! The #299 slack (`wall_slack`) absolves a column whose centre stands
//! within `tol` of a wall, and a cut past a wall that falls between two
//! centres is read at no centre at all: a 0.05 mm overcut of a bore wall
//! on a 0.625 mm lattice put every centre of its ring within 0.01 mm of
//! the wall, and most of the ring between the centres.
//!
//! So each clean column whose cell holds a wall is judged again on a
//! sub-lattice of that one cell: the moves whose tool can reach the cell
//! are cut again into it with the same atoms, and the same `deviate` law
//! (the slack included) judges each sub-column. A convicted sub-column
//! convicts the column, at the sub-lattice's worst depth. A cell holds a
//! wall when its column was absolved by the slack, or when the part top
//! steps by more than one cell (steeper than 45 degrees) to one of its
//! eight neighbours, or ends there - also when its own centre stands in
//! air beside the part (a through bore's ring).
//!
//! - **Only where the facets are the surface.** The sub-cell is finer
//!   than a coarse mesh's chord sagitta, so on a mesh whose chords stand
//!   off the designed surface by more than `tol` a correct finish pass
//!   reads as a gouge (#689). The caller refines only parts whose facets
//!   are within the verdict's own chord law, and only programs whose
//!   credits (breaks, marks, corner reliefs) are not declared: those
//!   credits are read on the coarse columns.
//!
//! - **Only more strict.** The patch starts as a block at the stock top,
//!   never below the true stock, and a sub-column that no given move
//!   reaches keeps it: a move that the caller leaves out can only hide a
//!   cut, never invent one. Only clean columns are judged again, so a
//!   column that was a gouge stays one, counted once.
//! - **Resolution.** The sub-cell is `2 * tol` (at most `MAX_SUB` sub-cells
//!   for each cell edge), so a cut more than `3 * tol` past a wall always
//!   holds a sub-column centre beyond the slack.
//! - **Budget.** The (wall cell, move) pairs and the sub-cells they cut
//!   are counted. Past `PAIR_BUDGET` or `WORK_BUDGET` the refinement is a
//!   stated refusal (`WALL_REFINE_REFUSAL`), never a silent pass.

use super::cut::{subtract_moves, SimOp};
use super::deviate::{deviate, Deviation};
use super::dexel::Dexel;
use super::kernel::{part_surface, StockError};

use crate::cl::{Move, MoveKind};
use crate::geometry::{Point3, Triangle};

/// Sub-cells along one edge of a cell, at most.
pub const MAX_SUB: usize = 32;

/// The (wall cell, move) pairs one refinement will cut, at most.
pub const PAIR_BUDGET: usize = 4_000_000;

/// The sub-cells (pairs times sub-cells of a patch) one refinement will
/// cut, at most.
pub const WORK_BUDGET: usize = 1 << 29;

/// The refusal past the budget, said once.
pub const WALL_REFINE_REFUSAL: &str =
    "wall refinement: the program cuts too many wall cells for a sub-cell verdict on this lattice";

/// Judge again, on a finer lattice, each clean column of `dex` whose cell
/// holds a part wall (`dev` is the verdict of `deviate(dex, facets,
/// dev.tol)`). `ops` are the cuts that made `dex`, in the same frame.
/// Returns the count of columns that the refinement convicted.
pub fn refine_walls(dev: &mut Deviation, dex: &Dexel, facets: &[Triangle], ops: &[SimOp]) -> Result<usize, StockError> {
    let n = dex.nx.saturating_mul(dex.ny);
    if dev.cells_x != dex.nx || dev.cells_y != dex.ny || dev.dev.len() != n {
        return Err(StockError::Invalid(format!(
            "wall refinement: the verdict is {}x{} cells, the grid {}x{}",
            dev.cells_x, dev.cells_y, dex.nx, dex.ny
        )));
    }
    let tol = dev.tol;
    if !(tol.is_finite() && tol >= 0.0) || ops.is_empty() || facets.is_empty() {
        return Ok(0);
    }
    let part = part_surface(facets, dex.x0, dex.y0, dex.cell, dex.nx, dex.ny);
    let (slot, walls) = wall_cells(dev, dex, &part, tol);
    if walls.is_empty() {
        return Ok(0);
    }
    let sub = if tol > 0.0 { ((dex.cell / (2.0 * tol)).ceil() as usize).clamp(1, MAX_SUB) } else { MAX_SUB };
    let moves = pair_moves(dex, &slot, walls.len(), ops, sub.saturating_mul(sub))?;
    let mut near: Vec<Vec<usize>> = vec![Vec::new(); walls.len()];
    for (fi, t) in facets.iter().enumerate() {
        let (a, b, c) = (t.a, t.b, t.c);
        if !(a.is_finite() && b.is_finite() && c.is_finite()) {
            continue;
        }
        let (lo, hi) = (a.x.min(b.x).min(c.x) - tol, a.x.max(b.x).max(c.x) + tol);
        let (blo, bhi) = (a.y.min(b.y).min(c.y) - tol, a.y.max(b.y).max(c.y) + tol);
        for k in cells_in(dex, lo, hi, blo, bhi) {
            if let Some(w) = slot.get(k).copied().filter(|w| *w != usize::MAX)
                && let Some(list) = near.get_mut(w)
            {
                list.push(fi);
            }
        }
    }
    let fine = dex.cell / sub as f64;
    let chord_tol = (fine * 0.25).max(1e-9);
    let a2 = dex.cell * dex.cell;
    let mut convicted = 0usize;
    for (w, &k) in walls.iter().enumerate() {
        let Some(cuts) = moves.get(w).filter(|m| !m.is_empty()) else { continue };
        let (ix, iy) = (k % dex.nx, k / dex.nx);
        let (x0, y0) = (dex.x0 + ix as f64 * dex.cell, dex.y0 + iy as f64 * dex.cell);
        let mut patch = Dexel::block(x0, y0, x0 + dex.cell, y0 + dex.cell, dex.stock_z, fine)?;
        patch.history = None; // a verdict patch, never carried
        for &(oi, mi) in cuts {
            if let Some(op) = ops.get(oi)
                && let Some(one) = op.moves.get(mi..=mi)
            {
                subtract_moves(&mut patch, op, one, chord_tol);
            }
        }
        let local: Vec<Triangle> = near.get(w).into_iter().flatten().filter_map(|fi| facets.get(*fi).copied()).collect();
        let pd = deviate(&patch, &local, tol)?;
        if pd.gouge_cells == 0 || !pd.max_gouge.is_finite() {
            continue;
        }
        convicted += 1;
        if let Some(v) = dev.dev.get_mut(k) {
            *v = -pd.max_gouge;
        }
        dev.gouge_cells += 1;
        dev.gouge_volume += pd.gouge_volume.min(pd.max_gouge * a2);
        if pd.max_gouge > dev.max_gouge {
            dev.max_gouge = pd.max_gouge;
            dev.max_gouge_at = pd.max_gouge_at.or(Some(Point3::new(x0 + dex.cell * 0.5, y0 + dex.cell * 0.5, dex.top_at(k))));
        }
    }
    Ok(convicted)
}

/// The clean columns whose cell holds a wall: the slot of each column in
/// the wall list (`usize::MAX` for none), and the list.
fn wall_cells(dev: &Deviation, dex: &Dexel, part: &[f64], tol: f64) -> (Vec<usize>, Vec<usize>) {
    let n = part.len();
    let mut slot = vec![usize::MAX; n];
    let mut walls: Vec<usize> = Vec::new();
    let steep = |a: f64, b: f64| match (a.is_finite(), b.is_finite()) {
        (true, true) => (a - b).abs() > dex.cell,
        (false, false) => false,
        _ => true,
    };
    for k in 0..n {
        let sim = dex.top_at(k);
        let p = part.get(k).copied().unwrap_or(f64::NAN);
        // A column already convicted stays as it is (counted once). A
        // column whose centre stands in air (NaN) is read again when its
        // cell borders the part: the overcut can lie in its cell alone.
        if !sim.is_finite() || dev.dev.get(k).is_none_or(|v| *v < -tol) {
            continue;
        }
        let absolved = p.is_finite() && sim - p < -tol;
        let (ix, iy) = ((k % dex.nx) as i64, (k / dex.nx) as i64);
        let mut wall = absolved;
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            if wall {
                break;
            }
            let (jx, jy) = (ix + dx, iy + dy);
            if jx < 0 || jy < 0 || jx >= dex.nx as i64 || jy >= dex.ny as i64 {
                continue;
            }
            let q = part.get(jx as usize + jy as usize * dex.nx).copied().unwrap_or(f64::NAN);
            wall = steep(p, q);
        }
        if wall && let Some(s) = slot.get_mut(k) {
            *s = walls.len();
            walls.push(k);
        }
    }
    (slot, walls)
}

/// For each wall cell, the (op, move) pairs whose tool can reach it. A
/// line is read in pieces of at most one cell, each piece's box grown by
/// the tool radius; an arc by its whole reach. Past the budget, refused.
fn pair_moves(
    dex: &Dexel,
    slot: &[usize],
    walls: usize,
    ops: &[SimOp],
    per_pair: usize,
) -> Result<Vec<Vec<(usize, usize)>>, StockError> {
    let mut moves: Vec<Vec<(usize, usize)>> = vec![Vec::new(); walls];
    let mut seen: Vec<(usize, usize)> = vec![(usize::MAX, usize::MAX); walls];
    let (mut pairs, mut work) = (0usize, 0usize);
    for (oi, op) in ops.iter().enumerate() {
        if !(op.radius.is_finite() && op.radius >= 0.0) {
            continue;
        }
        for (mi, m) in op.moves.iter().enumerate() {
            if m.kind == MoveKind::Rapid || !m.is_finite() {
                continue;
            }
            if m.arc.is_none() && m.from.z.min(m.to.z) >= dex.stock_z {
                continue; // the tip stays above the stock: it cuts nothing
            }
            for (lo, hi, blo, bhi) in pieces(m, op.radius, dex.cell) {
                for k in cells_in(dex, lo, hi, blo, bhi) {
                    let Some(w) = slot.get(k).copied().filter(|w| *w != usize::MAX) else { continue };
                    if seen.get(w) == Some(&(oi, mi)) {
                        continue;
                    }
                    if let Some(s) = seen.get_mut(w) {
                        *s = (oi, mi);
                    }
                    pairs += 1;
                    work = work.saturating_add(per_pair);
                    if pairs > PAIR_BUDGET || work > WORK_BUDGET {
                        return Err(StockError::Invalid(WALL_REFINE_REFUSAL.into()));
                    }
                    if let Some(list) = moves.get_mut(w) {
                        list.push((oi, mi));
                    }
                }
            }
        }
    }
    Ok(moves)
}

/// The boxes (`x lo..hi`, `y lo..hi`) a move's tool can reach: a line in
/// pieces at most `step` long, an arc in one box of its whole reach.
fn pieces(m: &Move, radius: f64, step: f64) -> Vec<(f64, f64, f64, f64)> {
    let grow = radius + arc_reach(m);
    let (f, t) = (m.from, m.to);
    let len = (t.x - f.x).hypot(t.y - f.y);
    let parts = if m.arc.is_some() || !(len.is_finite() && step > 0.0) {
        1
    } else {
        ((len / step).ceil() as usize).clamp(1, 1 << 20)
    };
    (0..parts)
        .map(|i| {
            let (s0, s1) = (i as f64 / parts as f64, (i + 1) as f64 / parts as f64);
            let (ax, ay) = (f.x + (t.x - f.x) * s0, f.y + (t.y - f.y) * s0);
            let (bx, by) = (f.x + (t.x - f.x) * s1, f.y + (t.y - f.y) * s1);
            (ax.min(bx) - grow, ax.max(bx) + grow, ay.min(by) - grow, ay.max(by) + grow)
        })
        .collect()
}

/// How far an arc move can stand off the box of its end points: twice
/// its radius, read in each plane pair (the centre is one plane's pair;
/// reading all of them is never less).
fn arc_reach(m: &Move) -> f64 {
    let Some(arc) = m.arc else { return 0.0 };
    let (c, f) = (arc.center, m.from);
    let pairs = [(f.x, f.y), (f.y, f.x), (f.x, f.z), (f.z, f.x), (f.y, f.z), (f.z, f.y)];
    let r = pairs.iter().map(|(a, b)| (a - c.x).hypot(b - c.y)).fold(0.0f64, f64::max);
    if r.is_finite() { 2.0 * r } else { 0.0 }
}

/// The column indices of `dex` whose cells meet the box `x lo..hi`,
/// `y blo..bhi` (clamped to the grid; empty when the box misses it).
fn cells_in(dex: &Dexel, lo: f64, hi: f64, blo: f64, bhi: f64) -> impl Iterator<Item = usize> + '_ {
    let fx = |v: f64, o: f64| ((v - o) / dex.cell).floor();
    let (i0, i1) = (fx(lo, dex.x0), fx(hi, dex.x0));
    let (j0, j1) = (fx(blo, dex.y0), fx(bhi, dex.y0));
    let (nx, ny) = (dex.nx as f64, dex.ny as f64);
    let miss = !(i0.is_finite() && i1.is_finite() && j0.is_finite() && j1.is_finite())
        || i1 < 0.0
        || j1 < 0.0
        || i0 >= nx
        || j0 >= ny;
    let (i0, i1) = (i0.max(0.0) as usize, i1.min(nx - 1.0).max(0.0) as usize);
    let (j0, j1) = (j0.max(0.0) as usize, j1.min(ny - 1.0).max(0.0) as usize);
    let (j0, j1) = if miss { (1, 0) } else { (j0, j1) };
    (j0..=j1).flat_map(move |j| (i0..=i1).map(move |i| i + j * dex.nx))
}
