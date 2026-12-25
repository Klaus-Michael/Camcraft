//! #5502 plan B, the Contour pilot: the operation page is one column - a
//! header with a more-menu, a status band with one state word and one sub
//! line, six fold groups with a summary while folded, height rows with
//! their result in the work offset, and Generate, Apply, Close. Text,
//! role, enabled state and command asserts only; the positional asserts
//! are in `page_layout_contour.rs`.
//! Gate map: covers ui::egui_app::op_page (plan_b, band, groups, summary,
//! menu, actions), ui::egui_app::heights_row and ui::op_groups.
//! Provenance: our own tests; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::pane_fold::{H, make_stale, seeded};
use super::*;
use crate::egui_app::op_page;
use crate::egui_app::op_tabs::{SEC_GEO, SEC_HEIGHTS, SEC_LEADS};
use crate::operation_state::{OperationState, Word};

#[path = "contour_generation_lifecycle.rs"]
mod generation_lifecycle;
#[path = "contour_geo_summary.rs"]
mod geo_summary;

const KIND: camcraft_app::operation::OpType = camcraft_app::operation::OpType::Contour;

/// The seed with Contour1 on the Properties card.
pub(super) fn contour() -> H {
    let mut h = seeded();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    h
}

/// Fold every group and draw.
pub(super) fn fold_all(h: &mut H) {
    let st = &mut h.state_mut().state;
    let tab = st.op_tab;
    st.op_groups.fold_all(KIND, tab);
    h.run_steps(2);
}

fn open_only(h: &mut H, sec: usize) {
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(KIND, sec);
    st.op_tab = sec;
    h.run_steps(2);
}

/// The label texts of the Properties pane (for a failure message).
fn pane_labels(h: &H) -> Vec<String> {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties");
    pane.children_recursive()
        .filter(|n| n.accesskit_node().role() == Role::Label)
        .filter_map(|n| n.accesskit_node().value().map(|v| v.to_string()))
        .collect()
}

fn state_of(h: &H) -> OperationState {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("the seed's op");
    OperationState::of(w, &e)
}

fn band(h: &H) -> op_page::Band {
    let st = &h.state().state;
    let (_, tone, details) = op_page::status_text(st, "Contour1");
    op_page::band_of(st, "Contour1", &state_of(h), tone, details)
}

fn more_menu(h: &mut H) {
    h.get_by_label(op_page::MENU_NAME).click();
    h.run_steps(2);
}

#[test]
fn the_six_groups_have_titles_and_summaries() {
    let mut h = contour();
    fold_all(&mut h);
    let painted: Vec<String> = super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    for (sec, title) in op_page::GROUPS {
        let node = h.get_by_label(title);
        let want = op_page::group_summary(&h.state().state, sec);
        assert!(!want.is_empty(), "{title} has a summary");
        let desc = node.accesskit_node().description().map(|d| d.to_string()).unwrap_or_default();
        assert_eq!(desc, want, "{title}'s summary rides its node");
        assert!(painted.iter().any(|p| p == &title.to_uppercase()), "{title} is painted in capitals: {painted:?}");
        assert!(painted.iter().any(|p| want.starts_with(p.trim_end_matches('\u{2026}')) && !p.is_empty()), "{title}'s summary is painted: {painted:?}");
    }
}

#[test]
fn delete_is_in_the_more_menu_and_is_one_undo_step() {
    let mut h = contour();
    assert!(h.query_by_label("Delete operation").is_none(), "no Delete before the menu opens");
    let undo_before = h.state().state.history.done_len();
    more_menu(&mut h);
    h.get_by_label("Delete operation").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(model::find_by_name(&st.world, "Contour1").is_none(), "the operation is gone");
    assert_eq!(st.history.done_len(), undo_before + 1, "one undo step");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("undo restores the operation");
    assert!(model::has_toolpath(&st.world, &e), "and its path");
}

#[test]
fn clear_toolpath_and_rename_are_in_the_more_menu() {
    let mut h = contour();
    h.state_mut().state.pending.push_back(CommandKind::ClearToolpath("Contour1".into()));
    h.run_steps(3);
    more_menu(&mut h);
    let clear = h.get_by_label("Clear toolpath");
    assert!(clear.accesskit_node().is_disabled(), "nothing to clear on a never-generated operation");
    h.get_by_label("Rename").click();
    h.run_steps(2);
    let draft = h.state().state.rename_draft.clone();
    assert_eq!(draft.map(|(k, _)| k).as_deref(), Some("Contour1"), "Rename opens the inline editor");
    assert!(h.query_by_label("Apply name").is_some());
}

#[test]
fn a_deleted_operation_shows_no_state_word() {
    let mut h = contour();
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(1);
    // Keep the card on the gone operation for one frame.
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(2);
    if h.query_by_label("Operation: Contour1").is_some() {
        assert!(h.query_by_label(op_page::GONE).is_some(), "the band's place says the operation is gone");
        assert!(h.query_by_label("Never generated").is_none());
    }
}

#[test]
fn the_band_shows_one_state_word_and_one_sub_line() {
    let mut h = contour();
    // The seed: post refused.
    let b = band(&h);
    assert_eq!(b.state, Word::PostRefused);
    assert_eq!(b.word, "Post refused");
    assert!(b.sub.is_empty());
    assert!(h.query_by_label("Post refused").is_some(), "the word is on the card");
    assert!(h.query_by_label("See Issues").is_some(), "the link is on the card");
    for node in h.get_all_by_role(Role::Label) {
        let l = node.accesskit_node().value().map(|s| s.to_string()).unwrap_or_default();
        assert!(!l.starts_with("> ") && !l.starts_with("v "), "no arrow: {l}");
    }
    // Stale.
    make_stale(&mut h);
    let b = band(&h);
    assert_eq!(b.word, "Stale", "the band is the word alone (#6185)");
    assert!(b.sub.is_empty() && b.details.is_empty(), "no facts line, no details: {:?}", b.sub);
    assert!(h.query_by_label("Stale").is_some());
    assert!(h.query_by_label("Needs regenerate").is_none());
    // Never.
    h.state_mut().state.pending.push_back(CommandKind::ClearToolpath("Contour1".into()));
    h.run_steps(3);
    let b = band(&h);
    assert_eq!(b.word, "Never generated");
    assert_eq!(b.sub, "No toolpath yet. Generate computes it.");
    assert!(h.query_by_label("Never generated").is_some());
}

/// Whether `text` carries an estimate: "est " and a clock ("0:48").
fn est_in(text: &str) -> bool {
    text.match_indices("est ").any(|(i, _)| {
        let rest = &text[i + 4..];
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with(':')
    })
}

/// Whether the Browser row of the op carries an estimate on its tooltip:
/// since #5952 a state row shows its suffix texts there (`row_tip`).
fn row_tip_est(h: &H) -> bool {
    let (rows, leaves) = panes::browser_rows(&h.state().state);
    rows.iter().zip(&leaves).any(|(row, leaf)| row.label == "Contour1" && est_in(&crate::egui_app::browser_kit::row_tip(row, leaf)))
}

/// Whether a label of the Properties pane (the status band) carries an estimate.
fn band_est(h: &H) -> bool {
    h.get_by_role_and_label(Role::Pane, "Properties")
        .children_recursive()
        .filter_map(|n| n.accesskit_node().value().map(|v| v.to_string()))
        .any(|v| est_in(&v))
}

/// #6108: a generated op shows its estimated time on the status band
/// (after its state word) and on its Browser row's tooltip; a stale one shows no
/// time (not 0).
#[test]
fn the_band_and_browser_row_show_the_estimate_until_stale() {
    let mut h = contour();
    assert!(band_est(&h), "the band carries the estimate: {:?}", pane_labels(&h));
    assert!(row_tip_est(&h), "the Browser row's tooltip carries the estimate");
    make_stale(&mut h);
    assert!(!band_est(&h), "no time on a stale band: {:?}", pane_labels(&h));
    assert!(!row_tip_est(&h), "no time on a stale row");
}

#[test]
fn a_failed_generation_shows_failed_and_points_to_the_issues_card_when_all_groups_are_folded() {
    let mut h = contour();
    fold_all(&mut h);
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let reason = "Contour1: the test refuses it with a long reason ".repeat(4);
    let err = camcraft_app::commands::CommandError::Machining(reason.clone());
    assert!(tx.send(Err(err)).is_ok());
    h.run_steps(3);
    let b = band(&h);
    assert_eq!(b.word, "Failed");
    assert_eq!(b.tone, crate::egui_app::layout::Tone::Error);
    // #5887: the whole reason is in the Issues card; the band does not repeat it.
    assert!(b.sub.ends_with("moves from an earlier run, not current"), "{}", b.sub);
    assert!(crate::egui_app::issues_card::rows::collect(&h.state().state).iter().any(|r| r.cause.contains(reason.trim_end())), "the Issues row has the whole reason");
    assert!(h.query_by_label("Failed").is_some());
    assert!(h.query_by_label("See Issues").is_some());
    assert!(h.query_by_label(&b.sub).is_some(), "not elided: {}", b.sub);
}

#[test]
fn a_running_generation_keeps_the_cached_state_word() {
    let mut h = contour();
    make_stale(&mut h);
    let (_tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    let b = band(&h);
    let busy = b.busy.clone().unwrap_or_default();
    assert!(busy.starts_with("Generating"), "the busy word: {busy}");
    assert_eq!(b.word, "Stale", "the cached word stays");
    assert!(h.query_by_label(&busy).is_some());
    assert!(h.query_by_label("Stale").is_some());
}

/// #5962: while a generation runs, the cached word is said as the past of
/// the last run, never as a second state next to the busy word.
#[test]
fn a_generation_after_a_failed_run_says_last_run_failed() {
    let mut h = contour();
    let (tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    assert!(tx.send(Err(camcraft_app::commands::CommandError::Machining("refused".into()))).is_ok());
    h.run_steps(3);
    assert_eq!(band(&h).word, "Failed", "no run in work: the plain word");
    let (_tx2, rx2) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx2);
    h.run_steps(1);
    let b = band(&h);
    assert_eq!((b.word, b.busy.as_deref()), ("last run failed", Some("Generating")));
    assert!(h.query_by_label("last run failed").is_some() && h.query_by_label("Failed").is_none());
}

#[test]
fn a_generation_of_a_current_operation_says_was_up_to_date() {
    let mut h = contour();
    super::operation_state::generate_shallow(&mut h);
    h.run_steps(3);
    assert_eq!(band(&h).word, "Up to date");
    let (_tx, rx) = std::sync::mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    assert_eq!(band(&h).word, "was up to date");
}

#[test]
fn the_band_agrees_with_the_pills_the_row_and_the_issues_card() {
    let h = contour();
    let b = band(&h);
    let (line, tone, _) = op_page::status_text(&h.state().state, "Contour1");
    assert!(line.starts_with(b.word), "the legacy line and the band share the word: {line}");
    assert_eq!(tone, b.tone);
    let (rows, _) = panes::browser_rows(&h.state().state);
    let row = rows.iter().find(|r| r.label == "Contour1").expect("the op row");
    let st = row.state.as_ref().expect("an op row has its state column");
    let n = state_of(&h).warnings;
    assert!(st.hover.contains(&format!("{n} warnings")) || row.suffix.contains(&format!("{n} warnings")), "the row's count: {} {}", row.suffix, st.hover);
}

#[test]
fn folding_a_group_queues_no_command_and_survives_a_resync() {
    let mut h = contour();
    let undo_before = h.state().state.history.done_len();
    h.get_by_label("Passes").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Passes").click();
    h.run_steps(2);
    assert!(h.state().state.op_groups.is_open(KIND, crate::egui_app::op_tabs::SEC_PASSES), "a click opens the group");
    h.get_by_label("Geometry").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Geometry").click();
    h.run_steps(2);
    assert!(!h.state().state.op_groups.is_open(KIND, SEC_GEO), "a click folds it");
    let st = &mut h.state_mut().state;
    assert!(st.pending.is_empty());
    assert_eq!(st.history.done_len(), undo_before, "no history entry");
    st.sync_ops_ui();
    h.run_steps(2);
    assert!(!h.state().state.op_groups.is_open(KIND, SEC_GEO), "the fold survives a resync");
}

#[test]
fn a_folded_group_draws_none_of_its_rows_and_an_open_one_each_row_once() {
    let table: [(usize, &[&str]); 6] = [
        (crate::egui_app::op_tabs::SEC_FEEDS, &["Feed", "Plunge feed"]),
        (SEC_GEO, &["Side", "Climb milling", "Source"]),
        (SEC_HEIGHTS, &["Clearance", "Retract", "Top", "Bottom", "Stepdown"]),
        (crate::egui_app::op_tabs::SEC_PASSES, &["Stock to leave", "Tab count", "Tab width", "Tab height"]),
        (SEC_LEADS, &["Lead in/out"]),
        (crate::egui_app::op_tabs::SEC_ACCURACY, &["Tolerance", "Compensation"]),
    ];
    let mut h = contour();
    for (sec, rows) in table {
        open_only(&mut h, sec);
        for row in rows {
            // A row's controls are named by its label (a height row has two).
            let n = h.query_all_by_label(row).count();
            assert!(n >= 1, "{row} is drawn in section {sec}: {:?}", pane_labels(&h));
        }
        for (other, rows) in table {
            if other == sec {
                continue;
            }
            for row in rows {
                let n = h.query_all_by_label(row).count();
                assert_eq!(n, 0, "{row} (section {other}) is not drawn while only {sec} is open");
            }
        }
    }
}

#[test]
fn setting_the_section_opens_its_group_and_gates_the_picks() {
    let mut h = contour();
    h.state_mut().state.op_tab = SEC_LEADS;
    h.run_steps(2);
    assert!(h.state().state.op_groups.is_open(KIND, SEC_LEADS), "op_tab reveals its group");
    open_only(&mut h, SEC_HEIGHTS);
    let st = &h.state().state;
    assert!(!crate::start_exit_pick::collecting(st), "no start/exit pick while Leads is folded");
    assert!(crate::interact::op_pick_locked(st), "viewport picks lock while Geometry is folded");
    open_only(&mut h, SEC_GEO);
    assert!(!crate::interact::op_pick_locked(&h.state().state));
}

#[test]
fn each_height_row_shows_its_result_in_the_work_offset() {
    let mut h = contour();
    open_only(&mut h, SEC_HEIGHTS);
    let results: Vec<String> = h
        .get_all_by_role(Role::Label)
        .filter_map(|n| n.accesskit_node().value().map(|s| s.to_string()))
        .filter(|l| l.starts_with("= Z ") || l.starts_with("world Z ") || l.starts_with("unresolved: "))
        .collect();
    assert_eq!(results.len(), 4, "one result line per height: {results:?}");
    let word = camcraft_app::setup::wcs_name(&h.state().state.world, None);
    for r in &results {
        if r.starts_with("= Z ") {
            assert!(r.ends_with(&format!(" in {word}")), "a claim names its work offset: {r}");
        }
    }
    let summary = op_page::group_summary(&h.state().state, SEC_HEIGHTS);
    assert!(summary.starts_with("Clearance "), "{summary}");
}

#[test]
fn the_action_band_has_generate_apply_close_and_apply_says_why_it_is_dark() {
    let h = contour();
    assert!(h.query_by_label("Generate").is_some());
    assert!(h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").query_by_label("Close").is_some());
    let apply = h.get_by_label("Apply");
    assert!(apply.accesskit_node().is_disabled(), "nothing edited");
    assert!(h.query_by_label("Clear toolpath").is_none(), "Clear left the band");
    assert!(h.query_by_label("Delete operation").is_none(), "Delete left the band");
}

/// The first header stays in view on first show (revealing Geometry does
/// not scroll the group above it away), and a click on it opens it.
#[test]
fn a_click_on_the_first_group_header_opens_it() {
    let mut h = shell_harness();
    h.run();
    h.get_by_label("Tool and cutting data").click();
    h.run();
    let st = &h.state().state;
    assert!(st.op_groups.is_open(KIND, crate::egui_app::op_tabs::SEC_FEEDS), "{:?}", pane_labels(&h));
    assert!(h.query_by_role_and_label(Role::SpinButton, "Plunge feed").is_some(), "{:?}", pane_labels(&h));
}

// #6441: the heights key's cached-path label.
#[path = "stale_path_label.rs"]
mod stale_path_label;
