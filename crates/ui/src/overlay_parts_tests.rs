//! #2653 pins: the overlay parts are the flat list they replace - the
//! same vertices in the same order, the same truncation, and the same
//! scene digest, so an upload is neither missed nor added.
//! Provenance: our own tests over our own display path.

use std::sync::Arc;

use super::{Overlay, furniture_lines};
use crate::egui_app::world::{self, Scene};
use crate::interact::{self, MAX_OVERLAY_VERTICES};
use crate::path_overlay::tests::{fresh, select, state_with_large_path};
use crate::state::State;

/// The flat overlay as it was collected before the parts: every producer
/// copied onto the grid in order, then cut at the budget. The paths are
/// built fresh, off the cache.
fn flat_overlay(state: &State, paths: &[[f32; 6]]) -> Vec<[f32; 6]> {
    let mut out = interact::ground_grid_lines(state);
    out.extend(furniture_lines(state));
    out.extend_from_slice(paths);
    out.extend(interact::region_lines(state));
    out.extend(interact::height_plane_lines(state));
    out.extend(crate::sketch_overlay::sketch_lines(state));
    out.extend(crate::radial_view::drawn(state).lines.iter().copied());
    out.extend(crate::work_envelope::overlay_lines(state));
    out.extend(crate::machine_view::overlay_lines(state));
    out.extend(interact::selection_feature_lines(state).iter().copied());
    out.truncate(MAX_OVERLAY_VERTICES & !1);
    out
}

/// The scene digest as it was computed over a flat overlay.
fn flat_digest(scene: &Scene, overlay: &[[f32; 6]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for p in &scene.parts {
        eat(u64::from(p.selected) | (u64::from(p.stock) << 1) | (u64::from(p.fill) << 2));
        eat(p.verts.len() as u64);
        p.verts.iter().flatten().for_each(|f| eat(u64::from(f.to_bits())));
        eat(p.classes.len() as u64);
        p.classes.iter().for_each(|f| eat(u64::from(f.to_bits())));
    }
    scene.shade.digest(&mut eat);
    eat(!0);
    eat(overlay.len() as u64);
    overlay.iter().flatten().for_each(|f| eat(u64::from(f.to_bits())));
    // #2261: the arrows and the marks upload with the overlay.
    for list in [scene.arrows.flat(), scene.marks.flat()] {
        eat(list.len() as u64);
        list.iter().flatten().for_each(|f| eat(u64::from(f.to_bits())));
    }
    h
}

/// The scenes compared: a selected path, the same with the anchor
/// crosses, and no path at all.
fn scenes(mut check: impl FnMut(&str, &State, &[[f32; 6]])) {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let paths = fresh(&state);
    assert!(!paths.is_empty(), "the selected path draws");
    check("selected", &state, &paths);
    state.wcs_ui.pick_anchor = true;
    check("anchors", &state, &paths);
    state.wcs_ui.pick_anchor = false;
    select(&mut state, None);
    check("no path", &state, &[]);
}

#[test]
fn the_parts_digest_is_the_flat_digest() {
    let mut seen = Vec::new();
    scenes(|what, state, paths| {
        let scene = world::collect(state);
        let flat = flat_overlay(state, paths);
        assert_eq!(scene.digest(), flat_digest(&scene, &flat), "{what}: the upload gate reads one value");
        assert_eq!(world::collect(state).digest(), scene.digest(), "{what}: a still frame uploads nothing");
        seen.push(scene.digest());
    });
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 3, "each changed overlay is a new digest");
}

#[test]
fn the_parts_draw_in_the_flat_order() {
    scenes(|what, state, paths| {
        let scene = world::collect(state);
        let flat = flat_overlay(state, paths);
        assert_eq!(scene.overlay.len(), flat.len(), "{what}");
        assert!(scene.overlay.flat() == flat, "{what}: the same vertices in the same order");
    });
}

#[test]
fn the_cap_truncates_on_whole_lines() {
    let over = vec![[0.0f32; 6]; MAX_OVERLAY_VERTICES + 3];
    let mut lines = Overlay::default();
    lines.own(over);
    let out = lines.capped();
    assert_eq!(out.len(), MAX_OVERLAY_VERTICES & !1);
    assert_eq!(out.len() % 2, 0, "never half a line");
}

#[test]
fn the_cap_cuts_the_parts_where_it_cut_the_flat_list() {
    let shared = Arc::new(vec![[1.0f32; 6]; MAX_OVERLAY_VERTICES - 10]);
    let slice: Arc<[[f32; 6]]> = vec![[3.0f32; 6]; 100].into();
    let mut lines = Overlay::default();
    lines.own(vec![[2.0; 6]; 6]);
    lines.share(&shared, shared.len());
    lines.share_slice(Arc::clone(&slice));
    lines.own(vec![[4.0; 6]; 8]);
    let mut flat = lines.flat();
    assert_eq!(flat.len(), MAX_OVERLAY_VERTICES + 104);
    flat.truncate(MAX_OVERLAY_VERTICES & !1);
    let out = lines.capped();
    assert_eq!(out.len(), flat.len());
    assert!(out.flat() == flat, "the head of the flat list");
    assert_eq!((shared.len(), slice.len()), (MAX_OVERLAY_VERTICES - 10, 100), "the caches' lines are not cut");
}

#[test]
fn the_refusal_marks_count_the_lines_drawn_before_them() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath};
    use camcraft_app::geometry::Point3;
    let feed = |x: f64| Move::new(MoveKind::Feed, Point3::new(x, 0.0, 0.0), Point3::new(x + 3.0, 0.0, 0.0), Some(500.0));
    let moves = (0..4).map(|k| feed(f64::from(k) * 5.0)).collect();
    let ghost = camcraft_app::machining2d::Ghost::of(&Toolpath { moves, ..Toolpath::default() }).expect("a finite ghost");
    let pal = &crate::egui_app::colorvision::Semantic::OFF;
    for room in [0, 4, 6, 12, 1000] {
        let used = MAX_OVERLAY_VERTICES - room;
        let (mut flat, mut marks) = (vec![[0.0f32; 6]; used], Vec::new());
        let whole = crate::refusal_ghost::ghost_lines(&mut flat, 0, &ghost, pal, 0.6);
        assert_eq!(crate::refusal_ghost::ghost_lines(&mut marks, used, &ghost, pal, 0.6), whole, "room {room}");
        assert!(flat[used..] == marks[..], "room {room}: the same dashes");
        let (mut flat, mut marks) = (vec![[0.0f32; 6]; used], Vec::new());
        let drawn = crate::path_lines::refusal_mark(&mut flat, 0, [1.0, 2.0, 3.0], pal, 0.6);
        assert_eq!(crate::path_lines::refusal_mark(&mut marks, used, [1.0, 2.0, 3.0], pal, 0.6), drawn, "room {room}");
        assert!(flat[used..] == marks[..], "room {room}: the same cross");
    }
}
