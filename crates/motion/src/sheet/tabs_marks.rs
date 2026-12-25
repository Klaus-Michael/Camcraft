//! Where the holding tabs of a sheet cut lie (#5319): the gaps that
//! [`super::tabs::lay`] lays, read back as marks a viewport draws and a
//! pick aims at - each tab's gap middle on the kerf ring, manual or
//! automatic. The rings are built as the plasma and waterjet emitters
//! build them, so a mark stands where the cut leaves its gap.
//!
//! Provenance: our own read-back of our own tab layout (general
//! sheet-cutting practice: tabs or micro-joints hold a part in the
//! skeleton); plain nearest-point geometry for the hit test.

use crate::cl::ContourRole;
use crate::geo2d::Point2;
use crate::machining2d::GenError;

use super::nest::Contour;
use super::ring::{dist, kerf_ring};
use super::tabs::{self, SheetTabs};
use super::Voice;

/// One laid tab: its gap middle on the kerf ring, whether it is
/// automatic, its number (among the manual tabs, or among the automatic
/// tabs of its contour), and its contour's cut-order id (`C{contour}`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabMark {
    pub at: Point2,
    pub auto: bool,
    pub no: usize,
    pub contour: usize,
}

/// Lay the tabs `t` on the contours `cs` cut in `order` with a kerf of
/// `kerf` mm, as the emitters do, and return every gap as a mark (in cut
/// order, each contour's gaps along its ring). A refusal is the
/// generator's own, by name.
pub fn marks(t: &SheetTabs, cs: &[Contour], order: &[usize], kerf: f64, v: Voice) -> Result<Vec<TabMark>, GenError> {
    if !(kerf.is_finite() && kerf > 0.0) {
        return Err(v.invalid(format!("the kerf must be a positive number of mm (it is {kerf})")));
    }
    t.door(v)?;
    let r = kerf * 0.5;
    let pos_of = |k: usize| order.iter().position(|o| *o == k).unwrap_or(k);
    let label = |k: usize| format!("contour C{}", pos_of(k));
    let mut rings: Vec<Option<Vec<Point2>>> = vec![None; cs.len()];
    for (k, c) in cs.iter().enumerate().filter(|(_, c)| c.role != ContourRole::Open) {
        rings[k] = Some(kerf_ring(c, r, &label(k), v)?);
    }
    let gaps = tabs::lay(t, cs, &rings, r, &label, v)?;
    let mut out = Vec::new();
    for &k in order {
        for g in gaps.get(k).into_iter().flatten() {
            out.push(TabMark { at: g.mid, auto: g.auto, no: g.no, contour: pos_of(k) });
        }
    }
    Ok(out)
}

/// The mark nearest `at` no farther than `reach` mm (only an automatic
/// one with `only_auto`), as its index in `marks`. `None` for a point
/// that is not finite, a reach that is not, or no mark in reach.
#[must_use]
pub fn hit(marks: &[TabMark], at: Point2, reach: f64, only_auto: bool) -> Option<usize> {
    if !(at.x.is_finite() && at.y.is_finite() && reach.is_finite() && reach >= 0.0) {
        return None;
    }
    marks
        .iter()
        .enumerate()
        .filter(|(_, m)| m.auto || !only_auto)
        .map(|(i, m)| (i, dist(m.at, at)))
        .filter(|(_, d)| d.is_finite() && *d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}
