//! The move-type key card (#5505): it lists only the move kinds of the
//! shown paths, each row wears its path ink, it never stands with the
//! heights key, and it sits top-left clear of the cube and the pill.
//! Provenance: our own tests over our own layout; no vendor material.
//! Gate map: covers ui::egui_app::move_key.

use super::*;
use crate::egui_app::heights_key as hk;
use crate::egui_app::{viewport_hud, viewport_bar};
use crate::path_overlay::tests::{select, state_with_large_path};
use camcraft_app::cl::Move;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::schema::Toolpath;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3 { x, y, z }
}

/// `state_with_large_path` with Face1's path set to exactly `kinds`.
fn state_with_kinds(kinds: &[MoveKind]) -> State {
    let state = state_with_large_path();
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let tp = model::toolpath_of(&state.world, &e).expect("path");
    let mut path = tp.path.clone();
    path.moves = kinds
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let x = i as f64 * 5.0;
            Move::new(*k, p(x, 0.0, -1.0), p(x + 5.0, 0.0, -1.0), (*k != MoveKind::Rapid).then_some(500.0))
        })
        .collect();
    e.entity_view(&state.world).set(Toolpath::new(path, Vec::new()));
    state
}

fn kinds(state: &State) -> Vec<MoveKind> {
    rows(state).iter().map(|r| r.kind).collect()
}

#[test]
fn the_key_lists_only_the_move_kinds_of_the_shown_paths() {
    let mut state = state_with_kinds(&[MoveKind::Rapid, MoveKind::Feed]);
    assert!(kinds(&state).is_empty(), "no path shows: no key");
    select(&mut state, Some("Face1"));
    assert_eq!(kinds(&state), [MoveKind::Feed, MoveKind::Rapid], "no plunge in the path: no plunge row");
    let names: Vec<_> = rows(&state).iter().map(|r| r.name).collect();
    assert_eq!(names, ["Feed", "Rapid"]);
    let mut state = state_with_kinds(&[MoveKind::Rapid, MoveKind::Plunge, MoveKind::Feed]);
    select(&mut state, Some("Face1"));
    assert_eq!(kinds(&state), [MoveKind::Feed, MoveKind::Plunge, MoveKind::Rapid], "key order, not path order");
    state.hidden_paths.push("Face1".into());
    assert!(kinds(&state).is_empty(), "a hidden path shows no key");
    state.hidden_paths.clear();
    select(&mut state, None);
    assert!(kinds(&state).is_empty(), "an unselected path shows no key ...");
    state.show_all_paths = true;
    assert_eq!(kinds(&state).len(), 3, "... but shows it under Show all toolpaths");
}

#[test]
fn each_row_has_the_colour_of_its_move_kind() {
    let mut state = state_with_kinds(&[MoveKind::Feed, MoveKind::Plunge, MoveKind::Rapid]);
    select(&mut state, Some("Face1"));
    let pal = crate::egui_app::colorvision::palette_of(&state.session_prefs);
    let rows = rows(&state);
    assert_eq!(rows.len(), 3);
    for r in &rows {
        let ink = match r.kind {
            MoveKind::Feed => pal.feed,
            MoveKind::Plunge => pal.plunge,
            MoveKind::Rapid => pal.rapid,
        };
        assert_eq!(r.rgb, ink, "{} wears the palette's path token", r.name);
        assert_eq!(r.rgb, crate::path_lines::move_colour(pal, r.kind, false, 1.0), "the swatch is the path ink");
    }
    // The drawn lines carry the same ink, move by move.
    let lines = crate::path_overlay::toolpath_lines(&state);
    for r in &rows {
        assert!(lines.iter().any(|v| crate::viewport::ink_of(v) == r.rgb), "a drawn line has the {} ink", r.name);
    }
}

#[test]
fn the_heights_key_and_the_move_key_never_overlap() {
    let mut state = state_with_kinds(&[MoveKind::Feed, MoveKind::Rapid]);
    select(&mut state, Some("Face1"));
    state.show_all_paths = true;
    assert!(!kinds(&state).is_empty(), "paths show and no Heights group is open: the move key stands");
    assert!(hk::rows(&state).is_empty(), "and the heights key does not");
    // The Heights group opens with the operation: its name and its draft.
    state.op_ui.name = "Face1".into();
    assert!(
        !crate::interact::height_planes(&state).is_empty(),
        "Face1 open: its height planes stand (the test must not pass vacuously)"
    );
    assert!(!hk::rows(&state).is_empty(), "the heights key stands");
    assert!(kinds(&state).is_empty(), "the heights key wins while the Heights group is open");
}

#[test]
fn the_card_sits_top_left_and_clears_the_cube_and_the_pill() {
    let names = [egui::vec2(40.0, 13.0); 3];
    for (w, h) in [(1366.0_f32, 768.0_f32), (1024.0, 640.0), (viewport_hud::min_width(), 260.0)] {
        let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
        let cube = viewport_hud::Hud::new(pane).map(|hud| hud.compass);
        let pill = viewport_bar::bar_rect(pane);
        let Some(card) = card_rect(pane, pane.top() + TOP_INSET, egui::vec2(80.0, 13.0), &names, cube, pill) else {
            assert!(h < 300.0, "a {w} x {h} pane has room for three rows");
            continue;
        };
        assert_eq!(card.min, egui::pos2(INSET, TOP_INSET), "top-left, at the revD distance");
        assert!(cube.is_none_or(|c| !card.intersects(c)), "the card {card:?} meets the cube");
        assert!(!card.intersects(pill), "the card {card:?} meets the Display pill");
        assert!(pane.contains(card.max), "the card stays in the pane");
    }
}

/// #8007: Rotary Flow has no height plane, only cylinders; the heights key
/// still stands, so the move key still yields.
#[test]
fn the_move_key_yields_to_the_rows_of_a_cylinder() {
    use crate::radial_view_fixture::{Bar, generate, open, params};
    use camcraft_app::operation::OpType;
    let mut state = open(Bar { axis: 0, at: [0.0; 3] }, true, 1.0, params(OpType::RotaryFlow));
    generate(&mut state);
    state.show_all_paths = true;
    assert!(crate::interact::height_planes(&state).is_empty(), "no plane stands");
    assert!(!hk::rows(&state).is_empty() && rows(&state).is_empty(), "the heights key has the place");
    state.op_ui.name.clear();
    assert!(!rows(&state).is_empty(), "with no operation open the paths' key draws");
}

/// #8695: the sample of a rapid is a dashed line, the sample of a feed and a plunge is whole, as in
/// the view: the shapes of each row's sample, in the colour of the row.
#[test]
fn the_sample_of_a_rapid_is_dashed_and_the_others_are_whole() {
    let rgb = [0.2, 0.4, 0.6];
    let count = |kind| {
        let shapes = swatch(&Row { kind, name: "k", rgb }, egui::pos2(0.0, 0.0));
        assert!(shapes.iter().all(|s| matches!(s, egui::Shape::LineSegment { stroke, .. } if stroke.color == hk::rgb8(rgb))), "{kind:?}: segments in the row's ink");
        shapes.len()
    };
    assert!(count(MoveKind::Rapid) >= 3, "a rapid sample is dashes");
    assert_eq!((count(MoveKind::Feed), count(MoveKind::Plunge)), (1, 1), "a feed and a plunge are one whole line each");
}
