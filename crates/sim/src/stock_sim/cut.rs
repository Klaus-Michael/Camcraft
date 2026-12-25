//! Split from `stock_sim.rs` by M5.0.1; structure only.

use super::kernel::{cells_across, MAX_CELLS_PER_AXIS, StockError, part_surface};
use super::dexel::Dexel;

use crate::cl::{Move, MoveKind};
use crate::geometry::Triangle;
/// One operation's claim on the stock: its cached moves and the tool
/// that cut them. `ball` picks the exact sphere atom for a ball nose
/// and leaves the flat-disc atom for everything whose final hole or
/// groove IS its cylinder (end mills, drills, taps). `corner` picks
/// the rounded atom for a bull nose (M13.1) or an axial boring bar (#7452).
/// The corner radius is positive and can extend the arc past the axis.
/// `cone` picks the exact cone atom for a chamfer mill (M2.4 B): the
/// cotangent of the cone's half-angle from the axis, moves read as the
/// path of the virtual sharp on the axis. `ball`, `cone` and `corner`
/// are the kind's exclusive choice upstream, and `simulate` refuses
/// any contradictory pair rather than silently preferring one atom -
/// except `cone` with `corner`, a flat- or ball-tip taper (#3371, the
/// pair law of `taper_tip`).
#[derive(Clone, Copy, Debug)]
pub struct SimOp<'a> {
    pub moves: &'a [Move],
    pub radius: f64,
    pub ball: bool,
    pub cone: Option<f64>,
    /// Radius of the arc tangent to the wall and the programmed bottom. The arc can extend past the axis.
    pub corner: Option<f64>,
}

/// The lattice law, stated once (and the same numbers `envelope_scan`
/// has always used): an eighth of the smallest tool radius sees every
/// scallop the tolerance must keep, and the span growth keeps the
/// grid honest on dust motes and stadiums alike.
#[must_use]
pub fn auto_cell(min_radius: f64, span_x: f64, span_y: f64) -> f64 {
    (min_radius * 0.125)
        .max(1e-4)
        .max(span_x / 1023.0)
        .max(span_y / 1023.0)
}

impl Dexel {
    /// The stock solid as a grid. Box and cylinder are analytic - the
    /// cylinder's columns outside its own circle start as air, so a
    /// sweep never finds material in the machine's world beside the
    /// round. `FromModel` carries its facets in the world, not the
    /// enum, so it builds through `from_facets` - a refusal with the
    /// right answer in its words, never a silent box.
    pub fn from_shape(shape: &crate::stock::StockShape, cell: f64) -> Result<Self, StockError> {
        use crate::stock::StockShape as S;
        match shape {
            S::Box { dx, dy, dz } => {
                if !(dx.is_finite() && dy.is_finite() && dz.is_finite() && *dx > 0.0 && *dy > 0.0 && *dz > 0.0)
                {
                    return Err(StockError::Invalid("box stock needs finite positive dx, dy, dz".into()));
                }
                Self::block(-dx / 2.0, -dy / 2.0, dx / 2.0, dy / 2.0, *dz, cell)
            }
            S::Cylinder { diameter, height } => {
                if !(diameter.is_finite() && height.is_finite() && *diameter > 0.0 && *height > 0.0)
                {
                    return Err(StockError::Invalid("cylinder stock needs finite positive diameter, height".into()));
                }
                let mut dex = Self::block(
                    -diameter / 2.0,
                    -diameter / 2.0,
                    diameter / 2.0,
                    diameter / 2.0,
                    *height,
                    cell,
                )?;
                // Tile-aware air (M5.3 E2): the same `hypot` cell law
                // on the ring the circle crosses, one number for the
                // tiles wholly outside it.
                dex.air_outside_circle(*diameter / 2.0);
                Ok(dex)
            }
            S::FromModel { .. } => Err(StockError::Invalid(
                "model stock builds from its facets: Dexel::from_facets".into(),
            )),
        }
    }

    /// Stock that IS a mesh (stock-from-model): every column starts at
    /// the mesh's own top, air where no facet covers - `part_surface`
    /// read once as an initial state instead of a verdict. The one
    /// cell of margin keeps a sweep that starts exactly on the bbox
    /// edge inside the grid that must judge it.
    pub fn from_facets(facets: &[Triangle], cell: f64) -> Result<Self, StockError> {
        if !(cell.is_finite() && cell > 0.0) {
            return Err(StockError::Invalid(format!("cell {cell} is not finite-positive")));
        }
        let (mut bx0, mut by0, mut bz1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let (mut bx1, mut by1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for t in facets {
            for v in [t.a, t.b, t.c] {
                if !(v.x.is_finite() && v.y.is_finite() && v.z.is_finite()) {
                    return Err(StockError::Invalid("stock mesh has a non-finite vertex".into()));
                }
                bx0 = bx0.min(v.x);
                bx1 = bx1.max(v.x);
                by0 = by0.min(v.y);
                by1 = by1.max(v.y);
                bz1 = bz1.max(v.z);
            }
        }
        if facets.is_empty() || bx1 <= bx0 || by1 <= by0 {
            return Err(StockError::Invalid(
                "stock mesh is empty or flat in XY: nothing to simulate against".into(),
            ));
        }
        let (x0, y0) = (bx0 - cell, by0 - cell);
        // `cells_across` (#4012), then the one cell of margin each side.
        let nx = cells_across(bx1 - bx0, cell) + 2;
        let ny = cells_across(by1 - by0, cell) + 2;
        if nx > MAX_CELLS_PER_AXIS || ny > MAX_CELLS_PER_AXIS {
            return Err(StockError::Invalid(format!(
                "grid would be {nx}x{ny} cells; at most {MAX_CELLS_PER_AXIS} per axis"
            )));
        }
        // The mesh's own surface, wrapped into tiles: most of a
        // model's bounding box is air or full height, and those runs
        // cost one number each, not a cell apiece (M5.3 E2).
        Ok(Dexel::from_grid(
            x0,
            y0,
            cell,
            nx,
            ny,
            if bz1.is_finite() { bz1 } else { 0.0 },
            part_surface(facets, x0, y0, cell, nx, ny),
        ))
    }
}

/// Run the program: each op's moves, in order, through the same grid.
/// Refusals happen BEFORE any subtraction, so a bad op cannot leave a
/// half-run grid that looks like a sim.
pub fn simulate(dex: &mut Dexel, ops: &[SimOp]) -> Result<(), StockError> {
    check_ops(ops)?;
    // The column atom is an UPRIGHT solid: every subtract below reads
    // the tool as standing on +Z whatever `Move::axis` says. A posed
    // move cut that way is the tilted program judged as an upright
    // one - a silent wrong verdict - so the column arm refuses it by
    // name, before a single column is lowered. The field arm reads the
    // pose (`field_cut`); a caller that wants posed stock asks it.
    for (i, op) in ops.iter().enumerate() {
        if let Some(k) = first_posed(op.moves) {
            return Err(StockError::Invalid(format!(
                "op {i} move {k}: {POSED_REFUSAL}"
            )));
        }
    }
    // A display lattice cut: the chord budget follows the cell the
    // viewer chose, which is honest for what this is - a picture of
    // stock being removed. The VERDICT scan (`envelope_scan`) keeps
    // the stricter quarter-tolerance law, because a measurement may
    // never be coarser than the promise it measures.
    // The history is taken out and grown in place (`Arc::make_mut` copies it only when another stock shares it):
    // copying it on every call made a program cut one move per call quadratic in its moves. On any refusal the
    // history goes back exactly as it was (add_ops only appends cuts).
    let mut history = dex.history.take();
    if let Some(arc) = &mut history {
        let h = std::sync::Arc::make_mut(arc);
        let n = h.cuts.len();
        let read = h.add_ops(ops).and_then(|()| if h.active { h.read(false).map(Some) } else { Ok(None) });
        match read {
            Ok(Some(r)) => {
                *dex = r.dex;
                return Ok(());
            }
            Ok(None) => {}
            // Past the exact read's budgets (a whole-model rough leaves thousands of sweeps) the columns
            // take the cut, as `Body::carry_side` takes the column hull at the turn: refused, the app
            // judged every later op against the uncut block. The history keeps its cuts, unread.
            Err(e) if e == super::carry_exact::READ_BUDGET || e == super::carry_history::RAY_SPENT => h.active = false,
            Err(e) => {
                h.truncate_cuts(n);
                dex.history = history;
                return Err(StockError::Invalid(e));
            }
        }
    }
    let chord_tol = (dex.cell * 0.25).max(1e-9);
    for op in ops {
        subtract_moves(dex, op, op.moves, chord_tol);
    }
    dex.history = history;
    Ok(())
}

/// Subtract `moves` (a contiguous slice of `op.moves`) from `dex` using
/// `op`'s cutter atom. Shared by `simulate` and the NC rapid-stock probe.
pub(crate) fn subtract_moves(dex: &mut Dexel, op: &SimOp, moves: &[Move], chord_tol: f64) {
    let tip = super::taper_tip::TaperTip::of(op);
    for m in moves {
        match (tip, op.cone, op.corner) {
            (Some(t), _, _) => dex.subtract_tip(m, op.radius, t, chord_tol),
            (None, Some(cot), _) => dex.subtract_cone(m, op.radius, cot, chord_tol),
            (None, None, Some(c)) => dex.subtract_bull(m, op.radius, c, chord_tol),
            (None, None, None) if op.ball => dex.subtract_ball(m, op.radius, chord_tol),
            (None, None, None) => dex.subtract(m, op.radius, chord_tol),
        }
    }
}

/// The column engine's refusal of a tilted tool, said once so every
/// caller (the post gate's not-judged line included) quotes one text.
pub const POSED_REFUSAL: &str = "posed moves are not modelled by the column engine (its atoms stand upright on +Z; a tilted tool cut upright is a wrong verdict)";

/// The first CUTTING move whose tool axis is not upright: `Some(a)`
/// with `a` anything but a positive multiple of +Z (a non-finite axis
/// counts - it states no upright pose either). `None` axes and an
/// explicit +Z stamp are the prismatic case the column atoms model
/// exactly; rapids touch nothing on either arm (RS-274 G0), so a
/// posed rapid changes no verdict and is not refused.
#[must_use]
pub fn first_posed(moves: &[Move]) -> Option<usize> {
    moves.iter().position(|m| {
        m.kind != MoveKind::Rapid
            && m.axis.is_some_and(|a| {
                !(a[0] == 0.0 && a[1] == 0.0 && a[2].is_finite() && a[2] > 0.0)
            })
    })
}

/// The program's input gate, shared by both sim arms (M7.1 C): a
/// refusal the seam states identically whichever engine was asked,
/// so a verdict never depends on which backend a call happened to
/// build. Checked BEFORE any subtraction, so a bad op cannot leave
/// a half-run stock that looks like a sim.
pub(crate) fn check_ops(ops: &[SimOp]) -> Result<(), StockError> {
    for (i, op) in ops.iter().enumerate() {
        if !(op.radius.is_finite() && op.radius > 0.0) {
            return Err(StockError::Invalid(format!(
                "op {i} tool radius {} is not finite-positive",
                op.radius
            )));
        }
        if !op.moves.iter().all(|m| m.is_finite()) {
            return Err(StockError::Invalid(format!(
                "op {i} carries a non-finite move - the sim refuses instead of cutting nothing silently"
            )));
        }
        if op.ball && op.cone.is_some() && op.corner.is_none() {
            return Err(StockError::Invalid(format!(
                "op {i} asks for a ball and a cone at once - no tool is both"
            )));
        }
        if op.cone.is_some() && op.corner.is_some() {
            super::taper_tip::check_tip(i, op)?;
        } else if let Some(c) = op.corner {
            if op.ball {
                return Err(StockError::Invalid(format!(
                    "op {i} asks for a bull-nose corner on a ball or a cone - no tool is both"
                )));
            }
            if !(c.is_finite() && c > 0.0) {
                return Err(StockError::Invalid(format!(
                    "op {i} rounded corner radius {c} is not finite-positive"
                )));
            }
        }
        if op.cone.is_some_and(|c| !(c.is_finite() && c > 0.0)) {
            return Err(StockError::Invalid(format!(
                "op {i} cone slope {:?} is not finite-positive",
                op.cone
            )));
        }
    }
    Ok(())
}

impl SimOp<'_> {
    /// An exceptional operation needs the original batch to preserve its
    /// diagnostic order and operation index.
    #[must_use]
    pub fn needs_column_batch_validation(&self) -> bool {
        check_ops(std::slice::from_ref(self)).is_err() || first_posed(self.moves).is_some()
    }
}

impl Dexel {
    /// True for a lattice whose prior sweeps do not affect the next cut's
    /// validation or geometry through a carried body.
    #[must_use]
    pub fn has_plain_column_history(&self) -> bool {
        self.history.as_ref().is_none_or(|h| !h.active && h.entry.is_none() && h.mesh.is_none() && h.clips.is_empty())
    }

    /// A same-setup prior keeps no cut records (#8212): the grid tiles carry
    /// the result of each cut. A history without records answers no exact
    /// read - it acts as no history, and every reader falls back to the
    /// column tops (the `record` flag guards them; a lying bar's finite
    /// floor once reached a reader the box fixtures never did, #8703).
    /// Later cuts still run every refusal in `add_ops`; only the storing of
    /// a cut stops. Call on a fresh grid, before its first cut.
    pub fn drop_cut_records(&mut self) {
        if let Some(arc) = &mut self.history {
            let h = std::sync::Arc::make_mut(arc);
            h.record = false;
            // A record-free prior is never an exact read's history: the
            // active-filtered readers stay on the column path as well.
            h.active = false;
            h.cuts.clear();
            h.reach_cache.clear();
        }
    }

    /// Resident allocation for a plain column used by the prior cache.
    /// Charge the full payload of each receipt even if it shares an Arc.
    #[must_use]
    pub fn prior_cache_bytes(&self) -> usize {
        use super::tiles::{TILE, Tile};
        use std::mem::size_of;

        let slots = self.tiles.capacity().saturating_mul(size_of::<Option<Tile>>());
        let cut_tiles = self.tiles.iter().filter(|t| matches!(t, Some(Tile::Cut(_)))).count();
        let columns = cut_tiles.saturating_mul(size_of::<[f64; TILE * TILE]>());
        let history = self.history.as_ref().map_or(0, |h| {
            use super::carry_history::{Cut, History};
            use super::carry_profile::Profile;
            use super::field_sweep::Sweep;

            let records = h.cuts.capacity().saturating_mul(size_of::<Cut>());
            let payload = h.cuts.len().saturating_mul(size_of::<Profile>() + size_of::<Sweep>() + 4 * size_of::<usize>());
            (size_of::<History>() + 2 * size_of::<usize>()).saturating_add(records).saturating_add(payload)
        });
        size_of::<Self>().saturating_add(slots).saturating_add(columns).saturating_add(history)
    }
}

#[cfg(test)]
#[path = "cut_history_tests.rs"]
mod history_tests;
