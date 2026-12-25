//! The reach of an upright ball under the part's own roof: which hidden
//! tops no upright pose of the cutter can touch, so that what stands on
//! them is not the rest of the pass (`envelope_scan_upright`).
//!
//! Provenance: our own reading of the swept-volume argument below,
//! elementary geometry of a sphere on a cylinder; no vendor material.
//!
//! ## The law here
//!
//! A hidden top `q = (x, y, hi)` has part material straight above it in
//! its own column, from `roof` up (`scan_hidden`'s occlusion law). Take
//! any upright pose of a ball of radius `r` whose fluted body and shank
//! stand at least `r` wide for `len` above its tip, with the ball
//! touching `q`: the centre `c` lies within `r` of `q`, so its XY lies
//! within `r` of the column at `(x, y)` and every slice of that body
//! covers the column. The ball covers it from `q` up to the centre, the
//! body from the centre up to `tip + len`, and `tip = c.z - r >= hi - 2r`.
//! So when `roof - hi < len - 2r` the body stands in the roof's material
//! in every such pose: the pass cannot touch `q` without cutting the
//! part above it. A plain 3-axis ball reaches nothing in a closed cross
//! bore, nor under an overhang, from above; a lean, a turning spindle or
//! an undercut cutter can, and keep the old law (every hidden top is rest).

use super::kernel::StockError;
use super::scan::{envelope_scan_lift, EnvelopeReport};
use super::scan_hidden::ScanBudget;

use crate::cl::{is_vertical, Move};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;

/// `envelope_scan_with_stock` for a ball whose body stands at least its
/// radius wide for `reach` above its tip (flutes, then shank;
/// `f64::INFINITY` when the holder does too). When every move is upright,
/// the hidden tops beyond that reach (the module law) read in
/// `beyond_reach_mm`, never in `rest_mm`; a path with a lean or a turning
/// spindle reads as `envelope_scan_with_stock`, bit for bit.
pub fn envelope_scan_upright(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    moves: &[Move],
    r: f64,
    tol: f64,
    reach: f64,
) -> Result<EnvelopeReport, StockError> {
    envelope_scan_upright_scope(facets, stock, None, moves, r, tol, reach)
}

/// `envelope_scan_upright` scoped to a target XY region (`picks` / `area` /
/// `do_not_touch`), matching `envelope_scan_with_stock_scope`.
pub fn envelope_scan_upright_scope(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    scope: Option<&Region>,
    moves: &[Move],
    r: f64,
    tol: f64,
    reach: f64,
) -> Result<EnvelopeReport, StockError> {
    let reach = (upright(moves) && reach > 0.0).then_some(reach);
    envelope_scan_lift(facets, moves, r, tol, r, ScanBudget::SHIPPED, (None, 0.0, 0.0), stock, reach, scope)
}

/// The hidden half's two readings, each the worst depth and its XY:
/// `rest` the pass answers for, `beyond` what no upright pose of its
/// ball can touch (`scan_reach`; zero without a reach).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Split {
    pub(super) rest: (f64, Point2),
    pub(super) beyond: (f64, Point2),
}

impl Split {
    /// The worse of each reading; a tie keeps the first (rows ascend).
    pub(super) fn merge(&mut self, o: Split) {
        if o.rest.0 > self.rest.0 {
            self.rest = o.rest;
        }
        if o.beyond.0 > self.beyond.0 {
            self.beyond = o.beyond;
        }
    }
}

/// True when the hidden top at `hi`, under the part's own material from
/// `roof` up, lies beyond every upright pose of a ball of radius `r`
/// whose body stands at least `r` wide for `len` above its tip (the
/// module law). A non-finite roof or reach is never beyond reach.
pub(super) fn beyond(hi: f64, roof: f64, len: f64, r: f64) -> bool {
    roof.is_finite() && hi.is_finite() && roof - hi < len - 2.0 * r
}

/// True when every move of the path holds the tool straight up the Z
/// column and turns no spindle: the poses the module law speaks for. The
/// test is the scan's own (`is_vertical`, exact): a move the scan lifts
/// along a lean is a lean here too.
pub(super) fn upright(moves: &[Move]) -> bool {
    moves.iter().all(|m| m.rotary.is_none() && m.axis.is_none_or(|a| is_vertical(&a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roof_inside_the_body_is_beyond_reach_and_a_tall_cavity_is_not() {
        // r = 3, body 40 above the tip: a 6 mm bore is closed to the ball.
        assert!(beyond(4.0, 10.0, 40.0, 3.0));
        // The cavity is taller than the body less one ball diameter: the
        // shank need not touch the roof, so the old law keeps it.
        assert!(!beyond(4.0, 40.0, 40.0, 3.0));
        assert!(!beyond(4.0, f64::INFINITY, 40.0, 3.0));
        assert!(!beyond(4.0, 10.0, f64::NAN, 3.0));
        assert!(beyond(4.0, 1e6, f64::INFINITY, 3.0));
    }
}
