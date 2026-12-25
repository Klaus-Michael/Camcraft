//! The waterjet (and laser) profile's tab marks (#5319): where its
//! holding tabs lie, read over the same contours and cut order as
//! [`super::waterjet_profile`], without cutting.
//!
//! Provenance: our own read-back of our own tab layout
//! ([`crate::sheet::tabs_marks`]). No vendor material.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::sheet::{nest, order};
use crate::sheet::tabs_marks::{self, TabMark};

use super::WaterjetParams;

/// The tabs of the jet cut of `loops` and `chains`; a laser reads them
/// through its `as_sheet` params. No tabs is no marks; a layout the
/// generator refuses is refused here by the same name.
pub fn waterjet_tab_marks(loops: &[Loop], chains: &[Vec<Point2>], part: &Region, p: &WaterjetParams) -> Result<Vec<TabMark>, GenError> {
    let Some(t) = &p.tabs else { return Ok(Vec::new()) };
    if loops.is_empty() && chains.is_empty() {
        return Err(GenError::Empty(format!("{}: no contour to cut", p.voice.who)));
    }
    let contours = nest::contours(loops, chains, part, p.voice)?;
    let order = order::resolve(&contours, &p.leads.order, p.voice)?;
    tabs_marks::marks(t, &contours, &order, p.kerf, p.voice)
}
