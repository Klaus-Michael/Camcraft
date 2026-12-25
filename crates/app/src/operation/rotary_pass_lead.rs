//! The tangential pass lead of Rotary Parallel and Rotary Contour at
//! generation (#7479 slice A): the posed hook
//! (`multiaxis::rotary_lead_posed_avoiding`) runs on the path the
//! centre-cutting guard (`plunge_solid::guard_posed`) handed back, the
//! leads proven against the part grown by the stock to leave and kept
//! clear of the "Do not touch" items. Off hands the path back untouched.
//!
//! The guard judged the path before the leads were written, so for a
//! tool that is not centre-cutting the led path is judged again by the
//! same law (`plunge_law::first_solid_plunge_as`, the ball's re-entry
//! read): where a lead descends into what the law reads as solid, no lead
//! is written and the path the guard passed is kept, with a note.
//!
//! Provenance: the centre-cutting / non-centre-cutting end mill
//! distinction of machining handbooks; our own composition.

use camcraft_motion::plunge_law::{first_solid_plunge_as, Solid};

use super::super::{plunge_solid::plunge_solid, Material, OpParams};
use crate::cl::{TiltedFrame, Toolpath};
use crate::geometry::Triangle;
use crate::machining2d::GenError;
use crate::multiaxis::axis::Axis;
use crate::tools::Tool;
use crate::verify::{AvoidSpec, Cutter};

#[cfg(test)]
#[path = "rotary_pass_lead_tests.rs"]
mod tests;

impl OpParams {
    /// #7479: the pass lead's radius where Rotary Parallel or Rotary
    /// Contour set one. The stamp digests it only then, so every op
    /// without a lead keeps the stamp it had.
    pub(in crate::operation) fn pass_lead_radius(&self) -> Option<f64> {
        match self {
            OpParams::RotaryContour { pass_lead, .. } | OpParams::RotaryParallel { pass_lead, .. } => pass_lead.radius(),
            _ => None,
        }
    }
}

/// The rotary twin's `path` with its pass lead written where it is
/// proven: the leads read the part `facets` about `ax` and the items
/// `avoid`, the real `tool` (its `cutter` and the stock to leave
/// `leave`); `(stock, material, frame)` is what the centre-cutting law
/// reads as solid. `kind` names the notes.
pub(in crate::operation) fn led(
    path: Toolpath,
    params: &OpParams,
    (facets, ax, avoid): (&[Triangle], &Axis, Option<&AvoidSpec>),
    (tool, cutter, leave): (&Tool, &Cutter, f64),
    (stock, material, frame): (Option<&[Triangle]>, &Material, Option<&TiltedFrame>),
    kind: &'static str,
) -> Result<Toolpath, GenError> {
    let (OpParams::RotaryContour { pass_lead, tolerance, chord_tolerance, .. }
    | OpParams::RotaryParallel { pass_lead, tolerance, chord_tolerance, .. }) = params
    else {
        return Ok(path);
    };
    if pass_lead.radius().is_none() {
        return Ok(path);
    }
    // #7471 with #7479: a lead's arc is proven against the part, not against
    // the stock the stepdown's levels leave - Rotary Guided's refusal, by name.
    if matches!(params, OpParams::RotaryParallel { stepdown: Some(_), .. }) {
        return Err(GenError::Invalid(format!(
            "{kind}: a tangential lead's arc is proven against the part, not against the stock the stepdown's levels leave - turn the tangential lead off, or leave the stepdown empty"
        )));
    }
    let r = tool.diameter * 0.5;
    let bare = (!tool.center_cutting).then(|| path.clone());
    let tol = chord_tolerance.unwrap_or(*tolerance);
    let led = crate::multiaxis::rotary_lead_posed_avoiding(path, (facets, avoid), ax, (r, leave, cutter), *pass_lead, tol, kind)?;
    let Some(bare) = bare else { return Ok(led) };
    let (top, footprint) = plunge_solid(stock, material, frame);
    let ball = tool.kind == crate::tools::ToolKind::BallNose;
    Ok(centre_cut_kept(led, bare, (r, ball), &Solid { top, footprint: footprint.as_ref() }, kind))
}

/// The led path when the centre-cutting law (`first_solid_plunge_as`)
/// finds no plunge into `solid` on it; else `bare`, the path the guard
/// passed, with a note that no lead is written and why.
fn centre_cut_kept(led: Toolpath, mut bare: Toolpath, (r, ball): (f64, bool), solid: &Solid, kind: &str) -> Toolpath {
    match first_solid_plunge_as(&led, r, solid, ball) {
        None => led,
        Some((xy, z)) => {
            bare.notes.push(format!(
                "{kind}: no tangential lead is written - the tool is not centre-cutting, and a lead at \
                 ({:.3}, {:.3}) would descend axially into solid down to Z {z:.3}",
                xy.x, xy.y
            ));
            bare
        }
    }
}
