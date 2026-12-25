//! #3196: the Stock page's "Face to size" group adds a Face on the stock
//! from numbers through one undoable `FaceToSize`; with "Set the stock to
//! this box" ticked the same undo step takes the box back too.
//! Provenance: our own page law.

use super::*;

use crate::egui_app::stock_face_to_size::{APPLY, GROUP, SET_STOCK};
use camcraft_app::commands::FaceToSizeSpec;
use camcraft_app::operation::SrcRef;

fn stock_page() -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    harness
}

fn face_src(st: &State, name: &str) -> Option<SrcRef> {
    let e = camcraft_app::model::find_by_name(&st.world, name)?;
    camcraft_app::model::operation_of(&st.world, &e).map(|o| o.src)
}

#[test]
fn the_stock_page_adds_a_face_to_size_as_one_undo_step() {
    let mut h = stock_page();
    for label in [GROUP, APPLY, SET_STOCK, "Top Z", "Final Z", "Depth per pass", "Stepover", "Climb cut"] {
        assert!(h.query_all_by_label(label).next().is_some(), "the group shows {label}");
    }
    let before = h.state().state.history.done_len();
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    assert_eq!(face_src(st, "Face to size"), Some(SrcRef::Stock), "a Face on the stock: {}", st.status);
    assert_eq!(st.history.done_len(), before + 1, "one history step");
    assert!(st.history.undo(&st.world), "one undo step");
    assert_eq!(face_src(st, "Face to size"), None, "the undo takes the Face back");
}

/// #8203: the button writes the depth per pass, the stepover, the feed and
/// the plunge feed of its draft into their own fields of the new Face.
/// The draft's four values differ, so two of them that change places on
/// the way (`FaceToSizeSpec::new` takes them by position) turn this red.
#[test]
fn add_face_to_size_writes_the_drafts_passes_and_feeds_into_their_own_fields() {
    let mut h = stock_page();
    h.get_by_label(APPLY).scroll_to_me();
    h.run();
    h.get_by_label(APPLY).click();
    h.run_steps(3);
    let st = &h.state().state;
    let e = camcraft_app::model::find_by_name(&st.world, "Face to size").expect("the Face is made");
    let op = camcraft_app::model::operation_of(&st.world, &e).expect("an operation");
    let tool = camcraft_app::model::find_by_name(&st.world, &op.tool)
        .and_then(|t| camcraft_app::model::tool_of(&st.world, &t))
        .expect("the Face's tool");
    // The draft: 0.5 mm per pass, 70 % of the tool as the stepover, and
    // the feeds 1200 and 300 mm/min.
    let stepover_draft = (tool.diameter * 0.7 * 100.0).round() / 100.0;
    let OpParams::Face { stepdown, stepover, feed, plunge_feed, .. } = op.params else {
        panic!("a Face: {:?}", op.params);
    };
    let drafted = [0.5, stepover_draft, 1200.0, 300.0];
    for (i, a) in drafted.iter().enumerate() {
        assert!(drafted[i + 1..].iter().all(|b| (a - b).abs() > 1e-9), "the four draft values differ: {drafted:?}");
    }
    assert_eq!(stepdown, Some(0.5), "the depth per pass");
    assert_eq!(stepover, stepover_draft, "the stepover");
    assert_eq!(feed, 1200.0, "the cutting feed");
    assert_eq!(plunge_feed, 300.0, "the plunge feed");
}

#[test]
fn face_to_size_with_a_ticked_box_sets_the_stock_in_the_same_undo_step() {
    let mut h = stock_page();
    let st = &mut h.state_mut().state;
    let held = camcraft_app::model::stock_world_aabb(&st.world);
    let tool = camcraft_app::model::named_entities(&st.world)
        .into_iter()
        .find(|(_, e)| camcraft_app::model::is_tool(&st.world, e))
        .map(|(n, _)| n)
        .expect("the seed has a tool");
    st.pending.push_back(CommandKind::FaceToSize(FaceToSizeSpec::new(
        Some("FTS".into()),
        tool,
        Some([90.0, 70.0, 30.0]),
        40.0,
        39.0,
        0.5,
        1.0,
        true,
        1000.0,
        200.0,
    )));
    st.drain_actions();
    let b = camcraft_app::model::stock_world_aabb(&st.world).expect("stock");
    assert!((b.max.z - 40.0).abs() < 1e-9 && (b.max.x - b.min.x - 90.0).abs() < 1e-9, "the box, top at Z40: {b:?} {}", st.status);
    assert_eq!(face_src(st, "FTS"), Some(SrcRef::Stock));
    assert!(st.history.undo(&st.world));
    assert_eq!(face_src(st, "FTS"), None);
    assert_eq!(camcraft_app::model::stock_world_aabb(&st.world), held, "the same undo puts the old stock back");
}

#[test]
fn a_refused_face_to_size_names_the_number_and_adds_nothing() {
    let mut h = stock_page();
    let st = &mut h.state_mut().state;
    let before = st.history.done_len();
    st.pending.push_back(CommandKind::FaceToSize(FaceToSizeSpec::new(
        None,
        String::new(),
        Some([90.0, 70.0, 30.0]),
        0.0,
        0.0,
        0.5,
        1.0,
        true,
        1000.0,
        200.0,
    )));
    st.drain_actions();
    assert!(st.status.contains("below the top Z"), "{}", st.status);
    assert_eq!(st.history.done_len(), before, "nothing entered the history");
}
