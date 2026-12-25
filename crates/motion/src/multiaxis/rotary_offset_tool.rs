//! Rotary Offset about a stated axis with the real tool's column (#7479
//! slice B): the entry point the application calls, so an asked entry's
//! world proof (`rotary_offset_entry`) sweeps the tool's shank and holder
//! ([`ToolColumn`]) and not a ball-wide stand-in. The fitted axis's twin
//! lives here too, so `rotary_offset.rs` keeps to one-line wrappers.
//!
//! Provenance: our own composition of the ladder and its proof. No
//! vendor material.

use crate::cl::Toolpath;
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::machining3d::Pocket3DParams;

use super::axis;
use super::radial::RadialHeights;
use super::rotary_offset::{develop, develop_about, kink_cap};
use super::tilt::AxisControl;
use super::ToolColumn;

/// [`super::rotary_offset_stated`] with `tool`'s own column.
pub fn rotary_offset_stated_tool(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: axis::Axis,
    p: &Pocket3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    tool: &ToolColumn,
) -> Result<Toolpath, GenError> {
    super::rotary_offset_entry::guarded(facets, p, tool, |q| {
        let (base, d) = develop_about(facets, stock, ax, q, radial)?;
        Ok((super::rotary_uncut::exit(&base, &d, c, kink_cap(q))?, d.ax))
    })
}

/// [`super::rotary_offset_radial`] (about the fitted axis) with `tool`'s
/// own column.
pub(super) fn rotary_offset_fitted_tool(
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    p: &Pocket3DParams,
    c: &AxisControl,
    radial: RadialHeights,
    tool: &ToolColumn,
) -> Result<Toolpath, GenError> {
    super::rotary_offset_entry::guarded(facets, p, tool, |q| {
        let (base, d) = develop(facets, stock, q, radial)?;
        Ok((super::rotary_uncut::exit(&base, &d, c, kink_cap(q))?, d.ax))
    })
}
