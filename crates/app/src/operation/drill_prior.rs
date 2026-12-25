//! The program ahead of one operation, cut at most once and only when a
//! law asks (issue #89, after #96's review): the drilling laws (reach,
//! R plane, holder) and verify's vertical-rapid law both read the grid
//! the setup's earlier operations leave standing, and both ask only
//! when the raw stock would refuse - a clean job never simulates.
//!
//! A lathe's axial drill reads the grid revolved ([`revolved_surface`]):
//! the spindle turns the work under every turning pass, so a column cut
//! anywhere on a ring about the axis is cut all the way round it.
//!
//! Provenance: our own design notes (lazy evaluation of the re-machining
//! rest grid; a body of revolution's surface as a function of radius);
//! no vendor material consulted.

use crate::geo2d::{Point2, Region};
use crate::rest::PriorPlan;
use crate::stock_sim::{Columns, Dexel, ProgramAhead, StockAtStart};

#[cfg(test)]
mod stock_chain_tests;

/// Whether an operation's verdict reads the program ahead, so its stamp
/// must digest it (issue #109): Pocket3D's rest and the Drill laws, and
/// every unposed op - verify's prior acquittal and the turned family's
/// pilot and facing credits are read exactly when no 3+2 frame stands
/// (`job::collect_job`'s `verify_prior`). A posed op reads none of it.
pub(crate) fn reads_prior(params: &super::OpParams) -> bool {
    matches!(params.kind(), super::OpType::Pocket3D | super::OpType::Drill) || params.tilt().is_none()
}

/// The plan, simulated on first [`PriorCell::get`] (and, for the
/// traverse law, on first [`PriorCell::sure`]). A plan that cannot be
/// cut (a posed predecessor the column grid refuses) is logged and read
/// as unknown - the raw stock, never air. #6555: a thin view over the
/// operation's [`StockAtStart`].
pub struct PriorCell(StockAtStart<PriorPlan>);

impl ProgramAhead for PriorPlan {
    fn left(&self) -> Result<Dexel, String> {
        self.simulate()
    }

    fn sure(&self) -> Result<Dexel, String> {
        self.simulate_sure()
    }

    fn setup_sure(&self) -> Result<Dexel, String> {
        self.simulate_setup_sure()
    }
}

impl PriorCell {
    pub(super) fn new(plan: Option<PriorPlan>) -> Self {
        Self(StockAtStart::new(plan))
    }

    pub(super) fn set_yaw(&mut self, origin: [f64; 2], angle_rad: f64) {
        self.0.set_yaw(Point2::new(origin[0], origin[1]), angle_rad);
    }

    pub(super) fn clear_yaw(&mut self) {
        self.0.clear_yaw();
    }

    /// The grid the program ahead leaves standing, or `None` when
    /// nothing ahead has cut, or what it cut cannot be read.
    pub(super) fn get(&mut self) -> Option<&Dexel> {
        self.0.left()
    }

    /// #6224: the grid the program ahead SURELY cut, each column an upper
    /// bound of its whole cell ([`PriorPlan::simulate_sure`]); `None`
    /// when nothing ahead has cut, or no sure grid can be read.
    pub(super) fn sure(&mut self) -> Option<&Dexel> {
        self.0.sure()
    }

    /// #7236: the grid the operations ahead in this setup SURELY cut over
    /// the stock that entered the setup read uncut
    /// ([`PriorPlan::simulate_setup_sure`]); `None` when nothing ahead has
    /// cut, or no such grid can be read.
    pub(super) fn setup_sure(&mut self) -> Option<&Dexel> {
        self.0.setup_sure()
    }

    /// #5641: `raw` lowered by the left-standing grid over `region`
    /// ([`StockAtStart::lowered_top`]).
    pub(super) fn lowered_top(&mut self, raw: f64, region: &Region) -> Option<f64> {
        self.0.lowered_top(raw, region)
    }

    /// #1559: the material over `region` above the operation's `top`
    /// ([`StockAtStart::carry_top`]); `raw` is read only for a finite top.
    pub(super) fn carry_top(
        &mut self,
        top: Option<f64>,
        raw: impl FnOnce() -> Option<f64>,
        region: &Region,
    ) -> Option<f64> {
        self.0.carry_top(top, raw, region, super::Z_TOL)
    }

    /// Whether a cutting program ahead is staged (its cut may still be refused).
    pub(super) fn has_ahead(&self) -> bool {
        self.0.has_ahead()
    }

    /// #6555 (S2): the level read over `region` ([`StockAtStart::level_top`]).
    pub(super) fn level_top(
        &mut self,
        top: Option<f64>,
        raw: impl FnOnce() -> Option<f64>,
        region: &Region,
        doubt: Option<crate::stock_sim::Unproven>,
    ) -> crate::stock_sim::LevelTop {
        self.0.level_top(top, raw, region, super::Z_TOL, doubt)
    }

    /// A cell whose two grids are already cut - a test reads which of
    /// them a caller takes (#5837, #6260).
    #[cfg(test)]
    pub(super) fn of_grids(centre: Option<Dexel>, sure: Option<Dexel>) -> Self {
        Self(StockAtStart::of_grids(centre, sure))
    }
}

/// The program ahead verify's laws and the level read take (#96 review),
/// and, when a cutting operation is ahead but none is staged, the reason
/// the level read names (#6555 S2). `(upright, unposed)`: no 3+2 frame
/// and a trusted carry; no 3+2 frame. A wire op stages nothing. An
/// unreadable program is logged and read as the raw stock.
pub(super) fn stage(
    world: &super::World,
    op_name: &str,
    setup: Option<&str>,
    tool_r: f64,
    wire: bool,
    (upright, unposed): (bool, bool),
) -> (Option<PriorPlan>, Option<crate::stock_sim::Unproven>) {
    use crate::stock_sim::Unproven;
    if wire {
        return (None, None);
    }
    let not_staged = if unposed { Unproven::CarriedDistrusted } else { Unproven::TiltedFrame };
    match crate::rest::prior_plan(world, op_name, setup, tool_r) {
        Ok(None) => (None, None),
        Ok(Some(p)) if upright => (Some(p), None),
        Ok(Some(_)) => (None, Some(not_staged)),
        Err(e) if upright => {
            tracing::warn!(op = %op_name, "the program ahead is unreadable for the rapid law, raw stock stands: {e}");
            (None, Some(Unproven::StockUnreadable(e)))
        }
        Err(_) => (None, Some(not_staged)),
    }
}

/// The prior grid as one drill reads it: under the disk on a mill
/// ([`crate::verify::prior_surface`]), revolved about the axis for a
/// lathe's axial hole ([`revolved_surface`]).
#[derive(Clone, Copy)]
pub(super) struct PriorRead<'a> {
    pub dex: &'a Dexel,
    pub revolved: bool,
}

impl PriorRead<'_> {
    /// The disk is padded by half a cell's diagonal (review nit): a
    /// cell whose centre falls just outside `r` can still hold
    /// material inside it.
    pub(super) fn surface(&self, q: Point2, r: f64) -> Option<f64> {
        let r = r + self.dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2;
        let cols = Columns::of_grid(self.dex);
        if self.revolved { revolved_surface(&cols, q, r) } else { crate::verify::prior_surface(&cols, q, r) }
    }

    /// Like [`Self::surface`], but reads carried continuous spans when
    /// retained so an undercut air gap or cut-through overhang is seen as
    /// air (#5622).
    pub(super) fn material_top(&self, q: Point2, r: f64, z_slack: f64) -> Option<f64> {
        let r = r + self.dex.cell.abs() * std::f64::consts::FRAC_1_SQRT_2;
        let cols = Columns::of_grid(self.dex);
        if self.revolved { revolved_surface(&cols, q, r) } else { crate::verify::prior_material_top(&cols, q, r, z_slack) }
    }
}

/// The highest material the prior grid holds over the disk (`c`, `r`)
/// of a work turning about `c` (a lathe's axial hole, on the spindle):
/// at each radius sampled out to `r`, the LOWEST of four compass cells
/// on that ring (the spindle carried any cut all the way round; fewer
/// samples can only read higher), then the highest of those rings.
/// `None` when no ring is on the grid or a height is unreadable - an
/// unknown prior is the raw stock.
fn revolved_surface(dex: &Columns<'_>, c: Point2, r: f64) -> Option<f64> {
    if !(r.is_finite() && r >= 0.0 && dex.cell() > 0.0 && c.x.is_finite() && c.y.is_finite()) {
        return None;
    }
    let step = dex.cell() * 0.5;
    let n = (r / step).ceil();
    if !n.is_finite() || n > 1.0e5 {
        return None; // too many rings to read: unknown, never a clamped short read
    }
    let n = n as usize;
    let mut top: Option<f64> = None;
    for i in 0..=n {
        let rho = (i as f64 * step).min(r);
        let mut ring: Option<f64> = None;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            if let Some((ix, iy)) = dex.col(Point2::new(c.x + dx * rho, c.y + dy * rho)) {
                let z = dex.top_at(ix, iy);
                if z.is_nan() {
                    return None;
                }
                ring = Some(ring.map_or(z, |t| t.min(z)));
            }
        }
        if let Some(z) = ring {
            top = Some(top.map_or(z, |t| t.max(z)));
        }
    }
    top
}

/// #2443 review: the highest material over each hole's drill disk
/// (radius `r`), aligned with `holes`, for Auto's cycle choice
/// (`CycleParams::material_top`): the part and the raw stock first, then,
/// only where the raw stock stands above a mouth, the stock the program
/// ahead leaves (cutting the program ahead costs, so it is read only
/// then). NaN where nothing stands over a hole: the mouth alone.
pub(super) fn material_tops(
    holes: &[crate::drilling::Hole],
    part: &[crate::geometry::Triangle],
    stock: &[crate::geometry::Triangle],
    r: f64,
    prior: &mut PriorCell,
    revolved: bool,
) -> Vec<f64> {
    let read = |pr: Option<PriorRead<'_>>| -> Vec<f64> {
        holes
            .iter()
            .map(|h| {
                let pb = pr.as_ref().and_then(|p| p.surface(h.xy, r));
                super::drill_reach::top_over(part, stock, h.xy.x, h.xy.y, r, pb).unwrap_or(f64::NAN)
            })
            .collect()
    };
    let raw = read(None);
    if !raw.iter().zip(holes).any(|(t, h)| *t > h.entry_z + 1e-6) {
        return raw;
    }
    match prior.get() {
        Some(dex) => read(Some(PriorRead { dex, revolved })),
        None => raw,
    }
}
