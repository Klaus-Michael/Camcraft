//! The translucent fills of the 3D scene, in draw order after the solids:
//! the shown operations' cut regions, the Boundary group's preview and the
//! walls of the radius heights' cylinders (#8007). None of them writes
//! depth, adds a wire or is read by a pick.
//! Provenance: our own code, split out of `world`.

use std::sync::Arc;

use super::Sources;
use crate::state::State;
use crate::viewport::GpuPart;
use crate::work_turn::TurnView;

pub(super) fn push(state: &State, work_view: Option<&TurnView>, parts: &mut Vec<GpuPart>, sources: &mut Sources) {
    let fills = crate::frame_cost::span("scene/parts.region_fills");
    for (z, region, fill_id, plane) in crate::interact::shown_regions(state) {
        let Some(region) = region else { continue };
        let Ok(tris) = crate::frame_cost::time("scene/parts.region_fills.triangulate", || region.triangles()) else { continue };
        if tris.is_empty() {
            continue;
        }
        // #4266: the fill rides the work turn, cached under its kept
        // region's own id (frame_memo's, the input itself - a still
        // frame computes nothing again). An unkept region (its stamp
        // cannot resolve) is rebuilt every frame like the region itself.
        let id = fill_id.map(|i| (i, tris.len()));
        let verts = crate::region_plane::turned_flat(state, &tris, z, plane.as_ref(), id, work_view);
        parts.push(GpuPart { source: None, verts, selected: false, stock: false, fill: true, classes: Vec::new() });
    }
    drop(fills);
    // The Boundary group's preview of the area the draft machines (M11.5
    // UX), filled like the committed region while the group is open.
    let preview = crate::frame_cost::span("scene/parts.boundary_preview");
    // #2246: the triangles were made with the preview; a frame reads them.
    if let Some((z, tris, plane)) = crate::boundary_viz::preview_fill(state) {
        let id = (tris.as_ptr() as u64, tris.len());
        let verts = crate::region_plane::turned_flat(state, tris, z, plane.as_ref(), Some(id), work_view);
        parts.push(GpuPart { source: None, verts, selected: false, stock: false, fill: true, classes: Vec::new() });
    }
    drop(preview);
    // #8007: the radius heights' cylinders. They stand about the axis that
    // the work turns about, so the work turn leaves them where they are.
    let cylinders = crate::frame_cost::time("scene/parts.height_cylinders", || crate::radial_view::drawn(state));
    if !cylinders.fill.is_empty() {
        sources.push((parts.len(), Arc::clone(&cylinders.fill)));
        let (verts, classes) = (cylinders.fill.as_ref().clone(), cylinders.classes.clone());
        parts.push(GpuPart { source: None, verts, selected: false, stock: false, fill: true, classes });
    }
}
