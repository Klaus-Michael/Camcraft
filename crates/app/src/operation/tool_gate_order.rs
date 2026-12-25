//! The order of a kind's fitting tools (`tool_gate::fitting_tools`):
//! the quick-add and the feature list mount the LAST name, so a kind
//! whose family holds a tool for a narrower job lists that tool first.
//!
//! Provenance: our own command-layer design; no vendor material
//! consulted.

use crate::tools::ToolKind;

use crate::operation::OpType;

/// Sort `fit` (name-sorted) for `ty`'s pick. A stable sort keeps the
/// name order inside each group.
pub(super) fn order(ty: OpType, fit: &mut [(String, ToolKind)]) {
    match ty {
        // #4741: a new Slot has a flat floor. A ball (the round floor's
        // tool) is listed before the flat tools, so that pick is a flat
        // tool when the library has one.
        OpType::Slot => fit.sort_by_key(|(_, k)| *k != ToolKind::BallNose),
        // #5566: a new Threading op prefers a threading insert over a grooving
        // blade; quick-add mounts the last name here, so list Groove first.
        OpType::Threading => fit.sort_by_key(|(_, k)| *k != ToolKind::Groove),
        // #1531: a new 3D Finish seeds the Parallel pattern, which cuts
        // with a ball, so a ball is listed last and the quick-add mounts
        // one when the library has one.
        OpType::Finish3D => fit.sort_by_key(|(_, k)| *k == ToolKind::BallNose),
        // #5776: a chamfer mill only spots, and on Auto it does. A new
        // Drill is meant to drill, so the chamfer mills are listed before
        // the hole tools and that pick is a hole tool when the library
        // has one. #897: a spot drill is refused on Auto and a center drill
        // on every cycle, so both come before the chamfer mills.
        OpType::Drill => fit.sort_by_key(|(_, k)| match k {
            ToolKind::CenterDrill => 0,
            ToolKind::SpotDrill => 1,
            ToolKind::Taper => 2,
            _ => 3,
        }),
        // #897: a spot drill chamfers only at its own point angle, so a new
        // 2D Chamfer mounts a chamfer mill when the library has one.
        OpType::Chamfer2D => fit.sort_by_key(|(_, k)| *k != ToolKind::SpotDrill),
        _ => {}
    }
}
