//! #6443: the real path of the field rows - the search field, a typed
//! query and Enter - on the whole shell. A pick opens the section, focuses
//! the row and leaves the draft equal to the stored operation (Apply stays
//! dark).
//! Provenance: our own tests over our own egui shell; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable};

use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{KindInfo, OpParams, OpType};

use crate::egui_app::dialog_tests::{opened, pocket};
use crate::egui_app::layout::field_find;
use crate::egui_app::op_tabs::{SEC_HEIGHTS, SEC_PASSES};
use crate::egui_app::test_harness::Harness;
use crate::egui_app::tests::{ShellUi, frame};

type H = Harness<'static, ShellUi>;

/// The standard test window.
const STANDARD: egui::Vec2 = egui::Vec2::new(1366.0, 768.0);

/// The shell with an operation open on Passes; its draft is retyped to `ty`.
fn shell(ty: OpType) -> H {
    shell_at(ty, STANDARD)
}

/// [`shell`] in a window of `size`.
fn shell_at(ty: OpType, size: egui::Vec2) -> H {
    let mut state = opened(pocket(Entry3D::Plunge));
    if ty != OpType::Pocket {
        // The open operation is a Pocket; retyping a Pocket to a Pocket would reseed the draft.
        let k = KindInfo::ALL.iter().position(|k| k.ty == ty).expect("the kind");
        state.op_ui.params = crate::operations::retype(&state.op_ui.params, k);
        // The Face here cuts one level, so its page draws no Stepdown field
        // (a new Face is staged, #7910).
        if let OpParams::Face { stepdown, .. } = &mut state.op_ui.params {
            *stepdown = None;
        }
    }
    state.op_tab = SEC_PASSES;
    let mut sh = ShellUi::blank();
    sh.state = state;
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

/// Type `text` into the command search and press Enter on its first row.
fn search_enter(h: &mut H, text: &str) {
    let view = &mut h.state_mut().state.ribbon_view;
    view.open_search();
    view.search = text.to_owned();
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
}

fn focused(h: &H) -> Option<(Role, String)> {
    let out = std::cell::RefCell::new(None);
    let _ = h
        .query_all_by(|n| {
            if n.is_focused() {
                *out.borrow_mut() = Some((n.role(), n.value().unwrap_or_default()));
            }
            false
        })
        .count();
    out.into_inner()
}

fn draft(h: &H) -> String {
    format!("{:?}", h.state().state.op_ui.params)
}

#[test]
fn enter_on_stepdown_opens_heights_focuses_it_and_changes_nothing() {
    let mut h = shell(OpType::Pocket);
    let before = draft(&h);
    search_enter(&mut h, "Stepdown");
    let st = &h.state().state;
    assert_eq!(st.op_tab, SEC_HEIGHTS);
    assert_eq!(focused(&h), Some((Role::SpinButton, "1.0".to_owned())), "the Stepdown field has the focus");
    assert_eq!(draft(&h), before, "the draft is as it was");
    let live = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("the op");
    assert_eq!(format!("{:?}", live.params), draft(&h), "the draft equals the stored operation");
    // Apply reads "a numeric field has the focus" as a pending edit (op_page
    // actions: `numeric::editing`), so it lights while Stepdown has the
    // focus and goes dark again when the focus leaves. The draft is the
    // stored operation all the time (asserted above).
    let (pending_empty, tab) = (st.pending.is_empty(), st.op_tab);
    assert!(pending_empty && tab == SEC_HEIGHTS);
    let apply_dark = |h: &H| h.get_by_role_and_label(Role::Button, "Apply").accesskit_node().is_disabled();
    assert!(!apply_dark(&h), "Apply lights while the focused field may hold an edit");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(apply_dark(&h), "Apply is dark again once the focus leaves");
    assert_eq!(draft(&h), before, "and the draft is still as it was");
    assert!(h.state().state.pending.is_empty(), "a pick queues no command");
    assert_eq!(field_find::open_requests(&h.ctx), 0, "the request is used up");
}

#[test]
fn enter_on_a_face_opens_heights_and_shows_the_staged_depths_choice() {
    let mut h = shell(OpType::Face);
    let before = draft(&h);
    search_enter(&mut h, "Stepdown");
    assert_eq!(h.state().state.op_tab, SEC_HEIGHTS);
    assert!(h.query_by_label_contains("Stage down to Cut Z").is_some(), "the staged-depths choice shows");
    assert_eq!(draft(&h), before);
    // #7202: the request waits for its field up to the frame limit, then
    // ends with a status line.
    h.run_steps(usize::try_from(field_find::FRAME_LIMIT).unwrap_or(usize::MAX) + 2);
    assert_eq!(field_find::open_requests(&h.ctx), 0, "an unused request is dropped");
    let status = h.state().state.status.to_string();
    assert_eq!(status, "Field search: Stepdown did not take the focus", "the end is named");
}

#[test]
fn a_search_whose_page_is_left_says_nothing_on_a_later_page() {
    // #7202 (review): a Face draws no Stepdown field here, so the request
    // stays open; the user leaves the page before it ends.
    let mut h = shell(OpType::Face);
    search_enter(&mut h, "Stepdown");
    assert_eq!(field_find::open_requests(&h.ctx), 1, "the request waits for its field");
    let page = h.state().state.ui_target.clone();
    h.state_mut().state.ui_target = crate::state::UiTarget::Stock;
    h.run_steps(usize::try_from(field_find::FRAME_LIMIT).unwrap_or(usize::MAX) + 2);
    h.state_mut().state.ui_target = page;
    let status = h.state().state.status.to_string();
    h.run_steps(3);
    assert_eq!(field_find::open_requests(&h.ctx), 0, "the abandoned request is dropped");
    assert_eq!(h.state().state.status.to_string(), status, "and the page says nothing of it");
}

/// Break-through sits low on Heights: at these sizes the row starts out
/// of view and must scroll in before its control can take the focus.
fn break_through_takes_the_focus(ty: OpType, size: egui::Vec2) {
    let mut h = shell_at(ty, size);
    let before = draft(&h);
    search_enter(&mut h, "break-through");
    assert_eq!(h.state().state.op_tab, SEC_HEIGHTS, "{ty:?} at {size:?}");
    assert!(focused(&h).is_some_and(|(r, _)| matches!(r, Role::CheckBox | Role::SpinButton)), "{ty:?} at {size:?}: the control has the focus");
    assert_eq!(draft(&h), before, "{ty:?} at {size:?}: the draft is as it was");
    assert_eq!(field_find::open_requests(&h.ctx), 0, "{ty:?} at {size:?}: the request ended on the focus");
}

#[test]
fn break_through_on_a_drill_takes_the_focus_at_1280_by_720() {
    // #7202: the pin. Before the fix the request was used up in the frame
    // the row was first drawn, out of view, and the focus never came.
    break_through_takes_the_focus(OpType::Drill, egui::Vec2::new(1280.0, 720.0));
    break_through_takes_the_focus(OpType::Drill, STANDARD);
}

#[test]
fn enter_on_break_through_works_on_drill_bore_and_thread() {
    for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let mut h = shell(ty);
        let before = draft(&h);
        search_enter(&mut h, "break-through");
        assert_eq!(h.state().state.op_tab, SEC_HEIGHTS, "{ty:?}");
        assert!(h.query_all_by_label_contains("Break-through").next().is_some(), "{ty:?}: the row shows");
        assert!(focused(&h).is_some_and(|(r, _)| matches!(r, Role::CheckBox | Role::SpinButton)), "{ty:?}: the control has the focus");
        assert_eq!(draft(&h), before, "{ty:?}: the draft is as it was");
    }
}
