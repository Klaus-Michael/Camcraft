//! The options Rotary Parallel does not prove yet for a flat or
//! bull-nose cutter (#7523), each refused by name before any planning.

use crate::finishing3d::Finish3DParams;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::axis::Axis;
use super::radial::RadialHeights;
use super::rotary_ends;
use super::rotary_parallel_shaped::KIND;
use super::rotary_shaped_drop::ShapedCutter;
use super::tilt::AxisControl;

/// What the operation states besides the numbers: whether the part was
/// judged not round (the wrap passes), the stock to leave, and whether
/// "Do not touch" items, a radial stepdown or a pass lead are set.
#[derive(Clone, Copy, Debug)]
pub struct ShapedOptions {
    pub wrap: bool,
    pub leave: f64,
    pub avoid: bool,
    pub stepdown: bool,
    pub pass_lead: bool,
}

pub(super) fn no(cut: &ShapedCutter, what: &str, fix: &str) -> GenError {
    no_as(KIND, cut, what, fix)
}

/// [`no`] in the words of `kind` (#7523: the seat is Rotary Flow's too).
pub(super) fn no_as(kind: &str, cut: &ShapedCutter, what: &str, fix: &str) -> GenError {
    GenError::Invalid(format!(
        "{kind} with {}: {what} is not proved for a flat or bull-nose tool yet - {fix}",
        cut.name()
    ))
}

/// The options this slice refuses for a flat or bull-nose cutter, each
/// by name.
#[allow(clippy::too_many_arguments)]
pub(super) fn refuse(
    cut: &ShapedCutter,
    facets: &[Triangle],
    stock: Option<&[Triangle]>,
    picked: Option<&[Triangle]>,
    ax: &Axis,
    p: &Finish3DParams,
    c: &AxisControl,
    (radial, o): (&RadialHeights, &ShapedOptions),
) -> Result<(), GenError> {
    if o.wrap {
        return Err(no(cut, "a part that is not round here (the wrap passes plan and prove a ball)", "use a ball-nose tool"));
    }
    if o.leave != 0.0 {
        return Err(no(cut, "a stock to leave (it plans a ball grown by the allowance)", "set it to 0 or use a ball-nose tool"));
    }
    if o.avoid {
        return Err(no(cut, "\"Do not touch\" items (their keep-out is built around a ball)", "clear them on this operation or use a ball-nose tool"));
    }
    if o.stepdown {
        return Err(no(cut, "a stepdown (its radial levels are laid and proved for a ball)", "leave the stepdown empty"));
    }
    if o.pass_lead {
        return Err(no(cut, "a pass lead (its moves are added after the seat and proved for a ball)", "set the pass lead to none"));
    }
    if c.lead_deg != 0.0 || c.lag_deg != 0.0 {
        return Err(no(cut, "a lead or lag angle (a leaning flat tool stands on its rim)", "set lead and lag to 0"));
    }
    if picked.is_some() {
        return Err(no(cut, "picked faces (the cut is kept to them by the ball centre's shadow)", "set the geometry to the whole model"));
    }
    if radial.top.is_some() || radial.bottom.is_some() {
        return Err(no(cut, "a radial Top or Bottom band (the trim reads the ball's tip radius)", "clear the radial band"));
    }
    if p.ramp || p.entry_ramp {
        return Err(no(cut, "ramped entries (the sloped entry is proved for a ball only)", "use a tool that cuts at its centre"));
    }
    // The held-end stop reads stations along the axis only.
    let l = ax.dir.dot(ax.dir).sqrt();
    let station = |t: &Triangle| {
        let s = |q: Point3| Point3::new((q - ax.origin).dot(ax.dir) / l, 0.0, 0.0);
        Triangle::new(s(t.a), s(t.b), s(t.c))
    };
    let model: Vec<Triangle> = facets.iter().map(station).collect();
    let held: Option<Vec<Triangle>> = stock.map(|s| s.iter().map(station).collect());
    if rotary_ends::held(&model, held.as_deref(), p.tool_diameter * 0.5, p.tolerance)?.is_some() {
        return Err(no(cut, "stock that goes on past an end of the model (the held-end stop is built for a ball)", "use a ball-nose tool"));
    }
    Ok(())
}
