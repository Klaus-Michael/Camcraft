//! Rest machining on the 2D Pocket (#1489): the parameter door's
//! refusals, said in the generator's own words (`machining2d::rest2d`,
//! #1446), so an edit is refused when it is made, never first at
//! Generate.
//!
//! #1446: the 2D Adaptive carries the same group. It reads the previous
//! operations only (`machining2d::rest_adaptive_previous`): the entered
//! previous tool, the Trochoidal method, arc turns, corner relief and a
//! tilt are refused by name beside it (pre-drilled entry is the
//! Pocket's alone already).
//!
//! Provenance: our own operation laws over this project's rest
//! generator; no other CAM product's code, text or output consulted.

use crate::cl::Toolpath;
use crate::machining2d::{
    AdaptiveMethod, GenError, PASS_START_REST_NOTE, PassStart, REST_ADAPTIVE_ENTERED, RestParams, RestSource,
    rest_held_back_move, rest_strategy,
};
use crate::machining3d::Entry3D;
use crate::model;
use flecs_ecs::prelude::World;

use super::{OpParams, OpStatus};

/// #5857: the group as a typed edit, shared by the page and MCP.
#[path = "rest_edit.rs"]
pub mod edit;

/// Previous-operations rest mode on a tilted plane (#2033): the stock
/// grid is read along the setup's Z only, so the plane's own depths are
/// not proved by it.
pub const REST_PREVIOUS_TILTED: &str = "rest machining from the previous operations is not available on a tilted Pocket: the stock of the previous operations is read along the setup's Z only - clear the tilt, or use the entered previous tool";

/// The same refusal on a 2D Adaptive (#1446), which has no entered tool.
pub const REST_ADAPTIVE_TILTED: &str = "rest machining is not available on a tilted 2D Adaptive: the stock of the previous operations is read along the setup's Z only - clear the tilt, or turn rest machining off";

/// Rest machining beside the Trochoidal method (#1446): the rest passes
/// are planned on the remaining stock, not along the region's medial line.
pub const REST_ADAPTIVE_TROCHOIDAL: &str = "rest machining is not available with the Trochoidal method: the rest passes are planned on the remaining stock - choose the Spiral method, or turn rest machining off";

/// Rest machining beside arc turns (#1446): the rest planner rolls its
/// own arcs off the walls and does not read the option.
pub const REST_ADAPTIVE_ARC_TURNS: &str = "arc turns at corners are not available with rest machining on a 2D Adaptive - turn off one of the two";

/// Rest machining beside corner relief (#1446, #2400): the rest
/// Adaptive planner cuts the material left by the previous operations
/// and does not cut inside-corner reliefs.
pub const REST_ADAPTIVE_CORNER_RELIEF: &str = "corner relief is not available with rest machining on a 2D Adaptive - turn off one of the two";

/// Rest machining beside "Do not touch" items (#3702): the rest planner
/// takes no keep-out, so the combination is refused by name at
/// generation, before it plans.
pub const REST_ADAPTIVE_DO_NOT_TOUCH: &str = "\"Do not touch\" items are not available with rest machining on a 2D Adaptive: the rest planner takes no keep-out - turn off one of the two";

/// The tilt refusal of previous-operations rest mode, in the words of
/// the kind of `p`.
pub(super) fn tilted_refusal(p: &OpParams) -> &'static str {
    if matches!(p, OpParams::Adaptive2D { .. }) { REST_ADAPTIVE_TILTED } else { REST_PREVIOUS_TILTED }
}

/// Is `p` a 2D Pocket or a 2D Adaptive whose rest area is read from the
/// previous operations (#2033, #1446)?
pub fn reads_previous_ops(p: &OpParams) -> bool {
    rest_of(p).is_some_and(|r| r.source == RestSource::PreviousOperations)
}

/// #4480: is `op` (named `name`) a previous-operations rest pass whose
/// program ahead is not ready now (no current toolpath, a failure, a
/// suppressed cut)? A failure recorded for that reason applies only
/// while this stays true.
#[must_use]
pub fn ahead_not_ready(world: &World, name: &str, op: &crate::schema::Operation) -> bool {
    reads_previous_ops(&op.params) && previous_ops_refusal(world, name, op.setup.as_deref(), &op.params).is_some()
}

/// Why the stock ahead of `name` cannot be established for
/// previous-operations rest mode (#2033): an earlier operation of its
/// setup has no current toolpath, or is suppressed with a cut on record.
/// The stock is then not guessed: generation refuses by this name.
pub(super) fn previous_ops_refusal(world: &World, name: &str, setup: Option<&str>, p: &OpParams) -> Option<String> {
    let consumer = crate::setup::effective(world, setup);
    let head = "rest machining from the previous operations";
    for (n, e) in crate::setup::operation_order(world) {
        if n == name {
            break;
        }
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        if crate::setup::effective(world, op.setup.as_deref()) != consumer {
            continue;
        }
        if op.suppressed {
            // A suppressed cut is never made: it proves nothing.
            if model::toolpath_nonempty(world, &e) {
                let fix = if matches!(p, OpParams::Adaptive2D { .. }) {
                    "unsuppress it, or turn rest machining off"
                } else {
                    "unsuppress it, or use the entered previous tool"
                };
                return Some(format!("{head}: operation '{n}' ahead is suppressed, so its cut is not made - {fix}"));
            }
            continue;
        }
        match super::status_of(world, &e) {
            OpStatus::Ok => {}
            OpStatus::Never => {
                return Some(format!("{head}: operation '{n}' ahead has no toolpath - generate the program in order"));
            }
            OpStatus::Stale => {
                return Some(format!(
                    "{head}: the toolpath of operation '{n}' ahead is stale - regenerate the program in order"
                ));
            }
            OpStatus::Failed => {
                return Some(format!(
                    "{head}: the last generation of operation '{n}' ahead failed - fix it and generate the program in order"
                ));
            }
        }
    }
    None
}

/// Rest machining beside pre-drilled entry: the rest pass enters its
/// own areas and does not read the holes yet, so one of them is turned
/// off rather than one silently dropped.
pub const REST_PREDRILLED: &str =
    "rest machining does not use pre-drilled entry yet - turn off one of the two on this Pocket";

/// The generator's refusal text, without its "invalid machining
/// parameters" heading.
fn said(e: GenError) -> String {
    match e {
        GenError::Invalid(s) | GenError::Empty(s) => s,
        other => other.to_string(),
    }
}

/// The rest group of `p`, when it is a 2D Pocket or a 2D Adaptive with
/// rest machining on.
pub fn rest_of(p: &OpParams) -> Option<&RestParams> {
    match p {
        OpParams::Pocket { rest: Some(r), .. } | OpParams::Adaptive2D { rest: Some(r), .. } => Some(r),
        _ => None,
    }
}

/// The refusal of a 2D Adaptive's rest group (#1446): the entered tool
/// (it proves nothing), values the generator refuses, and each option
/// the rest planner does not read - refused, never silently dropped.
fn adaptive_rest_refusal(p: &OpParams) -> Option<String> {
    let OpParams::Adaptive2D { rest: Some(r), method, blend_turns, corner_relief, .. } = p else {
        return None;
    };
    adaptive_rest_refusal_fields(r, *method, *blend_turns, !corner_relief.is_off(), p.tilt().is_some())
}

/// The same reading of that law from the values a page holds (#2884):
/// the 2D Adaptive page draws its rest group from the destructured draft
/// fields and shows the refusal before Apply. The generator path reads
/// the law over the full params through [`adaptive_rest_refusal`]; one
/// reading serves both.
pub fn adaptive_rest_refusal_fields(
    rest: &RestParams,
    method: AdaptiveMethod,
    blend_turns: bool,
    corner_relief_on: bool,
    tilted: bool,
) -> Option<String> {
    if rest.source != RestSource::PreviousOperations {
        return Some(REST_ADAPTIVE_ENTERED.to_string());
    }
    if let Err(e) = rest.validate_alone() {
        return Some(said(e));
    }
    let why = if method == AdaptiveMethod::Trochoidal {
        REST_ADAPTIVE_TROCHOIDAL
    } else if blend_turns {
        REST_ADAPTIVE_ARC_TURNS
    } else if corner_relief_on {
        REST_ADAPTIVE_CORNER_RELIEF
    } else if tilted {
        REST_ADAPTIVE_TILTED
    } else {
        return None;
    };
    Some(why.to_string())
}

/// The refusal of a Pocket's rest group that needs no tool: values the
/// generator refuses, a strategy it does not run, pre-drilled entry.
pub fn rest_refusal(p: &OpParams) -> Option<String> {
    let OpParams::Pocket { rest: Some(r), strategy, links, .. } = p else {
        return adaptive_rest_refusal(p);
    };
    if let Err(e) = r.validate_alone() {
        return Some(said(e));
    }
    if let Err(e) = rest_strategy(*strategy) {
        return Some(said(e));
    }
    if r.source == RestSource::PreviousOperations && p.tilt().is_some() {
        return Some(REST_PREVIOUS_TILTED.to_string());
    }
    links.approach.predrilled.then(|| REST_PREDRILLED.to_string())
}

/// The refusal of a Pocket's rest group against the tool it mounts: the
/// previous tool must be larger than `tool_diameter`.
pub fn rest_tool_refusal(p: &OpParams, tool_diameter: f64) -> Option<String> {
    rest_of(p).and_then(|r| r.validate(tool_diameter).err()).map(said)
}

/// #3696: 2D Adaptive rest machining plunges only into space the prior
/// stock proves clear, so a selected Helix entry is ignored.
pub const REST_ADAPTIVE_HELIX_ENTRY_NOTE: &str =
    "entry: Helix entry is ignored by 2D Adaptive rest machining - the rest pass plunges only where the previous operations proved the cutter clear";

/// #3696: 2D Adaptive rest machining plunges only into space the prior
/// stock proves clear, so a selected Ramp entry is ignored.
pub const REST_ADAPTIVE_RAMP_ENTRY_NOTE: &str =
    "entry: Ramp entry is ignored by 2D Adaptive rest machining - the rest pass plunges only where the previous operations proved the cutter clear";

/// #3696: 2D Adaptive rest machining plunges only into space the prior
/// stock proves clear, so a selected Arc entry is ignored.
pub const REST_ADAPTIVE_ARC_ENTRY_NOTE: &str =
    "entry: Arc entry is ignored by 2D Adaptive rest machining - the rest pass plunges only where the previous operations proved the cutter clear";

/// The path note when 2D Adaptive rest machining ignores the selected
/// entry (`Helix`, `Ramp` or `Arc`). `None` for `Plunge`.
#[must_use]
pub fn adaptive_rest_entry_note(entry: Entry3D) -> Option<&'static str> {
    match entry {
        Entry3D::Plunge => None,
        Entry3D::Helix => Some(REST_ADAPTIVE_HELIX_ENTRY_NOTE),
        Entry3D::Ramp => Some(REST_ADAPTIVE_RAMP_ENTRY_NOTE),
        Entry3D::Arc => Some(REST_ADAPTIVE_ARC_ENTRY_NOTE),
    }
}

/// #1446 / #3355 / #3696: the 2D Adaptive rest pass keeps its own order
/// and plunges only into proved-clear space; name ignored options rather
/// than dropping them silently.
pub(super) fn say_adaptive_rest_ignored(path: &mut Toolpath, pass_start: PassStart, entry: Entry3D) {
    let mut notes = Vec::new();
    if pass_start != PassStart::Auto {
        notes.push(PASS_START_REST_NOTE.to_owned());
    }
    if let Some(note) = adaptive_rest_entry_note(entry) {
        notes.push(note.to_owned());
    }
    super::predrilled_entry::say(path, notes);
}

/// #3696: surface held-back rest material from a 2D Adaptive rest pass
/// as an advisory warning in operation status too.
#[must_use]
pub fn rest_material_left_warning(path: &Toolpath) -> Option<crate::verify::Warning> {
    let (at, area_mm2) = rest_held_back_move(path)?;
    Some(crate::verify::Warning::RestMaterialLeft { at, area_mm2 })
}
