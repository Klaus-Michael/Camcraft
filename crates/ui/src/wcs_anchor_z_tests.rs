//! #7665 pinning tests: a compass cell's placement follows a later change
//! of the Z level (one undoable step), and an origin placed any other way
//! stays put while the page says a cell click applies the level.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::model;

use crate::interact;
use crate::state::{CommandKind, State};
use crate::wcs_anchor_z::{follow_z, live_cell, place_cell, z_level_note};

const SW: usize = 6;

fn with_stock() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 30.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    state.sync_setup_ui();
    state
}

fn origin(state: &State) -> [f64; 3] {
    let e = model::find_by_name(&state.world, "G54").expect("the placed WCS");
    let loc = model::transform_of(&state.world, &e).expect("its location");
    [loc.pos.x, loc.pos.y, loc.pos.z]
}

fn cell(state: &State, k: usize) -> [f64; 3] {
    interact::anchor_points(state)[k].0
}

fn settle(state: &mut State) {
    state.drain_actions();
    state.sync_setup_ui();
}

/// The issue's steps: Middle, click SW, then Top: the origin goes to the
/// top SW corner at once, and one undo takes it back to mid-height.
#[test]
fn a_placed_cell_follows_a_new_z_level_in_one_undo_step() {
    let mut st = with_stock();
    st.wcs_ui.anchor_z = 1;
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    assert_eq!(origin(&st), mid);
    assert_eq!(live_cell(&st), Some(SW));

    st.wcs_ui.anchor_z = 2;
    let top = cell(&st, SW);
    assert!(top[2] > mid[2], "top is above mid-height: {top:?} {mid:?}");
    assert!(follow_z(&mut st), "the SW cell placed the origin, so it follows");
    settle(&mut st);
    assert_eq!(origin(&st), top, "the origin moved to the top level: {}", st.status);
    assert_eq!([st.wcs_ui.x, st.wcs_ui.y, st.wcs_ui.z], top, "the fields follow");
    assert!(z_level_note(&mut st, false).is_none(), "the level shown is the level in use");

    assert!(st.history.undo(&st.world), "one undo step");
    st.sync_setup_ui();
    assert_eq!(origin(&st), mid, "undo returns to mid-height");
}

/// An origin that no cell placed (typed values) does not move on a level
/// change, and the page says that a cell click applies the level.
#[test]
fn a_typed_origin_stays_and_the_page_says_to_click_a_cell() {
    let mut st = with_stock();
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.pending.push_back(CommandKind::SetWcs { pos: [1.0, 2.0, 3.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    settle(&mut st);
    assert_eq!(live_cell(&st), None, "the typed origin is not the cell's");

    st.wcs_ui.anchor_z = 2;
    let note = z_level_note(&mut st, true);
    settle(&mut st);
    assert_eq!(origin(&st), [1.0, 2.0, 3.0], "the typed origin stays");
    assert!(note.is_some_and(|n| n.contains("click a cell")), "{note:?}");
}

/// A cell on the stock box does not follow when the page anchors on the
/// other source, and nothing is noted before any origin is placed.
#[test]
fn another_source_or_no_origin_does_not_follow() {
    let mut st = with_stock();
    assert!(z_level_note(&mut st, true).is_none(), "no origin placed: no note");
    assert!(st.pending.is_empty(), "and nothing queued");
    let mid = cell(&st, SW);
    place_cell(&mut st, SW, mid);
    settle(&mut st);
    st.wcs_ui.anchor_source = 1;
    st.wcs_ui.anchor_z = 2;
    assert!(!follow_z(&mut st), "a different source is not the cell's");
    settle(&mut st);
    assert_eq!(origin(&st), mid);
}
