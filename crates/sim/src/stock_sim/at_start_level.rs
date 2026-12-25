//! #6555 (S2): the level read of the stock at the start of one operation - the top of the material a 2D depth ladder starts under, lowered by what the program ahead left, or the raw top with a named reason when that cannot be proven; our own design notes (conservative reading of a rest grid), no vendor material consulted.
//!
//! The read sets LEVELS only. The left-standing grid is no proof of
//! air (see `sure.rs`), so a motion height (a rapid plane, a ring
//! start, a retract filter) never takes this value: it keeps the raw
//! top or the sure grid.

use super::{Columns, ProgramAhead, StockAtStart, region_top};
use crate::geo2d::Region;

/// The prefix of every path note that says the stock at the start of an
/// operation could not be proven, so its levels start from the raw stock.
pub const STOCK_AT_START_NOTE: &str = "Stock at start:";

/// Why the stock at the start of an operation cannot be proven. Each
/// case keeps the raw stock: never less material than the machine has.
#[derive(Debug, Clone, PartialEq)]
pub enum Unproven {
    /// A tilted plane's top is not a world-Z height of the grid.
    TiltedFrame,
    /// A stock made from a mesh has no analytic cover to lower.
    MeshStockNoCover,
    /// A cell of the region has no verdict in the grid.
    IncompleteCover,
    /// A replan leaves the first read box and reaches standing stock.
    ReplanReachesStock,
    /// An arc has no usable bound for the tool sweep.
    UnboundedArc,
    /// The stock carried from an earlier setup is not trusted here.
    CarriedDistrusted,
    /// The program ahead cannot be cut; the text says why.
    StockUnreadable(String),
}

impl Unproven {
    /// The path note: the reason, then the raw top the levels start from.
    pub fn note(&self, raw_top: f64) -> String {
        let why = match self {
            Self::TiltedFrame => "the operation is on a tilted plane, so the stock that earlier operations left is not read".to_owned(),
            Self::MeshStockNoCover => "the stock is a mesh, so the stock that earlier operations left is not read".to_owned(),
            Self::IncompleteCover => "a part of the region has no reading of the stock that earlier operations left".to_owned(),
            Self::ReplanReachesStock => "the second plan leaves the first read box and reaches standing stock".to_owned(),
            Self::UnboundedArc => "the toolpath contains an arc whose sweep cannot be bounded".to_owned(),
            Self::CarriedDistrusted => "the stock carried from an earlier setup is not trusted, so the stock that earlier operations left is not read".to_owned(),
            Self::StockUnreadable(e) => format!("the stock that earlier operations left cannot be read ({e})"),
        };
        format!("{STOCK_AT_START_NOTE} {why} - the levels start from the raw stock top Z{raw_top:.3}")
    }
}

/// The level read over one region.
#[derive(Debug, Clone, PartialEq)]
pub enum LevelTop {
    /// No material stands over the operation's Top by more than the
    /// tolerance: the level law needs no stock read.
    Clear,
    /// The material top over the region, lowered by the program ahead
    /// where a grid proves it (or the raw top when nothing cut ahead).
    Read(f64),
    /// The raw top stands: the program ahead cannot be proven.
    Raw(f64, Unproven),
}

impl LevelTop {
    /// The material top the level law takes (`None` for [`Self::Clear`]).
    pub fn top(&self) -> Option<f64> {
        match self {
            Self::Clear => None,
            Self::Read(z) | Self::Raw(z, _) => Some(*z),
        }
    }

    /// The path note of an unproven read.
    pub fn note(&self) -> Option<String> {
        match self {
            Self::Raw(z, why) => Some(why.note(*z)),
            _ => None,
        }
    }
}

impl<P: ProgramAhead> StockAtStart<P> {
    /// #6555 (S2): the material top over `region` for a 2D depth
    /// ladder whose Top is `op_top`. `raw` reads the declared stock's
    /// top there. The grid is read only when the raw top stands over
    /// `op_top` by more than `tol` (laziness: below it, no read can
    /// change a level). `doubt` is a reason, known before the read, why
    /// the program ahead cannot be read; the caller passes it only when
    /// a cutting operation is ahead. A grid that cannot be cut, or a region cell with no
    /// verdict, keeps the raw top with its reason.
    pub fn level_top(
        &mut self,
        op_top: Option<f64>,
        raw: impl FnOnce() -> Option<f64>,
        region: &Region,
        tol: f64,
        doubt: Option<Unproven>,
    ) -> LevelTop {
        let Some(top) = op_top.filter(|z| z.is_finite()) else {
            return LevelTop::Clear;
        };
        let Some(raw) = raw().filter(|z| z.is_finite() && *z > top + tol) else {
            return LevelTop::Clear;
        };
        if let Some(why) = doubt {
            return LevelTop::Raw(raw, why);
        }
        if !self.has_ahead() {
            return LevelTop::Read(raw);
        }
        let Some(dex) = self.left() else {
            return LevelTop::Raw(raw, Unproven::StockUnreadable("its grid, or the grid turned by the work offset, cannot be built".into()));
        };
        // A read within `tol` over the Top keeps `Read(z)`; the level law's
        // own test (`stock_over`, at least 1e-9) then keeps the level at Top:
        // the tolerances differ only on the side of more material.
        match region_top(region, &Columns::of_grid(dex)) {
            Some(z) => LevelTop::Read(raw.min(z)),
            None => LevelTop::Raw(raw, Unproven::IncompleteCover),
        }
    }
}

#[cfg(test)]
#[path = "at_start_level_tests.rs"]
mod tests;
