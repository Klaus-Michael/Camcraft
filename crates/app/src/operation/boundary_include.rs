//! Step 4 of the area-controls law, the include boundaries (#5640): each
//! include is a union with the area so far. An include on a clearing kind
//! that lies wholly inside the area already machined adds nothing; it was
//! accepted without effect, which reads as a limit that is not there. It
//! is refused by name, with the control that does limit the area. Split
//! from the pure law in `boundary` (the 400-line law).
//!
//! Provenance: our own design notes; the region booleans are the
//! clipper2 bridge (`geo2d`). No vendor material consulted.

use super::boundary::{AreaApplied, AreaCtx, Family};
use super::*;
use crate::tools::ToolKind;

/// Below this (mm^2) an include adds nothing - the law's noise floor.
const AREA_EPS: f64 = 1e-4;

/// The stable core of the refusal of an include that adds no area.
pub const INCLUDE_ADDS_NOTHING: &str = "adds no area, so it limits nothing";

/// #8063: what a 3D Finish with an include and nothing that limits it says.
/// The finish family is left out of the refusal above (the record of
/// #5640), so the include is accepted, and this note says what it does. It
/// does not say that the path stays the same: beside a "Do not touch" item
/// the include widens the area that the item is taken from.
pub const FINISH_INCLUDE_NOTE: &str = "the include boundary does not limit this 3D Finish: an include only adds area. To finish one part of the model, select the faces to cut, or exclude the area that must stay uncut";

/// [`FINISH_INCLUDE_NOTE`] for the door that sets the area, which does not
/// compute it: a 3D Finish whose only area control is its includes. A flat or
/// bull-nose `tool` gets no note, because generate refuses it inside area
/// controls: there the include is the cause of a refusal.
#[must_use]
pub fn finish_include_note(params: &OpParams, area: &AreaControls, tool: ToolKind) -> Option<&'static str> {
    let bare = AreaControls { extra: Vec::new(), ..area.clone() } == AreaControls::default();
    let includes = !area.extra.is_empty() && area.extra.iter().all(|b| b.mode == BoundaryMode::Include);
    (matches!(params, OpParams::Finish3D { .. }) && bare && includes && !finish3d_tool::is_shaped(tool)).then_some(FINISH_INCLUDE_NOTE)
}

/// The include boundaries of `ctx`, united with `area` in order. On a
/// clearing kind an include that adds no area refuses by name.
pub(super) fn apply_includes(mut area: Region, ctx: &AreaCtx) -> Result<Region, GenError> {
    let mut earlier: Option<usize> = None;
    for (i, (mode, b)) in ctx.extra.iter().enumerate() {
        if *mode != BoundaryMode::Include {
            continue;
        }
        if ctx.family == Family::Clearing && b.difference(&area)?.area().abs() < AREA_EPS {
            let inside = match earlier {
                None => "the area the operation already machines".to_owned(),
                Some(k) => format!("the area already machined or added by include boundary {}", k + 1),
            };
            return Err(GenError::Invalid(format!(
                "include boundary {} lies wholly inside {inside} and {INCLUDE_ADDS_NOTHING} - an include adds area and never limits it; to keep the cut inside that loop, set it as the Boundary on the side that holds the loop (Side B, side 'outside', when the loop holds less of the operation's area than its outside), or exclude what must stay uncut",
                i + 1
            )));
        }
        area = area.union(b)?;
        earlier = Some(i);
    }
    Ok(area)
}

/// #8063: the own area of a 3D Finish with an include boundary, kept
/// before the law runs so [`takes_nothing`] can compare the answer to it.
/// `None` for every other family and for controls with no include.
pub(super) fn finish_base(base: &Region, ctx: &AreaCtx) -> Option<Region> {
    let include = ctx.extra.iter().any(|(m, _)| *m == BoundaryMode::Include);
    (ctx.family == Family::Finish && include).then(|| base.clone())
}

/// #8063: whether the law's answer holds all of the finish's `own` area and
/// forbids nothing. An include is a union, so then nothing limits the path:
/// it is the whole-model path, and the clip must not touch it (the clip
/// chords the arcs that cross its outline, even where it removes no area).
pub(super) fn takes_nothing(own: Option<&Region>, applied: &AreaApplied) -> Result<bool, GenError> {
    let Some(own) = own.filter(|_| applied.forbidden.is_empty()) else { return Ok(false) };
    Ok(own.difference(&applied.region)?.area().abs() < AREA_EPS)
}
