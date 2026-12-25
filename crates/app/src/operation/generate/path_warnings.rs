//! The advisory warnings read off a finished path's notes: the rings
//! fallback (#3035, #3542), the entry the ladder advises against (#3748)
//! and the clean-up engagement left over its limit (#3849). Moved from
//! `generate.rs` unchanged (#7479 review, the 400-line law).
//!
//! Provenance: our own warning laws (the issues named); no vendor material.

use super::*;

/// #3035: the areas the Offset rings cut in place of the planned order -
/// a warning, not only a note; advisory (the rings are verified). #3542:
/// the cause comes from the notes, not from the op kind - a Pocket, an
/// Offset or a 3D pocket reaches the pass-start guard too, and an
/// Adaptive op on its ring fallback can write both notes; any Adaptive
/// note keeps the Adaptive text.
#[must_use]
pub fn strategy_fallback(path: &Toolpath) -> Option<Warning> {
    let areas = crate::machining2d::rings_fallbacks(&path.notes);
    if areas == 0 {
        return None;
    }
    let at = path.moves.iter().position(|m| m.kind != crate::cl::MoveKind::Rapid).unwrap_or(0);
    let cause = if crate::machining2d::pass_start_fallbacks(&path.notes) == areas {
        crate::verify::FallbackCause::PassStart
    } else {
        crate::verify::FallbackCause::Adaptive
    };
    Some(Warning::StrategyFallback { at, areas, cause })
}

/// #3748: the start-side pass whose user selected a Helix, Ramp or Plunge
/// lead-in where the Arc entry from the air applies - one advisory
/// warning that names the selected type, the recommended Arc and the
/// reason. The ladder writes the advice note on each Inside or Outside
/// ring pass (`machining2d::entry_advice`, #3884: not gated on the air
/// room); the entry runs as selected.
#[must_use]
pub fn entry_not_recommended(path: &Toolpath) -> Option<Warning> {
    use crate::machining2d::{PassStart, advised, entry_advice};
    use crate::machining3d::Entry3D;
    let starts = [PassStart::Inside, PassStart::Outside];
    let kinds = [Entry3D::Helix, Entry3D::Ramp, Entry3D::Plunge];
    let (entry, inside) = starts.iter().flat_map(|&s| kinds.iter().map(move |&k| (s, k))).find_map(|(s, k)| {
        let note = entry_advice(s, k)?;
        path.notes.iter().any(|n| n.contains(note)).then(|| advised(s, k)).flatten()
    })?;
    let at = path.moves.iter().position(|m| m.kind != crate::cl::MoveKind::Rapid).unwrap_or(0);
    Some(Warning::EntryNotRecommended { at, entry, inside })
}

/// #3849: a trochoidal clean-up pass whose radial engagement remained
/// above `limit_deg` after peel step-down - one advisory warning on the
/// operation and status line so an overloaded clean-up cut never passes
/// silently. `at` is the clean-up feed through the measured peak, not
/// the path's first cut.
#[must_use]
pub fn cleanup_engagement_warning(path: &Toolpath) -> Option<Warning> {
    let (at, measured_deg, limit_deg) = crate::machining2d::cleanup_engagement_move(path)?;
    Some(Warning::EngagementExceeded { at, measured_deg, limit_deg })
}

/// #5566: threading tool form carried into both the planner and the
/// meridian wave verdict (`VInsert` for threading inserts, `GrooveBlade`
/// for grooving blades).
#[must_use]
pub(super) fn thread_tool_form(tool: &crate::tools::Tool) -> crate::turning::ThreadToolForm {
    match tool.kind {
        crate::tools::ToolKind::Groove => {
            crate::turning::ThreadToolForm::GrooveBlade { corner_r: tool.corner_r }
        }
        _ => crate::turning::ThreadToolForm::VInsert { form_angle: tool.tip_angle },
    }
}

/// Threading verification warnings (M5.2 D wave verdict, #629 hand
/// verdict, and #5566 non-blocking advisory for a grooving blade).
#[must_use]
pub(super) fn thread_warnings(
    material: &Material,
    path: &Toolpath,
    tool: &crate::tools::Tool,
    tolerance: f64,
    hand: crate::cl::ThreadHand,
) -> Vec<Warning> {
    let form = thread_tool_form(tool);
    let mut out = crate::turning::thread_warnings_with_form_excess(
        &material.facets,
        path,
        tool.width,
        form,
        tolerance,
        material.excess,
    );
    out.extend(crate::turning::thread_hand_warnings(path, hand));
    if tool.kind == crate::tools::ToolKind::Groove {
        let at = path.moves.iter().position(|m| m.kind != crate::cl::MoveKind::Rapid).unwrap_or(0);
        out.push(Warning::GrooveThreadPattern { at });
    }
    out
}
