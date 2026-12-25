//! #7236: the sure grid of the operations ahead in a carried setup - a box that holds the uncut stock, carried through the setup turns, then cut by the sure law of `sure.rs`; our own design notes (an upper bound of the material stays an upper bound when cuts are left out), no vendor material consulted.
//!
//! [`PriorPlan::simulate_sure`] refuses a carried stock: the cuts of the
//! earlier setups are read on the carried lattice at the cell centre, so
//! they are no proof of air. This grid leaves those cuts out, and it does
//! not read the stock's carried columns either: they too are sampled at
//! the cell centres, so a rib between two centres is not in them (review
//! of #7435). It starts each column at the top of a box that holds the
//! whole uncut stock, read from the stock's own shape and carried through
//! the turns ([`carried_top`]), and it lowers a column only where an
//! operation ahead in the consumer's own setup surely cut the whole cell.
//! The grid keeps more stock than there is, never less. No bound, no cut
//! ahead in the setup: no grid, and the caller keeps its warning.

use super::{Held, PriorPlan, atoms, nose_tips, stock_state};
use crate::geometry::Point3;
use crate::stock_sim::{self, CarryTurn, Dexel, SimOp};

impl PriorPlan {
    /// The grid the operations ahead in the consumer's setup surely cut
    /// over a box that holds the uncut stock. A plan that crosses no setup
    /// gives its sure grid ([`Self::simulate_sure`]). A carry that cannot
    /// be read, no bound of the stock, no cut ahead in the setup, or a
    /// cut the sure law refuses, is an error: the caller reads it as
    /// unknown, the raw stock.
    pub fn simulate_setup_sure(&self) -> Result<Dexel, String> {
        let Some((_, own)) = self.carried.last() else {
            return self.simulate_sure();
        };
        if own.is_empty() {
            return Err("no operation ahead in this setup cuts".into());
        }
        let top = self.entry_top.ok_or("no bound of the uncut stock after the setup turns")?;
        let held = match &self.source {
            stock_state::Source::Batch(held) => held.as_ref().clone(),
            stock_state::Source::Chain(_) => return Err("a carried plan has no column chain".into()),
        };
        let mut dex = box_on_lattice(held, self.carried.iter().map(|(t, _)| t), top)?;
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        let tips = nose_tips(own);
        let ops: Vec<SimOp> = atoms(own, &tips).iter().map(|(op, _)| *op).collect();
        stock_sim::simulate_sure(&mut dex, &ops).map_err(|e| e.to_string())?;
        Ok(dex)
    }
}

/// The lattice `held` stands on after `turns`, each column at `top`: the
/// carried columns give only the lattice, never a height.
pub(super) fn box_on_lattice<'a>(mut held: Held, turns: impl Iterator<Item = &'a CarryTurn>, top: f64) -> Result<Dexel, String> {
    for turn in turns {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        held = match held {
            Held::Carried(c) => Held::Carried(c.carry_through(turn)?),
            Held::Plain(_) => return Err("a plain prior stock cannot be carried between setups".into()),
        };
    }
    let mut dex = held.into_tops()?;
    dex.stock_z = top;
    for k in 0..dex.nx * dex.ny {
        dex.set(k, top);
    }
    Ok(dex)
}

/// The top of `bound` (a box that holds the uncut stock, in the first
/// setup's frame) carried through `turns`: each turn maps the box's eight
/// corners, and the box of the images holds the turned stock. `None`
/// without a finite bound.
pub(super) fn carried_top<'a>(bound: Option<(Point3, Point3)>, turns: impl Iterator<Item = &'a CarryTurn>) -> Option<f64> {
    let (mut lo, mut hi) = bound?;
    // `min`/`max` drop a NaN: a corner that is not a number is no bound.
    let finite = |p: Point3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    if !(finite(lo) && finite(hi)) {
        return None;
    }
    for turn in turns {
        let (mut l, mut h) = (Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY), Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY));
        for i in 0..8 {
            let c = Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
            let p = turn.apply(c);
            l = Point3::new(l.x.min(p.x), l.y.min(p.y), l.z.min(p.z));
            h = Point3::new(h.x.max(p.x), h.y.max(p.y), h.z.max(p.z));
        }
        if !(finite(l) && finite(h)) {
            return None;
        }
        (lo, hi) = (l, h);
    }
    Some(hi.z)
}

#[cfg(test)]
#[path = "setup_sure_tests.rs"]
mod tests;
