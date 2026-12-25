//! #2832: the Heights tabs of Face (staged), Trace, Engrave and
//! Trochoidal Slot carry the "Equal depth steps" row of #2012 beside
//! their Stepdown. The box is off on a new operation and a click sets the
//! draft's flag; an unstaged Face has no ladder and no row, and unstaging
//! clears the flag. Provenance: our own page law; asserted structurally
//! (label, role, toggled state, the draft; no pixels).

use super::*;
use camcraft_app::operation::{Height, KindInfo, OpType};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

const ROW: &str = "Equal depth steps";

fn kind(ty: OpType) -> usize {
    KindInfo::ALL.iter().position(|k| k.ty == ty).unwrap_or(usize::MAX)
}

/// The Heights tab of the draft retyped to `ty`, drawn. `stage` turns a
/// Face's staging on first (Top Z 5, stepdown 2).
fn heights_of(ty: OpType, stage: bool) -> Harness<'static, ShellUi> {
    let mut harness = shell_harness();
    let cur = harness.state().state.op_ui.params.clone();
    let mut next = crate::operations::retype(&cur, kind(ty));
    // A new Face is staged (#7910): state both cases, never the default.
    if let OpParams::Face { top_z, stepdown, .. } = &mut next {
        *top_z = stage.then_some(Height::fixed(5.0));
        *stepdown = stage.then_some(2.0);
    }
    harness.state_mut().state.op_ui.params = next;
    let heights = super::super::op_tabs::SECTIONS.iter().position(|s| *s == "Heights");
    harness.state_mut().state.op_tab = heights.unwrap_or(0);
    harness.run();
    harness
}

fn rows(h: &Harness<'static, ShellUi>) -> usize {
    h.query_all_by(|n| n.role() == Role::CheckBox && n.label().as_deref() == Some(ROW)).count()
}

fn draft(h: &Harness<'static, ShellUi>) -> bool {
    h.state().state.op_ui.params.equal_steps()
}

/// One row, off; a click on the box sets the draft's flag and the box
/// shows it.
fn the_row_sets_the_draft(ty: OpType) {
    let mut harness = heights_of(ty, true);
    assert_eq!(harness.state().state.op_ui.params.kind(), ty, "the draft is the kind under test");
    assert_eq!(rows(&harness), 1, "{ty:?}: one Equal depth steps row on Heights");
    assert!(!draft(&harness), "{ty:?}: a new operation has the remainder ladder");
    let node = harness.get_by_role_and_label(Role::CheckBox, ROW);
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::False), "{ty:?}: the box starts off");
    harness.get_by_role_and_label(Role::CheckBox, ROW).scroll_to_me();
    harness.run();
    harness.get_by_role_and_label(Role::CheckBox, ROW).click();
    harness.run();
    assert!(draft(&harness), "{ty:?}: the click sets the draft's flag");
    let node = harness.get_by_role_and_label(Role::CheckBox, ROW);
    assert_eq!(node.accesskit_node().toggled(), Some(Toggled::True), "{ty:?}: the box shows the draft");
}

#[test]
fn the_staged_face_heights_tab_has_the_equal_steps_row() {
    the_row_sets_the_draft(OpType::Face);
}

#[test]
fn the_trace_heights_tab_has_the_equal_steps_row() {
    the_row_sets_the_draft(OpType::Trace);
}

#[test]
fn the_engrave_heights_tab_has_the_equal_steps_row() {
    the_row_sets_the_draft(OpType::Engrave);
}

#[test]
fn the_trochoidal_slot_heights_tab_has_the_equal_steps_row() {
    the_row_sets_the_draft(OpType::TrochoidalSlot);
}

/// A Face that cuts one level has no ladder: no row. Unstaging a Face
/// whose flag is on clears the flag with the Top Z and the stepdown.
#[test]
fn an_unstaged_face_has_no_row_and_unstaging_clears_the_flag() {
    let harness = heights_of(OpType::Face, false);
    assert_eq!(rows(&harness), 0, "one level, no ladder mode to choose");

    let mut harness = heights_of(OpType::Face, true);
    if let OpParams::Face { picks, .. } = &mut harness.state_mut().state.op_ui.params {
        picks.equal_steps = true;
    }
    harness.run();
    assert!(draft(&harness));
    harness.get_by_role_and_label(Role::CheckBox, "Stage down to Cut Z").scroll_to_me();
    harness.run();
    harness.get_by_role_and_label(Role::CheckBox, "Stage down to Cut Z").click();
    harness.run();
    let OpParams::Face { top_z, stepdown, picks, .. } = &harness.state().state.op_ui.params else {
        panic!("the draft is not a Face");
    };
    assert!(top_z.is_none() && stepdown.is_none(), "the click unstaged the Face");
    assert!(!picks.equal_steps, "unstaging clears the ladder mode");
    assert_eq!(rows(&harness), 0);
}
