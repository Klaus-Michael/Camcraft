//! #6382: the side that a 2D Chamfer's Auto resolved, drawn in the viewport
//! on the picked rings before Generate: a few arrows stand on each picked
//! closed ring and point to the side the tool will run on (into the ring
//! for Inside, out of it for Outside). The verdict is `contour_auto_side`,
//! the same memoized walk the properties note reads, so the arrows can
//! never name a side the generator does not take.
//!
//! The arrows are built once per input (the resolved pick outlines by
//! their cache id, and the verdict) and held in the pick-highlight cache
//! (crates/ui/AGENTS.md, "Frame cost"); a frame only projects them.
//!
//! Provenance: our own display design; no vendor material consulted.

use std::sync::Arc;

use camcraft_app::model;
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::machining2d::Side;
use camcraft_app::operation::{self, GeoSel, OpParams, SrcRef};
use camcraft_app::schema::Operation;
use flecs_ecs::prelude::*;

use crate::egui_app::colorvision::palette_of;
use crate::interact::project_uv;
use crate::pick_highlight::{self, ResolvedHighlights};
use crate::state::State;

/// Arrows on one ring, at most.
const PER_RING: usize = 4;

/// How far (mm) a ring's points may differ in Z and still count as horizontal.
const FLAT_EPS: f64 = 1e-4;

/// One world-space stroke of an arrow.
pub(crate) type Stroke3 = ([f64; 3], [f64; 3]);

/// The cached strokes for one (outline set, verdict) input.
#[derive(Default)]
pub(crate) struct SideSlot {
    key: Option<(u64, bool)>,
    strokes: Arc<Vec<Stroke3>>,
    /// Builds so far, for the still-frame pin.
    pub(crate) builds: u64,
}

/// Whether the open operation is a 2D Chamfer on Side Auto.
fn auto_chamfer(state: &State) -> bool {
    !state.op_ui.name.is_empty() && matches!(&state.op_ui.params, OpParams::Chamfer2D { side: Side::Auto, .. })
}

/// The verdict to draw for the rings `drawn`: only when they are the open
/// Chamfer's own committed picks. Another collector (the Setups face
/// picker, say) can own the drawn picks while the Chamfer stays open; its
/// rings carry no side of this operation (#6858 review).
fn verdict(state: &State, drawn: &[GeoSel]) -> Option<bool> {
    // The committed picks, as the highlight draws them and the note reads
    // them, borrowed in place: no clone of the operation (#6382 review).
    let e = model::find_by_name(&state.world, &state.op_ui.name)?;
    let _s = crate::frame_cost::span("ui/viewport.chamfer_side.verdict");
    e.entity_view(&state.world).try_get::<&Operation>(|op| {
        if !matches!(&op.src, SrcRef::Selection(items) if items.as_slice() == drawn) {
            return None;
        }
        operation::contour_auto_side(&state.world, op.setup.as_deref(), &op.src, &state.op_ui.params)
    })
    .flatten()
}

/// The arrows of every flat closed ring of `hl`: the shaft and two head
/// strokes each. `region` is the generator's own region of the selection
/// ([`operation::selection_side::region`]): at the middle of a ring's
/// segment the region stands on one side only when that segment is a cut
/// boundary, and the arrow points to the region side for `inside` and away
/// from it otherwise. A segment the region borders on both sides or on
/// neither (an inner edge of fused rings, say) gets no arrow. Holes,
/// nesting and overlap are therefore the generator's, not a copy of its rule.
pub(crate) fn build(hl: &ResolvedHighlights, inside: bool, region: &Region) -> Vec<Stroke3> {
    let mut out = Vec::new();
    for poly in hl.polylines.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let pts = &poly.pts;
        // A side mark that cannot be told from its XY shadow is worse than
        // none: only a horizontal ring draws (a tilted one draws nothing).
        if pts.iter().any(|p| !p[2].is_finite() || (p[2] - pts[0][2]).abs() > FLAT_EPS) {
            continue;
        }
        let n = pts.len();
        let perim: f64 = (0..n).map(|i| (pts[(i + 1) % n][0] - pts[i][0]).hypot(pts[(i + 1) % n][1] - pts[i][1])).sum();
        if !(perim.is_finite() && perim > 1e-9) {
            continue;
        }
        let len = (perim * 0.06).clamp(1.0, 12.0);
        let probe = (perim * 1e-3).clamp(1e-3, 0.05);
        let step = n.div_ceil(PER_RING).max(1);
        for i in (0..n).step_by(step) {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            if !(l.is_finite() && l > 1e-9) {
                continue;
            }
            let left = [-dy / l, dx / l];
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
            let in_left = region.contains(Point2::new(m[0] + left[0] * probe, m[1] + left[1] * probe));
            let in_right = region.contains(Point2::new(m[0] - left[0] * probe, m[1] - left[1] * probe));
            if in_left == in_right {
                continue;
            }
            // `region_left`: the region stands to the left of travel.
            let s = if inside == in_left { 1.0 } else { -1.0 };
            let dir = [left[0] * s, left[1] * s];
            let tip = [m[0] + dir[0] * len, m[1] + dir[1] * len, m[2]];
            out.push((m, tip));
            for turn in [2.6_f64, -2.6] {
                let (c, si) = (turn.cos(), turn.sin());
                let h = [dir[0] * c - dir[1] * si, dir[0] * si + dir[1] * c];
                out.push((tip, [tip[0] + h[0] * len * 0.35, tip[1] + h[1] * len * 0.35, m[2]]));
            }
        }
    }
    out
}

/// The slot's strokes for `(hl, inside)`: the held ones when the key is
/// unchanged, else a rebuild stored under the new key.
fn cached(slot: &mut SideSlot, hl: &ResolvedHighlights, inside: bool, region: impl FnOnce() -> Option<Region>) -> Arc<Vec<Stroke3>> {
    let key = (hl.id, inside);
    if slot.key == Some(key) {
        return Arc::clone(&slot.strokes);
    }
    let built = Arc::new(region().map(|r| build(hl, inside, &r)).unwrap_or_default());
    *slot = SideSlot { key: Some(key), strokes: Arc::clone(&built), builds: slot.builds.saturating_add(1) };
    built
}

/// The region of the closed rings of `hl` themselves (the generator's own
/// `Region::new` law), for tests that have no document behind the rings.
#[cfg(test)]
pub(crate) fn ring_region(hl: &ResolvedHighlights) -> Region {
    let loops = hl
        .polylines
        .iter()
        .filter(|p| p.closed && p.pts.len() >= 3)
        .filter_map(|p| camcraft_app::geo2d::Loop::new(p.pts.iter().map(|q| Point2::new(q[0], q[1])).collect()).ok())
        .collect();
    Region::new(loops).unwrap_or_default()
}

#[cfg(test)]
pub(crate) fn build_of(hl: &ResolvedHighlights, inside: bool) -> Vec<Stroke3> {
    build(hl, inside, &ring_region(hl))
}

#[cfg(test)]
pub(crate) fn cached_of(slot: &mut SideSlot, hl: &ResolvedHighlights, inside: bool) -> Arc<Vec<Stroke3>> {
    cached(slot, hl, inside, || Some(ring_region(hl)))
}

/// The cached strokes for this frame (empty when nothing draws).
#[cfg(test)]
pub(crate) fn strokes(state: &State) -> Arc<Vec<Stroke3>> {
    current(state).unwrap_or_default()
}

/// The strokes when an Auto Chamfer has a verdict; `None` costs no allocation.
fn current(state: &State) -> Option<Arc<Vec<Stroke3>>> {
    if !auto_chamfer(state) {
        return None;
    }
    let drawn = crate::interact::shown_picks(state);
    let inside = verdict(state, &drawn)?;
    let hl = pick_highlight::resolved_for(state, drawn);
    let mut inner = pick_highlight::lock(state);
    // On a cache miss only: the generator's region of the open Chamfer's own
    // committed picks (the drawn picks are equal to them, see `verdict`).
    let region = || {
        let e = model::find_by_name(&state.world, &state.op_ui.name)?;
        e.entity_view(&state.world)
            .try_get::<&Operation>(|op| match &op.src {
                SrcRef::Selection(items) => operation::selection_side::region(&state.world, op.setup.as_deref(), items, &state.op_ui.params),
                _ => None,
            })
            .flatten()
    };
    Some(cached(&mut inner.side, &hl, inside, region))
}

/// Calls `f(a, b, rgb)` for each arrow stroke, in viewport uv: the same
/// ink as the Boundary group's machined-side arrows. A still frame builds
/// no arrows and clones no operation; the verdict is the selection memo's
/// hit, the same one the properties note reads each frame.
pub(crate) fn for_each_mark(state: &State, aspect: f64, mut f: impl FnMut([f32; 2], [f32; 2], [f32; 3])) {
    let Some(strokes) = current(state).filter(|s| !s.is_empty()) else {
        return;
    };
    let rgb = palette_of(&state.session_prefs).bound_include;
    let mvp = state.cam.mvp(aspect);
    for (a, b) in strokes.iter() {
        if let (Some(a), Some(b)) = (project_uv(&mvp, *a), project_uv(&mvp, *b))
            && a != b
        {
            f(a, b, rgb);
        }
    }
}

#[cfg(test)]
#[path = "chamfer_side_viz_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "chamfer_side_viz_pick_tests.rs"]
mod pick_tests;
