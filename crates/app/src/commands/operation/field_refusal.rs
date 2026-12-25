//! The "not usable" refusal by name (#3545): when an operation's
//! parameters fail `OpParams::is_sane`, the commands say which field
//! broke which rule, in the field names that MCP and the project file
//! use, so a caller can correct the call.
//!
//! Provenance: our own domain model.

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::model;
use crate::operation::OpParams;
use crate::project;

/// Top-level fields that every kind carrying them asks to be positive
/// (`OpParams::is_sane` and the nested kinds' own doors).
const POSITIVE: [&str; 7] = [
    "stepdown",
    "stepover",
    "feed",
    "plunge_feed",
    "tolerance",
    "helix_radius",
    "boundary_feed",
];

/// Top-level fields that every kind carrying them asks to be 0 or more.
const NON_NEGATIVE: [&str; 1] = ["stock_to_leave"];

/// Top-level counts that every kind carrying them asks to be 1 or more
/// (#7470, #7471: the rotary kinds' cap on their stepdown levels).
const AT_LEAST_ONE: [&str; 1] = ["max_passes"];

/// The refusal for parameters that failed `is_sane`: the generic
/// sentence, followed by the first field that breaks its rule when
/// one of the shared fields is the cause.
pub(super) fn unusable(params: &OpParams) -> String {
    let head = format!(
        "operation parameters are not usable for a {} operation",
        params.kind()
    );
    match field_problem(params) {
        Some(why) => format!("{head}: {why}"),
        None => head,
    }
}

/// The first shared field that breaks its rule, by name and value.
/// Nested objects (a wire's 4-axis block, a tilt) are not read: their
/// fields have rules of their own.
fn field_problem(params: &OpParams) -> Option<String> {
    let json = project::params_to_json(params);
    // The parameters are externally tagged: `{ "<kind>": { fields } }`.
    let fields = json.as_object()?.values().next()?.as_object()?;
    let number = |key: &str| fields.get(key).and_then(serde_json::Value::as_f64);
    POSITIVE
        .iter()
        .find_map(|&key| {
            number(key)
                .filter(|v| !(v.is_finite() && *v > 0.0))
                .map(|v| format!("{key} must be greater than 0 (got {v})"))
        })
        .or_else(|| {
            // #7434: a 2D Contour's wall stock may be negative.
            let signed = matches!(params, OpParams::Contour { .. });
            NON_NEGATIVE.iter().filter(|_| !signed).find_map(|&key| {
                number(key)
                    .filter(|v| !(v.is_finite() && *v >= 0.0))
                    .map(|v| format!("{key} must be 0 or more (got {v})"))
            })
        })
        .or_else(|| {
            AT_LEAST_ONE.iter().find_map(|&key| {
                number(key).filter(|v| *v < 1.0).map(|v| format!("{key} must be 1 or more (got {v})"))
            })
        })
        .or_else(|| window_problem(params))
        .or_else(|| cap_problem(params))
}

/// #7470, #7471, #7472: Rotary Flow's, Rotary Guided's and Rotary
/// Parallel's cap on their stepdown levels has nothing to cap without it.
fn cap_problem(params: &OpParams) -> Option<String> {
    let (OpParams::RotaryFlow { stepdown: None, max_passes: Some(m), .. }
    | OpParams::RotaryGuided { stepdown: None, max_passes: Some(m), .. }
    | OpParams::RotaryParallel { stepdown: None, max_passes: Some(m), .. }) = params
    else {
        return None;
    };
    Some(format!("max_passes caps the stepdown's levels - set stepdown, or clear max_passes (got {m} with no stepdown)"))
}

/// #6462: the Rotary Guided window, by its key: a finite From before To.
fn window_problem(params: &OpParams) -> Option<String> {
    let OpParams::RotaryGuided { axial_window: Some([a, b]), .. } = params else { return None };
    (!crate::operation::rotary_guided_window_sane(Some([*a, *b])))
        .then(|| format!("axial_window: From must come before To, both finite (got [{a}, {b}])"))
}

/// #7434: a 2D Contour's negative wall stock (an undersize wall) against
/// the mounted tool's radius, refused by name when the operation is made,
/// edited or re-tooled. Open for every other kind and for a tool name that
/// does not resolve (the tool door names that one); the generator asks
/// the same question at Generate.
pub(super) fn wall_stock_gate(world: &World, params: &OpParams, tool: &str) -> Result<(), CommandError> {
    let OpParams::Contour { stock_to_leave, .. } = params else {
        return Ok(());
    };
    let Some(def) = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e)) else {
        return Ok(());
    };
    crate::machining2d::wall_stock_refusal(*stock_to_leave, def.diameter * 0.5).map_or(Ok(()), |why| Err(CommandError::Invalid(why)))
}
