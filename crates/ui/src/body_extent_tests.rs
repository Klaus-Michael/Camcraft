//! #5933 pins of the body bounds cache: the triad length and the floor
//! equal the triangle walk they replaced; a still or orbit frame walks no
//! triangle; a new mesh or a new pose walks once.
//! Gate map: ui::body_extent, ui::interact (gizmo_len), ui::floor.
//! Provenance: our own frame-cost tests over our own display cache.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::schema::Location;

use super::{BodyExtents, Bounds};
use crate::state::State;

fn walks(state: &State) -> u64 {
    state.frame_cache.extents.walks()
}

/// A tall block, posed off the origin.
fn block_state() -> State {
    let mut state = State::new();
    state.history.execute(&state.world, ImportModel::from_mesh("block", cube(Point3::new(-5.0, -2.0, -7.0), Point3::new(15.0, 8.0, 33.0))));
    let e = model::find_by_name(&state.world, "block").expect("block");
    let half = std::f64::consts::FRAC_1_SQRT_2;
    e.entity_view(&state.world).set(Location { pos: Point3::new(3.0, -4.0, 2.5), rot: [half, 0.0, 0.0, half] });
    state
}

/// The triad length before #5933: `model::solid_world_aabb` walked.
fn walked_gizmo_len(state: &State) -> f64 {
    let extent = model::solid_world_aabb(&state.world)
        .map(|b| (b.max.x - b.min.x).max(b.max.y - b.min.y).max(b.max.z - b.min.z))
        .unwrap_or(0.0);
    (extent * 0.15).max(8.0)
}

#[test]
fn the_cached_bounds_equal_the_walk() {
    let state = block_state();
    let len = crate::interact::gizmo_len(&state);
    assert_eq!(len.to_bits(), walked_gizmo_len(&state).to_bits(), "the triad length is the walk's");
    let e = model::find_by_name(&state.world, "block").expect("block");
    let tris = model::facets_of(&state.world, &e).expect("facets");
    let loc = model::transform_of(&state.world, &e).expect("pose");
    let b = state.frame_cache.extents.bounds(&tris, &loc);
    let aabb = model::solid_world_aabb(&state.world).expect("bounds");
    assert_eq!(b.min, [aabb.min.x, aabb.min.y, aabb.min.z]);
    assert_eq!(b.max, [aabb.max.x, aabb.max.y, aabb.max.z]);
    // The floor stands on the lowest point of the posed block.
    assert_eq!(crate::floor::floor_z(&state).to_bits(), aabb.min.z.to_bits(), "the floor is the walk's");
}

#[test]
fn still_and_orbit_frames_walk_no_triangle() {
    let mut state = block_state();
    let _ = (crate::interact::gizmo_len(&state), crate::floor::floor_z(&state));
    let after_first = walks(&state);
    assert!(after_first >= 1, "the first frame walks the block");
    for _ in 0..5 {
        state.cam.orbit(4.0, 1.0);
        let _ = (crate::interact::gizmo_len(&state), crate::floor::floor_z(&state));
        let _ = crate::egui_app::world::collect(&state);
    }
    assert_eq!(walks(&state), after_first, "an orbit frame walks no triangle");
}

#[test]
fn a_new_pose_or_mesh_walks_once() {
    let mut state = block_state();
    let _ = crate::interact::gizmo_len(&state);
    let w0 = walks(&state);
    let e = model::find_by_name(&state.world, "block").expect("block");
    e.entity_view(&state.world).set(Location { pos: Point3::new(0.0, 0.0, 9.0), ..Location::default() });
    let moved = crate::interact::gizmo_len(&state);
    let _ = crate::interact::gizmo_len(&state);
    assert_eq!(walks(&state), w0 + 1, "a new pose walks once");
    assert_eq!(moved.to_bits(), walked_gizmo_len(&state).to_bits());
    state.history.execute(&state.world, ImportModel::from_mesh("big", cube(Point3::ZERO, Point3::new(400.0, 10.0, 10.0))));
    let grown = crate::interact::gizmo_len(&state);
    let _ = crate::interact::gizmo_len(&state);
    assert_eq!(walks(&state), w0 + 2, "a new model walks once");
    assert_eq!(grown.to_bits(), walked_gizmo_len(&state).to_bits(), "and the triad grows with it");
}

#[test]
fn a_released_mesh_never_hits() {
    let cache = BodyExtents::default();
    let small = cube(Point3::ZERO, Point3::new(1.0, 1.0, 1.0)).facets;
    let loc = Location::default();
    let a = cache.bounds(&small, &loc);
    drop(small);
    let big = cube(Point3::ZERO, Point3::new(9.0, 9.0, 9.0)).facets;
    let b = cache.bounds(&big, &loc);
    assert_ne!(a, b, "a new mesh is walked, whatever its address");
    assert_eq!(b.max, [9.0, 9.0, 9.0]);
    assert_eq!(cache.walks(), 2);
    assert_eq!(Bounds::empty().union(b), b);
}

/// More bodies than any fixed cap: each frame reads every body in order.
#[test]
fn a_hundred_bodies_walk_once_each_and_an_orbit_frame_walks_none() {
    let cache = BodyExtents::default();
    let loc = Location::default();
    let meshes: Vec<_> = (0..100).map(|i| cube(Point3::ZERO, Point3::new(1.0 + f64::from(i), 1.0, 1.0)).facets).collect();
    for m in &meshes {
        let _ = cache.bounds(m, &loc);
    }
    assert_eq!(cache.walks(), 100, "the first frame walks each body once");
    for _ in 0..3 {
        for m in &meshes {
            let _ = cache.bounds(m, &loc);
        }
    }
    assert_eq!(cache.walks(), 100, "later frames rebuild nothing");
    // A moved body replaces its own entry and leaves the others.
    let moved = Location { pos: Point3::new(1.0, 2.0, 3.0), ..Location::default() };
    let _ = cache.bounds(&meshes[0], &moved);
    let _ = cache.bounds(&meshes[0], &moved);
    for m in &meshes[1..] {
        let _ = cache.bounds(m, &loc);
    }
    assert_eq!(cache.walks(), 101, "one pose change walks one body once");
}

/// The grid reads the active setup's pose. The triad reads the stored one.
/// Both poses belong to the same live mesh on a turned part.
#[test]
fn alternating_document_and_setup_poses_reuse_both_bounds() {
    let cache = BodyExtents::default();
    let tris = cube(Point3::ZERO, Point3::new(1.0, 3.0, 9.0)).facets;
    let stored = Location::default();
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let turned = Location { pos: Point3::new(3.0, 4.0, 5.0), rot: [half, 0.0, 0.0, half] };
    let moved = Location { pos: Point3::new(3.0, 4.0, 7.0), ..turned };
    for (pose, walks) in [(stored, 1), (turned, 2), (stored, 2), (turned, 2), (moved, 3), (moved, 3)] {
        let expected = Bounds::of(&tris, &pose);
        let got = cache.bounds(&tris, &pose);
        assert!(got.any);
        assert_eq!((got.min, got.max), (expected.min, expected.max));
        assert_eq!(cache.walks(), walks, "{pose:?}");
    }
}
