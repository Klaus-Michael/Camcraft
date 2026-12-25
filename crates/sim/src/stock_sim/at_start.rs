//! #6555 (S1b): the stock at the start of one operation - the program ahead cut at most once, on the first read, and one law for the top of the first level of a depth ladder; our own design notes (lazy evaluation of a rest grid, a lattice read padded by one cell diagonal), no vendor material consulted.
//!
//! The grid the program ahead leaves standing ([`StockAtStart::left`])
//! keeps one height per cell, read at the cell centre. It is no proof
//! of air (see `sure.rs`): it may lower a feed level only. A law that
//! acquits a rapid, a plunge or an undercut reads [`StockAtStart::sure`].
//!
//! A program that cannot be cut, or a yawed copy that cannot be built,
//! reads as unknown: the raw stock stands, never air.

use super::{Columns, Dexel};
use crate::geo2d::{Point2, Region};

/// The program ahead of one operation, cut on demand. Each method runs
/// one full cut; [`StockAtStart`] calls each at most once.
pub trait ProgramAhead {
    /// The grid that the program ahead leaves standing.
    fn left(&self) -> Result<Dexel, String>;
    /// The grid that the program ahead surely cut: each column bounds
    /// its whole cell from above (`simulate_sure`).
    fn sure(&self) -> Result<Dexel, String>;
    /// #7236: the grid that the operations ahead in THIS setup surely
    /// cut, over the stock that entered the setup read uncut - a bound
    /// of the material from above where [`ProgramAhead::sure`] has no
    /// grid (a carried stock). By default the sure grid itself.
    fn setup_sure(&self) -> Result<Dexel, String> {
        self.sure()
    }
}

/// The stock at the start of one operation: the program ahead (or none)
/// and its two grids, each cut once on the first read, with a copy
/// turned by the work offset's yaw when one is set.
pub struct StockAtStart<P> {
    ahead: Option<P>,
    yaw: Option<(Point2, f64)>,
    left: Lazy,
    sure: Lazy,
    setup_sure: Lazy,
}

/// One grid of the program ahead, cut once, and its yawed copy.
#[derive(Default)]
struct Lazy {
    cut: bool,
    dex: Option<Dexel>,
    rot: Option<Dexel>,
}

impl Lazy {
    fn read<P>(&mut self, ahead: Option<&P>, yaw: Option<(Point2, f64)>, cut: fn(&P) -> Result<Dexel, String>) -> Option<&Dexel> {
        if !self.cut {
            self.cut = true;
            match ahead.map(cut) {
                Some(Ok(d)) => self.dex = Some(d),
                Some(Err(e)) => tracing::warn!("the program ahead could not be cut, the raw stock stands: {e}"),
                None => {}
            }
        }
        if let Some((origin, angle_rad)) = yaw {
            if self.rot.is_none()
                && let Some(d) = &self.dex
            {
                match d.rotated_z_conservative(origin, angle_rad) {
                    Ok(r) => self.rot = Some(r),
                    Err(e) => tracing::warn!("the rotated prior stock could not be built, the raw stock stands: {e}"),
                }
            }
            return self.rot.as_ref();
        }
        self.dex.as_ref()
    }
}

impl<P: ProgramAhead> StockAtStart<P> {
    /// The stock before `ahead`; `None` when no cutting operation is ahead.
    pub fn new(ahead: Option<P>) -> Self {
        Self { ahead, yaw: None, left: Lazy::default(), sure: Lazy::default(), setup_sure: Lazy::default() }
    }

    /// Two grids that are already cut (a test's fixture, or a caller
    /// that holds them). No program is cut on a read.
    pub fn of_grids(left: Option<Dexel>, sure: Option<Dexel>) -> Self {
        let grid = |dex| Lazy { cut: true, dex, rot: None };
        Self { ahead: None, yaw: None, left: grid(left), sure: grid(sure), setup_sure: grid(None) }
    }

    /// Whether a program ahead is held (its cut may still be refused),
    /// or its left-standing grid is given ([`Self::of_grids`]).
    pub fn has_ahead(&self) -> bool {
        self.ahead.is_some() || self.left.dex.is_some()
    }

    /// Read both grids turned by `angle_rad` about `origin` from now on.
    pub fn set_yaw(&mut self, origin: Point2, angle_rad: f64) {
        self.yaw = Some((origin, angle_rad));
        self.left.rot = None;
        self.sure.rot = None;
        self.setup_sure.rot = None;
    }

    /// Read both grids in the setup frame again.
    pub fn clear_yaw(&mut self) {
        self.yaw = None;
        self.left.rot = None;
        self.sure.rot = None;
        self.setup_sure.rot = None;
    }

    /// The grid the program ahead leaves standing, or `None` when nothing
    /// ahead has cut, or what it cut cannot be read.
    pub fn left(&mut self) -> Option<&Dexel> {
        self.left.read(self.ahead.as_ref(), self.yaw, P::left)
    }

    /// The grid the program ahead surely cut, or `None` when nothing ahead
    /// has cut, or no sure grid can be read.
    pub fn sure(&mut self) -> Option<&Dexel> {
        self.sure.read(self.ahead.as_ref(), self.yaw, P::sure)
    }

    /// The grid the operations ahead in this setup surely cut over the
    /// stock that entered it uncut ([`ProgramAhead::setup_sure`]), or
    /// `None` when nothing ahead has cut, or no such grid can be read.
    pub fn setup_sure(&mut self) -> Option<&Dexel> {
        self.setup_sure.read(self.ahead.as_ref(), self.yaw, P::setup_sure)
    }

    /// `raw` (the declared stock's top over `region`) lowered to the
    /// highest column left standing that can meet `region`. `None` when
    /// no grid can be read, or the grid has no verdict there.
    pub fn lowered_top(&mut self, raw: f64, region: &Region) -> Option<f64> {
        let dex = self.left()?;
        region_top(region, &Columns::of_grid(dex)).map(|z| raw.min(z))
    }

    /// [`first_level_top`] with this stock's left-standing grid.
    pub fn carry_top(
        &mut self,
        op_top: Option<f64>,
        raw: impl FnOnce() -> Option<f64>,
        region: &Region,
        tol: f64,
    ) -> Option<f64> {
        first_level_top(op_top, raw, tol, |r| self.lowered_top(r, region))
    }
}

/// #1559, #5641: the top of the material that stands over a region above
/// the operation's top `op_top`, or `None` when nothing stands above it
/// (by more than `tol`). `raw` reads the declared stock's top there, only
/// for a finite `op_top`; `lower` gives what the program ahead leaves of
/// it (`None`: unknown, the raw top stands). `lower` runs only when the raw
/// top stands above `op_top`, so a clean job never cuts the program ahead.
pub fn first_level_top(
    op_top: Option<f64>,
    raw: impl FnOnce() -> Option<f64>,
    tol: f64,
    lower: impl FnOnce(f64) -> Option<f64>,
) -> Option<f64> {
    let top = op_top.filter(|z| z.is_finite())?;
    let raw = raw().filter(|z| *z > top + tol)?;
    let remaining = lower(raw).unwrap_or(raw);
    (remaining > top + tol).then_some(remaining)
}

/// The highest column of `dex` that can meet `region`: every cell whose
/// centre lies within one cell diagonal of the region, so a boundary cell
/// counts (and may keep material at a pocket wall). `None` when no cell is
/// sampled, or a sampled cell has no verdict (NaN): unknown, never air.
pub fn region_top(region: &Region, dex: &Columns<'_>) -> Option<f64> {
    let (cell, o) = (dex.cell(), dex.origin());
    let padded = region.offset(cell * std::f64::consts::SQRT_2).ok()?;
    let (lo, hi) = padded.bounds()?;
    let ix0 = ((lo.x - o.x) / cell).floor().max(0.0) as usize;
    let iy0 = ((lo.y - o.y) / cell).floor().max(0.0) as usize;
    let ix1 = ((hi.x - o.x) / cell)
        .ceil()
        .clamp(0.0, dex.nx() as f64) as usize;
    let iy1 = ((hi.y - o.y) / cell)
        .ceil()
        .clamp(0.0, dex.ny() as f64) as usize;
    let mut top: Option<f64> = None;
    for iy in iy0..iy1 {
        for ix in ix0..ix1 {
            if padded.contains(dex.center(ix, iy)) {
                let z = dex.top_at(ix, iy);
                if z.is_nan() {
                    return None;
                }
                top = Some(top.map_or(z, |a| a.max(z)));
            }
        }
    }
    top.filter(|z| z.is_finite())
}

#[cfg(test)]
#[path = "at_start_tests.rs"]
mod tests;
