//! What a Face's job reads before a path exists: the cutter as wide as its
//! edges sweep (#8826), and a Cut Z that is not under the stock (#8825).
//! Both stand at the job door, so each generation passes them.
//!
//! Provenance: our own; the diameters are the cutter body's published data
//! (ISO 13399 `DC` and the widest cut), and that a face cut stays inside the
//! stock is plain shop practice. No vendor material consulted.

use super::face_plane::LEVEL_TOL;
use super::{GenError, OpParams, ResolvedHeights};
use crate::cl::TiltedFrame;
use crate::geometry::{Point3, Triangle};
use crate::tools::Tool;
use crate::units;
use flecs_ecs::prelude::World;

/// The head of the note on a Face whose incoming stock cannot be read.
const FLOOR_UNREAD: &str = "the stock that the earlier setups left cannot be read, so Cut Z was checked only against the bottom of the uncut stock. The real bottom can be higher: check that Cut Z is not below it";

/// Two opposite corners of a box.
type Bounds = (Point3, Point3);

/// The stock that a Face meets: its facets, its box, and in a setup entered
/// with the stock of an earlier one the box of the body that was left there
/// ([`entered_bounds`]).
pub(super) struct FaceStock<'a> {
    pub facets: &'a [Triangle],
    pub aabb: Option<Bounds>,
    pub entered: Option<Bounds>,
}

/// #8826: the tool that a Face plans with. A mill with a lead angle can be
/// typed at its nominal size, and its edges sweep wider above the tip. The
/// descent, the run-on, the links and the bands beside an edge read
/// `diameter`, so it is the widest sweep here. The stepover reads the flat
/// at the tip (`Tool::face_width`), which does not change. Each other kind
/// keeps the tool as it is. The live checks of the post (fixtures, Do not
/// touch, the first traverse) judge the path with this same tool.
pub(crate) fn planned_tool(tool: Tool, params: &OpParams) -> Tool {
    if !matches!(params, OpParams::Face { .. }) {
        return tool;
    }
    Tool { diameter: tool.swept_diameter(), ..tool }
}

/// The bounds of the body that the earlier setups left for this Face. The
/// stock box of such a setup is the block before the first cut, so turned
/// over it still holds what was faced away. `None` for another kind and for a
/// setup with its own stock. A body that cannot be read (a tilted cut ahead)
/// gives no bounds and the note [`FLOOR_UNREAD`] for the path: the uncut box
/// judges then, and the real bottom can be higher.
pub(super) fn entered_bounds(
    world: &World,
    params: &OpParams,
    op_name: &str,
    setup: Option<&str>,
    tool_r: f64,
) -> (Option<Bounds>, Option<String>) {
    if !matches!(params, OpParams::Face { .. }) {
        return (None, None);
    }
    match crate::rest::entered_body(world, op_name, setup, tool_r) {
        Ok(body) => (body.and_then(|(_, b)| b.holding_bounds()), None),
        Err(e) => {
            tracing::warn!(op = %op_name, "the carried body is unreadable, Cut Z is judged against its uncut block: {e}");
            (None, Some(format!("{FLOOR_UNREAD} ({e})")))
        }
    }
}

/// The lowest corner of a box along the tool axis, in the cutting frame.
fn box_bottom((lo, hi): Bounds, frame: Option<&TiltedFrame>) -> f64 {
    let Some(f) = frame else { return lo.z };
    (0..8)
        .map(|i| {
            f.z_local(Point3::new(
                if i & 1 == 0 { lo.x } else { hi.x },
                if i & 2 == 0 { lo.y } else { hi.y },
                if i & 4 == 0 { lo.z } else { hi.z },
            ))
        })
        .fold(f64::INFINITY, f64::min)
}

/// The lowest point of the stock along the tool axis, in the cutting frame.
/// Tilted, the facets are read where there are any. The uncut block and the
/// box of the body left in it both hold the real stock, so the higher of
/// their bottoms is the nearer one.
fn stock_bottom(stock: &FaceStock<'_>, frame: Option<&TiltedFrame>) -> Option<f64> {
    let aabb = stock.aabb?;
    let uncut = match frame {
        Some(f) if !stock.facets.is_empty() => {
            stock.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|p| f.z_local(p)).fold(f64::INFINITY, f64::min)
        }
        _ => box_bottom(aabb, frame),
    };
    let low = stock.entered.map_or(uncut, |b| uncut.max(box_bottom(b, frame)));
    low.is_finite().then_some(low)
}

/// #8825: refuse a Face whose Cut Z is under the stock bottom. There is no
/// stock to face there, and the tool cuts what the stock stands on, modelled
/// or not. Cut Z at the bottom itself is legal; no stock, no verdict.
pub(super) fn floor_refusal(
    world: &World,
    params: &OpParams,
    hs: &ResolvedHeights,
    stock: &FaceStock<'_>,
    frame: Option<&TiltedFrame>,
) -> Result<(), GenError> {
    if !matches!(params, OpParams::Face { .. }) {
        return Ok(());
    }
    // The resolved heights carry the frame's origin (`generate`'s `oz`).
    let Some(cut) = hs.bottom.map(|z| z - frame.map_or(0.0, |f| f.origin.z)) else { return Ok(()) };
    let Some(low) = stock_bottom(stock, frame) else { return Ok(()) };
    if cut >= low - LEVEL_TOL {
        return Ok(());
    }
    let unit = units::of(world);
    let len = |v: f64| units::len(v, unit, 3);
    Err(GenError::invalid_field(
        format!(
            "Face: Cut Z {} is {} {} below the stock bottom Z {}, so the tool would cut what the stock stands on. Raise Cut Z to the stock bottom or above it, or correct the stock.",
            len(cut),
            len(low - cut),
            unit.suffix(),
            len(low),
        ),
        "Cut Z",
    ))
}
