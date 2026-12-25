//! The world-space vertices of one drawn body (#2201): its facets through
//! the pose that the viewport shows (the active setup's alignment, a handle
//! drag's slide, a ring drag's turn), read from the per-`State` vertex
//! cache. Moved out of `world.rs` unchanged when the shade caches (#2834)
//! began to read the facets and the pose of a body too.
//! Provenance: our own code, from `world.rs`.

use camcraft_app::geometry::{Point3, transform_point};
use camcraft_app::model;

use crate::interact::ftoz;
use crate::shade_cache::ModelSrc;
use crate::state::State;

/// The facets, the shown pose and the cached world vertices of a body
/// (#2834: the shade caches key on the first two).
pub(super) fn model_src(state: &State, entity: &flecs_ecs::prelude::Entity, by: [f64; 3]) -> Option<ModelSrc> {
    let tris = model::facets_of(&state.world, entity)?;
    // #326: the part where the active setup holds it.
    let mut loc = camcraft_app::setup_align::view_pose(&state.world, entity).unwrap_or_default();
    loc.pos = Point3::new(loc.pos.x + by[0], loc.pos.y + by[1], loc.pos.z + by[2]);
    // #2047: a ring drag's preview turns the shown pose about the centre.
    if state.body_turn.is_some()
        && let Some(turn) = model::name_of(&state.world, entity).and_then(|n| crate::turn_drag::preview_turn(state, &n))
    {
        loc = camcraft_app::setup_align::compose(turn, loc);
    }
    // #4565: the Model page's alignment draft previews its solved pose.
    if state.model_align.is_some()
        && let Some(pose) = model::name_of(&state.world, entity).and_then(|n| crate::model_align_pick::preview_pose(state, &n))
    {
        loc = pose;
    }
    // #2201: keyed by the facet allocation and the shown pose, so an idle
    // frame transforms nothing again.
    let pose = crate::frame_cache::pose_bits(&loc);
    let cached = state.frame_cache.world_verts_cached(&tris, pose, || {
        let mut verts = Vec::with_capacity(tris.len() * 3);
        for t in tris.iter() {
            for p in [t.a, t.b, t.c] {
                let p = transform_point(p, loc.pos, loc.rot);
                verts.push([ftoz(p.x), ftoz(p.y), ftoz(p.z)]);
            }
        }
        verts
    });
    // #4266: the body's work-turn bits (`NO_TURN` until the scene sets
    // them - fixed steel and no-playhead frames keep them).
    Some(ModelSrc { facets: tris, pose, view: crate::work_turn::NO_TURN, verts: cached })
}

/// Keep the current picture while the new model is indexed. A click
/// still takes the exact live pick path, never a delayed hover.
pub(super) fn hover_ready(ctx: &egui::Context, state: &mut State) -> bool {
    let indexing = state.frame_cache.preparing_picks.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let indexing = indexing || state.frame_cache.hold_picks;
    if indexing {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        state.hover = None;
        state.hover_mesh = None;
        state.frame_cache.preparing_since.get_or_insert_with(camcraft_app::clock::Instant::now);
    } else {
        state.frame_cache.preparing_since = None;
    }
    !indexing
}
