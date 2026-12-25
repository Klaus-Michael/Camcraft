//! #2201 counter pins: a still frame with a path shown, selected or
//! previewed builds no path lines and measures no chevron arm; a change
//! of the path, its warnings, the dim, the palette or the arm builds
//! exactly once. The cached lines equal a fresh build.
//! Provenance: our own frame-cost tests over our own path display.

use camcraft_app::commands::color_vision::color_vision_set;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::{ColorVision, Toolpath};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::toolpath_lines;
use crate::state::{CommandKind, State};

/// More moves than the 8000-move Offset path of the issue, in layers.
const MOVES: usize = 8200;

/// A Face path, repeated layer by layer past [`MOVES`], on "Face1".
pub(crate) fn state_with_large_path() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let em = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog entry");
    state.history.execute(&state.world, AddTool::new(&state.world, "EM-0400-2FL", em).expect("tool"));
    state.history.execute(
        &state.world,
        CreateOperation::new(
            &state.world,
            "Face1",
            "EM-0400-2FL",
            SrcRef::Stock,
            OpParams::Face {
                floor_stock: 0.0,
                holes: Default::default(),
                tilt: None,
                blend_turns: false, blend_radius: None,
                stepover: 3.0,
                clearance_z: Height::fixed(25.0),
                cut_z: Height::fixed(19.5),
                top_z: None,
                stepdown: None,
                feed: 1200.0,
                plunge_feed: 300.0,
                climb: true,
                picks: Default::default(),
            },
        )
        .expect("operation"),
    );
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face1").expect("generate"));
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let tp = model::toolpath_of(&state.world, &e).expect("generated path");
    assert!(!tp.path.moves.is_empty(), "the face path has moves");
    let mut path = tp.path.clone();
    let layer = path.moves.clone();
    while path.moves.len() < MOVES {
        path.moves.extend_from_slice(&layer);
    }
    e.entity_view(&state.world).set(Toolpath::new(path, tp.warnings.clone()));
    state
}

pub(crate) fn select(state: &mut State, name: Option<&str>) {
    state.pending.push_back(CommandKind::Select(name.map(str::to_owned)));
    state.drain_actions();
}

fn builds(state: &State) -> (u64, u64) {
    (state.frame_cache.paths.line_builds(), state.frame_cache.paths.arm_builds())
}

/// The selected path's lines, built fresh with no cache.
pub(crate) fn fresh(state: &State) -> Vec<[f32; 6]> {
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let tp = model::toolpath_of(&state.world, &e).expect("path");
    let arm = state.frame_cache.paths.arm(&state.world);
    let pal = crate::egui_app::colorvision::palette_of(&state.session_prefs);
    let mut d = crate::path_lines::PathDraw::default();
    crate::path_lines::cache_lines(&mut d, &tp, pal, 1.0, arm);
    d.lines
}

/// #2261: the arrows are built with the lines and read from the same
/// entry: still frames rebuild neither.
#[test]
fn the_arrows_are_cached_with_the_lines() {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let first = super::toolpath_overlay(&state).arrows.flat();
    assert!(!first.is_empty(), "the selected path shows its direction");
    let after_first = builds(&state);
    for _ in 0..10 {
        assert!(super::toolpath_overlay(&state).arrows.flat() == first, "a still frame draws the same arrows");
    }
    assert_eq!(builds(&state), after_first, "ten still frames build no arrow");
}

/// #2261 review finding 2: when the vertex budget cuts a path's lines,
/// its arrows stop with the last feed that draws, and its warning marks
/// do not draw.
#[test]
fn a_cut_path_draws_only_the_arrows_of_its_drawn_feeds() {
    use super::{Built, PathOverlay, draw_path};
    use std::sync::Arc;
    // Four line pairs, three arrows on the feeds of lines 1, 3 and 4,
    // then one mark: 8 + 6 + 2 vertices.
    let v = |k: f32| [k, 0.0, 0.0, 0.0, 0.0, 0.0];
    let verts: Vec<[f32; 6]> = (0..16).map(|k| v(k as f32)).collect();
    let built = Built { verts: Arc::new(verts), lines: 8, arrows: 6, arrow_at: Arc::from([2u32, 6, 8]), whole: true };
    let mut out = PathOverlay::default();
    assert!(draw_path(&mut out, &built, &built.verts), "the whole path fits an empty frame");
    assert_eq!((out.lines.len(), out.arrows.len(), out.marks.len()), (8, 6, 2));
    // A frame with room for six line vertices only: the third line pair
    // and the fourth are cut, and so are their arrows and the mark.
    let mut out = PathOverlay::default();
    out.lines.own(vec![v(-1.0); crate::interact::MAX_OVERLAY_VERTICES - 6]);
    assert!(!draw_path(&mut out, &built, &built.verts), "the budget is spent");
    assert_eq!(out.lines.len(), crate::interact::MAX_OVERLAY_VERTICES, "six of the eight line vertices draw");
    assert!(out.arrows.flat() == built.verts[8..12], "the arrows of lines 1 and 3 only");
    assert!(out.marks.is_empty(), "a cut path draws no mark");
}

#[test]
fn a_still_selected_path_builds_its_lines_once() {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let first = toolpath_lines(&state);
    assert!(!first.is_empty(), "the selected path draws");
    let after_first = builds(&state);
    for _ in 0..10 {
        assert_eq!(toolpath_lines(&state), first, "a still frame draws the same lines");
    }
    assert_eq!(builds(&state), after_first, "ten still frames build no line and measure no arm");
    assert_eq!(first, fresh(&state), "the cached lines are the fresh build");
}

#[test]
fn a_still_shown_path_builds_nothing() {
    let mut state = state_with_large_path();
    select(&mut state, None);
    state.show_all_paths = true;
    let first = toolpath_lines(&state);
    assert!(!first.is_empty(), "show all draws the unselected path");
    let after_first = builds(&state);
    for _ in 0..10 {
        let _ = toolpath_lines(&state);
    }
    assert_eq!(builds(&state), after_first, "still frames under show all build nothing");
}

#[test]
fn each_changed_input_builds_exactly_once() {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let _ = toolpath_lines(&state);
    let (lines0, arms0) = builds(&state);

    // A new path: one line build, then still again.
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let tp = model::toolpath_of(&state.world, &e).expect("path");
    let mut path = tp.path.clone();
    path.moves.truncate(path.moves.len() / 2);
    e.entity_view(&state.world).set(Toolpath::new(path, tp.warnings.clone()));
    let _ = toolpath_lines(&state);
    let _ = toolpath_lines(&state);
    assert_eq!(builds(&state), (lines0 + 1, arms0), "a new path builds its lines once");
    assert_eq!(toolpath_lines(&state), fresh(&state), "and the new lines are the fresh build");

    // The selection moves away under show all: the dim changes.
    state.show_all_paths = true;
    select(&mut state, None);
    let _ = toolpath_lines(&state);
    let _ = toolpath_lines(&state);
    assert_eq!(builds(&state), (lines0 + 2, arms0), "a new dim builds once");

    // Another colour-vision palette.
    color_vision_set(&mut state.session_prefs, ColorVision::Tritan);
    let _ = toolpath_lines(&state);
    let _ = toolpath_lines(&state);
    assert_eq!(builds(&state), (lines0 + 3, arms0), "a new palette builds once");

    // A large model lands: the chevron arm is measured again, and the
    // lines that wear it are built again, once each.
    state.history.execute(&state.world, ImportModel::from_mesh("block", cube(Point3::ZERO, Point3::new(400.0, 400.0, 400.0))));
    let _ = toolpath_lines(&state);
    let _ = toolpath_lines(&state);
    assert_eq!(builds(&state), (lines0 + 4, arms0 + 1), "a new extent measures the arm once");
}

#[test]
fn a_hidden_or_deleted_path_frees_its_lines() {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let _ = toolpath_lines(&state);
    assert_eq!(state.frame_cache.paths.entries(), 1, "the drawn path holds one entry");
    state.hidden_paths.push("Face1".to_owned());
    assert!(toolpath_lines(&state).is_empty(), "a hidden path does not draw");
    assert_eq!(state.frame_cache.paths.entries(), 0, "a hidden path frees its lines");
}

/// #2653: the spans of a still scene with the large path, selected and
/// shown. Counts are asserted; the times print (`--nocapture`, release).
#[test]
fn a_still_large_path_scene_names_its_costs() {
    const N: u32 = 200;
    for (what, shown) in [("selected", false), ("shown, not selected", true)] {
        let mut state = state_with_large_path();
        state.show_all_paths = shown;
        select(&mut state, (!shown).then_some("Face1"));
        let first = crate::egui_app::world::collect(&state);
        let e = model::find_by_name(&state.world, "Face1").expect("op");
        let moves = model::toolpath_of(&state.world, &e).expect("path").path.moves.len();
        let ((), mut costs) = crate::frame_cost::record(|| {
            for _ in 0..N {
                let scene = crate::frame_cost::time("scene/collect", || crate::egui_app::world::collect(&state));
                crate::frame_cost::time("scene/digest", || std::hint::black_box(scene.digest()));
                crate::frame_cost::time("scene/drop", || drop(scene));
            }
        });
        println!("== {what}: {moves} moves, {} overlay vertices", first.overlay.len());
        costs.sort_by_key(|c| std::cmp::Reverse(c.total));
        for c in &costs {
            println!("   {:<34} {:>8.4} ms", c.name, c.total.as_secs_f64() * 1000.0 / f64::from(N));
        }
        for name in ["scene/collect", "scene/overlay", "scene/overlay.toolpaths"] {
            assert_eq!(costs.iter().find(|c| c.name == name).map(|c| c.count), Some(N), "{what}: {name}");
        }
    }
}

/// #2653: a still frame copies no path line. Each held scene holds the
/// cached allocation itself, so its strong count rises with each scene.
/// #2261 review finding 1: the arrows (and the marks) are parts of the
/// same allocation, so a scene shares it once for each list it draws.
#[test]
fn a_still_scene_shares_the_cached_path_lines() {
    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    drop(crate::egui_app::world::collect(&state));
    let built = super::lock(&state.frame_cache.paths).lines.first().map(|e| e.built.clone()).expect("a cached path");
    assert!(built.arrows > 0, "the path has direction arrows");
    let lists = 2 + usize::from(built.marks() > 0);
    let cached = built.verts;
    let unshared = std::sync::Arc::strong_count(&cached);
    let first = crate::egui_app::world::collect(&state);
    assert!(!first.arrows.is_empty(), "the scene draws the arrows");
    let second = crate::egui_app::world::collect(&state);
    assert_eq!(std::sync::Arc::strong_count(&cached), unshared + 2 * lists, "both scenes share the cached list, arrows too");
    drop((first, second));
    assert_eq!(std::sync::Arc::strong_count(&cached), unshared, "a dropped scene lets go of them");
}

#[test]
fn replacing_a_warning_changes_the_mark_and_the_path_colour_once() {
    use camcraft_app::verify::Warning;

    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("op");
    let path = model::toolpath_of(w, &e).expect("path").path;
    let put = |at| {
        e.entity_view(w).set(Toolpath::new(path.clone(), vec![Warning::Gouge { at }]));
    };
    put(1);
    let before = super::toolpath_overlay(&state);
    let (lines, arms) = builds(&state);
    // Neither the signature of the moves nor the warning count changes.
    put(3);
    let after = super::toolpath_overlay(&state);
    assert_ne!(before.lines.flat(), after.lines.flat());
    assert_ne!(before.marks.flat(), after.marks.flat());
    assert_eq!(after.lines.flat(), fresh(&state));
    assert_eq!(toolpath_lines(&state), after.lines.flat());
    assert_eq!(builds(&state), (lines + 1, arms));
}

#[test]
fn the_move_key_follows_a_new_move_kind_at_the_same_length() {
    use camcraft_app::cl::{Move, MoveKind};
    use super::shown_move_kinds;

    let mut state = state_with_large_path();
    select(&mut state, Some("Face1"));
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("op");
    let mut path = model::toolpath_of(w, &e).expect("path").path;
    path.moves = vec![Move::new(MoveKind::Feed, Point3::ZERO, Point3::new(0.0, 0.0, -5.0), Some(100.0))];
    e.entity_view(w).set(Toolpath::new(path.clone(), vec![]));
    let _ = super::toolpath_overlay(&state);
    assert_eq!(shown_move_kinds(&state), [MoveKind::Feed]);
    path.moves[0].kind = MoveKind::Plunge;
    e.entity_view(w).set(Toolpath::new(path, vec![]));
    // The key must be right even before the next scene replaces the Feed lines.
    assert_eq!(shown_move_kinds(&state), [MoveKind::Plunge]);
    let _ = super::toolpath_overlay(&state);
    let (kinds, costs) = crate::frame_cost::record(|| shown_move_kinds(&state));
    assert_eq!(kinds, [MoveKind::Plunge]);
    assert!(!costs.iter().any(|c| c.name == "view/move_kinds.build"), "a still key walked the moves");
}
