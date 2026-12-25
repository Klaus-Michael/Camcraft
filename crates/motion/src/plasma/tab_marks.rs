//! The plasma profile's tab marks (#5319): where its holding tabs lie,
//! read over the same contours, role overrides and cut order as
//! [`super::plasma_profile_with_overrides`], without cutting.
//!
//! Provenance: our own read-back of our own tab layout
//! ([`crate::sheet::tabs_marks`]). No vendor material.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::sheet::tabs_marks::{self, TabMark};
use crate::sheet::{nest, order, Voice};

use super::{ContourOverride, PlasmaParams};

/// The tabs of the plasma cut of `loops` and `chains` (each loop's side
/// and direction overridden by `loop_overrides`, as the cut reads them).
/// No tabs is no marks; a layout the generator refuses is refused here
/// by the same name.
pub fn plasma_tab_marks(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    loop_overrides: &[ContourOverride],
    part: &Region,
    p: &PlasmaParams,
) -> Result<Vec<TabMark>, GenError> {
    let Some(t) = &p.tabs else { return Ok(Vec::new()) };
    if loops.is_empty() && chains.is_empty() {
        return Err(GenError::Empty("plasma profile: no contour to cut".into()));
    }
    let mut contours = nest::contours(loops, chains, part, Voice::PLASMA)?;
    super::roles::apply_overrides(&mut contours, loop_overrides)?;
    let order = order::resolve(&contours, &p.leads.order, Voice::PLASMA)?;
    tabs_marks::marks(t, &contours, &order, p.kerf, Voice::PLASMA)
}
