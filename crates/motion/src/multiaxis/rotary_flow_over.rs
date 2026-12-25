//! [`rotary_flow_over`], moved verbatim out of `rotary_flow.rs` (the
//! 400-line law).
//!
//! Provenance: our own composition (#6323); no vendor material
//! consulted.

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::super::axis::Axis;
use super::super::tilt::AxisControl;
use super::{flow_core, RotaryFlowParams};

/// [`rotary_flow`](super::rotary_flow) over the setup's raw `stock` (#6323): the exit
/// feeds out past the stock's largest radius about `ax` (never less
/// than the part's own) plus a tool diameter, then rapids to the
/// clearance cylinder. `None`, or an empty stock, feeds the exit all
/// the way to clearance.
pub fn rotary_flow_over(
    chains: &[Vec<Point3>],
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    ax: &Axis,
    p: &RotaryFlowParams<'_>,
    c: &AxisControl,
) -> Result<Toolpath, GenError> {
    flow_core(chains, facets, stock, ax, p, c, None, (None, 0.0))?
        .ok_or_else(|| GenError::Empty("Rotary Flow planned no moves - no band survived the picks".into()))
}
