//! Height, rotary-radial, and flat-area command gates (split from `commands/operation/gates.rs`).

use flecs_ecs::prelude::World;

use crate::commands::CommandError;
use crate::operation::{self, OpParams, SrcRef};

/// The heights door (M11.3 A), one call for every command that writes
/// params or a source: ordering on resolved values (an op that would cut
/// upward), then every From: Selection height resolving against the
/// op's own source - an empty or vanished selection refuses by name
/// here, never reaches a generator as a silent 0 - and a trochoidal
/// microlift that would feed above the clearance plane (#774).
pub(super) fn heights_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    if let Some(why) = params.face_floor_stock_refusal() {
        return Err(CommandError::Invalid(why.into()));
    }
    if let Some(why) = operation::selection_heights_sane(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::floor_stock_depth_refusal(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(why));
    }
    if !operation::depth_sane(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(downward_refusal(world, setup, src, params)));
    }
    if let Some(why) = operation::microlift_sane(world, setup, Some(src), params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::contour_tab_refusal(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    if let Some(why) = operation::contour_finish_work_refusal(world, setup, src, params) {
        return Err(CommandError::Invalid(why));
    }
    Ok(())
}

/// The upward-cut sentence. Face names Top Z and Cut Z with the resolved
/// numbers and one correction. Every other kind keeps the shared sentence.
fn downward_refusal(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> String {
    let shared = format!(
        "a {} operation must cut downward: its top height resolves below its bottom height (check the From references)",
        params.kind()
    );
    let OpParams::Face { .. } = params else {
        return shared;
    };
    let Ok(r) = operation::resolve_params(world, setup, Some(src), params) else {
        return shared;
    };
    match (r.face_top, r.bottom) {
        (Some(t), Some(c)) if t < c => format!(
            "a {} operation must cut downward: Top Z (first cut level) {t:.3} resolves below Cut Z {c:.3} (check the From references). Raise Top Z or lower Cut Z.",
            params.kind()
        ),
        _ => shared,
    }
}

/// The rotary radial door (#2774): a clearance or retract radius that stands
/// inside the stock's or the part's own radius about the fitted axis is
/// refused when the parameters are made or edited, in the generator's own
/// words. Open for every other kind and for a rotary op that still uses the
/// Z planes; the generator's own law stays the backstop.
pub(super) fn rotary_radial_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    match operation::radial_gate(world, setup, src, params) {
        Some(why) => Err(CommandError::Invalid(why)),
        None => Ok(()),
    }
}

/// The flat-area door: a pocket-family selection that collapses to a
/// line seen from above (a vertical wall's rim, a non-horizontal face)
/// is refused when it is picked or the kind is set, with the fix, not
/// only later at Generate - which keeps the same refusal as backstop.
pub(super) fn area_gate(
    world: &World,
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
) -> Result<(), CommandError> {
    match operation::selection_refusal(world, setup, src, params) {
        Some(why) => Err(CommandError::Invalid(why)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{Height, SrcRef};

    #[test]
    fn a_face_that_cuts_upward_names_top_z_and_cut_z() {
        let world = crate::world::new_world();
        let params = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            tilt: None,
            blend_turns: false,
            blend_radius: None,
            stepover: 8.0,
            clearance_z: Height::fixed(5.0),
            cut_z: Height::fixed(-0.5),
            top_z: Some(Height::fixed(-0.6)),
            stepdown: Some(0.5),
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            picks: Default::default(),
        };
        let err = heights_gate(&world, None, &SrcRef::Stock, &params).expect_err("upward face");
        let msg = err.to_string();
        assert!(msg.contains("must cut downward"), "{msg}");
        assert!(msg.contains("Top Z"), "{msg}");
        assert!(msg.contains("Cut Z"), "{msg}");
        assert!(msg.contains("-0.600") && msg.contains("-0.500"), "{msg}");
        assert!(msg.contains("Raise Top Z") || msg.contains("lower Cut Z"), "{msg}");
    }
}
