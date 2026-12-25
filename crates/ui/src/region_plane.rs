//! Where an operation's machined area draws (#6866): the orange outline
//! and the translucent fill of each selected operation, and the plane
//! they stand on. An operation without a tilt (or with an upright one)
//! draws flat at its region level, as it always did. A 3+2-indexed
//! operation draws in its OWN tilted plane: `operation::region_of` hands
//! the region back as the world-XY shadow of the local region, cast from
//! the local plane `operation::region_shadow_plane` names, and the level
//! `operation::region_z` gives is the fold coordinate the height planes
//! read (`height_display::point`). [`RegionPlane::lift`] takes a shadow
//! point back to the local plane and stands it at that level, so the
//! fill, the outline and the height planes agree. Each operation reads
//! its own frame: a selected op's tilt may differ from the open draft's.
//!
//! Display only: no generation, verify or post law reads this module.
//!
//! Provenance: rigid-frame display law (the op's own `TiltedFrame`); our
//! own design, no vendor material.

use std::hash::{DefaultHasher, Hash, Hasher};

use camcraft_app::cl::TiltedFrame;
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::geometry::Point3;
use camcraft_app::operation;
use camcraft_app::schema::Operation;
use camcraft_app::model;

use crate::egui_app::ground_ink::{Overlay, overlay};
use crate::interact::{ftoz, push_line};
use crate::state::State;
use crate::work_turn::TurnView;

/// The tilted plane one operation's region draws on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionPlane {
    frame: TiltedFrame,
    /// The local Z the world shadow was cast from.
    shadow: f64,
}

impl RegionPlane {
    /// `Some(None)`: no tilt, or an upright one - the op draws flat,
    /// exactly as before. `Some(Some(_))`: a tilted op's plane. `None`:
    /// a tilt whose shadow plane cannot be read - nothing honest to draw
    /// (`region_of` has no region then either).
    pub(crate) fn of(state: &State, op: &Operation) -> Option<Option<Self>> {
        let Some(frame) = tilted_frame(op) else { return Some(None) };
        let shadow = operation::region_shadow_plane(&state.world, op, &frame)?;
        // The tilt door refuses an edge-on plane; its shadow is no region.
        (frame.axis[2].abs() > 1e-9 && shadow.is_finite()).then_some(Some(Self { frame, shadow }))
    }

    /// A point of the world-XY shadow back on the tilted plane, standing
    /// at fold level `z` (`region_z`, the height planes' coordinate).
    pub(crate) fn lift(&self, p: Point2, z: f64) -> Point3 {
        let f = &self.frame;
        let dx = p.x - f.origin.x - self.shadow * f.axis[0];
        let dy = p.y - f.origin.y - self.shadow * f.axis[1];
        // u x v = axis: the XY part of the basis has determinant axis.z.
        let det = f.axis[2];
        let x = (dx * f.v[1] - dy * f.v[0]) / det;
        let y = (f.u[0] * dy - f.u[1] * dx) / det;
        crate::height_display::point(Some(f), x, y, z)
    }

    /// A point of the local plane as its world-XY shadow: where the
    /// shadow region stands (an open boundary's side probe).
    pub(crate) fn shadow(&self, p: Point2) -> Point2 {
        let w = self.frame.to_world(Point3::new(p.x, p.y, self.shadow));
        Point2::new(w.x, w.y)
    }

    /// `src` folded with every bit of the plane: a cached fill answer
    /// under one tilt is never read under another.
    fn key(&self, src: u64) -> u64 {
        let f = &self.frame;
        let mut h = DefaultHasher::new();
        src.hash(&mut h);
        let o = [f.origin.x, f.origin.y, f.origin.z, self.shadow];
        o.iter().chain(&f.u).chain(&f.v).chain(&f.axis).for_each(|v| v.to_bits().hash(&mut h));
        h.finish()
    }
}

/// The op's own tilt frame, when it stands tilted.
pub(crate) fn tilted_frame(op: &Operation) -> Option<TiltedFrame> {
    op.params.tilt()?.frame().filter(|f| !f.is_upright())
}

/// One vertex of a region at fold level `z`, on its plane.
fn vert(plane: Option<&RegionPlane>, p: Point2, z: f64) -> [f32; 3] {
    let w = plane.map_or(Point3::new(p.x, p.y, z), |pl| pl.lift(p, z));
    [ftoz(w.x), ftoz(w.y), ftoz(w.z)]
}

/// A triangulated region (a region or boundary fill at level `z`) on
/// its plane, then turned with the work: the playback turn applies
/// once, on top. `id` is the fill's kept identity (frame_memo's fill id,
/// or the preview slice's allocation); a cached answer is keyed on it,
/// the plane and the turn, built once and read on every other frame.
pub(crate) fn turned_flat(
    state: &State,
    tris: &[[Point2; 3]],
    z: f64,
    plane: Option<&RegionPlane>,
    id: Option<(u64, usize)>,
    view: Option<&TurnView>,
) -> Vec<[f32; 3]> {
    let build = || {
        let mut verts: Vec<[f32; 3]> = tris.iter().flat_map(|t| t.iter().map(|p| vert(plane, *p, z))).collect();
        crate::work_turn::turn_verts(&mut verts, view);
        verts
    };
    match (view, id) {
        (Some(v), Some((src, len))) => {
            let probe = crate::frame_cache::probe3(
                tris.first().map(|t| vert(plane, t[0], z)).unwrap_or_default(),
                tris.last().map(|t| vert(plane, t[2], z)).unwrap_or_default(),
            );
            let src = plane.map_or(src, |p| p.key(src));
            state.frame_cache.turned_verts.turned(src, len, v.bits, probe, build).as_ref().clone()
        }
        _ => build(),
    }
}

/// The selected operation's cutting region, in warning orange (our own
/// display choice): "what gets cut", outlined even before the operation
/// has ever been generated. The loops come straight from
/// [`operation::region_of`] and the open runs a Contour pick list adds
/// from [`operation::chains_of`] - both the generators' own construction,
/// one source each - so the outline cannot disagree with the path, and an
/// operation whose source vanished shows nothing rather than a stale
/// outline. A tilted operation's loops stand on its own plane (#6866).
pub(crate) fn region_lines(state: &State) -> Vec<[f32; 6]> {
    let mut out = Vec::new();
    let color = overlay(Overlay::Region);
    visit_region_outlines(state, |_| true, |z, plane, points, closed| {
        let point = |p: Point2| plane.map_or(Point3::new(p.x, p.y, z), |pl| pl.lift(p, z));
        for pair in points.windows(2) {
            push_line(&mut out, point(pair[0]), point(pair[1]), color);
        }
        if closed {
            push_line(&mut out, point(points[points.len() - 1]), point(points[0]), color);
        }
    });
    out
}

/// Each shown outline: its level, its plane (`None`: flat), its points
/// and whether it closes. A tilted op's open runs are not drawn: they are
/// picks, which generation refuses under a tilt (`region_of` draws no
/// region for them either).
pub(crate) fn visit_region_outlines(
    state: &State,
    includes_level: impl Fn(f64) -> bool,
    mut visit: impl FnMut(f64, Option<&RegionPlane>, &[Point2], bool),
) {
    for (name, entity) in model::named_entities(&state.world) {
        if state.hidden_paths.contains(&name) || crate::play_setup::elsewhere(state, &name)
            || !model::is_operation(&state.world, &entity)
            || !state.selection.is_selected(&state.world, &entity)
        {
            continue;
        }
        let Some(op) = model::operation_of(&state.world, &entity) else {
            continue;
        };
        let Some(z) = operation::region_z(&state.world, op.setup.as_deref(), Some(&op.src), &op.params) else {
            continue; // the region plane's source is gone - draw nothing
                      // rather than an outline at a guessed level
        };
        let Some(plane) = RegionPlane::of(state, &op) else { continue };
        if !includes_level(z) {
            continue;
        }
        if let Some(region) = crate::frame_memo::region_of(&state.world, &name, &op) {
            for shape in region.loops() {
                let points = shape.points();
                if points.len() >= 3 {
                    visit(z, plane.as_ref(), points, true);
                }
            }
        }
        // Open runs have no closing chord.
        for run in crate::frame_memo::chains_of(&state.world, &name, &op) {
            if run.len() >= 2 && tilted_frame(&op).is_none() {
                visit(z, None, &run, false);
            }
        }
    }
}

// The region outline's orange is shared by `region_lines` and the height
// planes, so the "what gets cut" level reads as one thing: the
// `LineInks::region` row through `overlay(Overlay::Region)` (#4209).

/// One shown region: its level, its region, its fill id and its plane.
pub(crate) type Shown = (f64, Option<Region>, Option<u64>, Option<RegionPlane>);

/// What `region_lines` actually paints, per SELECTED operation whose
/// source resolves geometry: the operation's committed `region_z`, its
/// region - `None` for an open-runs-only pick (a Contour chain has outline
/// but no area to fill) - and its plane. `height_planes` defers a region
/// rectangle to the flat levels and the scene collectors fill these areas:
/// the same gate the outline runs under, no parallel truth, so a rectangle
/// neither doubles a standing outline nor vanishes because the panel
/// disagrees with the selection about who is shown - and a translucent
/// fill never covers where no outline stands.
pub(crate) fn shown_regions(state: &State) -> Vec<Shown> {
    let mut out = Vec::new();
    for (name, entity) in model::named_entities(&state.world) {
        if state.hidden_paths.contains(&name) || crate::play_setup::elsewhere(state, &name)
            || !model::is_operation(&state.world, &entity)
            || !state.selection.is_selected(&state.world, &entity)
        {
            continue;
        }
        let Some(op) = model::operation_of(&state.world, &entity) else {
            continue;
        };
        // A per-frame display read: a sketch Z span may come from the frame memo.
        let ((region, fill_id), z, plane) = operation::display_heights(|| {
            (
                crate::frame_memo::region_with_id(&state.world, &name, &op),
                operation::region_z(&state.world, op.setup.as_deref(), Some(&op.src), &op.params),
                RegionPlane::of(state, &op),
            )
        });
        let runs = || tilted_frame(&op).is_none() && !crate::frame_memo::chains_of(&state.world, &name, &op).is_empty();
        if let (Some(z), Some(plane)) = (z, plane)
            && (region.is_some() || runs())
        {
            out.push((z, region, fill_id, plane));
        }
    }
    out
}

/// The levels of [`shown_regions`] that stand flat - one truth, read at
/// the height-plane gate. A tilted outline is not in the setup's plane,
/// so it never stands in for a flat rectangle.
pub(crate) fn shown_region_levels(state: &State) -> Vec<f64> {
    shown_regions(state).into_iter().filter(|s| s.3.is_none()).map(|s| s.0).collect()
}

#[cfg(test)]
#[path = "region_plane_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "region_plane_shot_tests.rs"]
mod shots;
