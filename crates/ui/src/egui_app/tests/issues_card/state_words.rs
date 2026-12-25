//! #6185: a state shows as one word, and its reason is only in the Issues
//! card. The Stale band keeps no reason; every reason that the band lost is
//! a row of the card; the pill's hover tooltip says the card's text, and
//! AccessKit and the keyboard reach the same text.
//! Gate map: covers ui::egui_app::op_page (band), ui::egui_app::issues_card
//! (rows) and ui::egui_app::workspace (issues_tip).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use egui_kittest::kittest::{NodeT, Queryable};

use super::super::pane_fold::seeded;
use super::*;

// #6387 slice 2: one message for each edit state of a stale row.
mod edit_words;
// #6387 slice 3: the check-to-rerun message.
mod rerun_words;
// #7910: a Face that cuts only air is a row of the card.
mod face_air;
use crate::egui_app::op_page;
use crate::egui_app::workspace::issues_tip;
use crate::operation_state::{OperationState, Word};

const STALE_FALLBACK: &str = "inputs moved since generation";

/// The stale Contour1 of the seed: the reason as the card words it, the
/// band's sub line and the page's status line.
fn stale_case() -> (H, String, String, String) {
    let mut h = seeded();
    make_stale(&mut h);
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
    let why = camcraft_app::operation::stale_reason(&st.world, &e).unwrap_or_else(|| "its inputs changed".to_owned());
    let os = OperationState::of(&st.world, &e);
    assert_eq!(os.word, Word::Stale);
    let (line, tone, details) = op_page::status_text(st, "Contour1");
    let sub = op_page::band_of(st, "Contour1", &os, tone, details).sub;
    (h, why, sub, line)
}

/// The band and the status line say that the path is stale and how much is
/// cached, not why. The card says why, once.
#[test]
fn the_stale_band_shows_no_reason_and_the_card_shows_it() {
    let (h, why, sub, line) = stale_case();
    for text in [&sub, &line] {
        assert!(!text.contains(&why), "no stale reason on the page: {text}");
        assert!(!text.contains(STALE_FALLBACK), "no stale reason on the page: {text}");
    }
    assert_eq!(line, "Stale", "the word alone stays");
    assert!(sub.is_empty(), "the band has no facts line: {sub}");
    let row = rows_of(&h).into_iter().find(|r| r.level == Level::Stale).expect("a stale row");
    assert!(row.cause.contains(&why), "the card keeps the reason: {}", row.cause);
    assert!(row.cause.contains("moves cached, not current"), "the card keeps the facts: {}", row.cause);
}

/// The pill's tooltip has the card's text, line for line, on hover.
#[test]
fn the_pill_hover_shows_the_card_text() {
    let mut h = seeded();
    h.ctx.all_styles_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
    make_stale(&mut h);
    let rows = rows_of(&h);
    assert!(rows.iter().any(|r| r.level == Level::Stale), "a stale row");
    let pill = pill::issues_pill(&h).expect("the Issues pill");
    h.hover_at(egui::pos2(0.0, 0.0));
    h.run_steps(3);
    assert!(h.query_by_label_contains(&rows[0].cause).is_none(), "no tooltip away from the pill");
    h.hover_at(pill.center());
    h.run_steps(4);
    for r in &rows {
        assert!(h.query_by_label_contains(&r.cause).is_some(), "the tooltip says: {}", r.cause);
    }
}

/// AccessKit and the keyboard: the pill's node carries the same text as its
/// description, and focus shows the tooltip.
#[test]
fn the_pill_description_and_focus_carry_the_card_text() {
    let mut h = seeded();
    make_stale(&mut h);
    let tip = issues_tip::text(&rows_of(&h));
    assert!(!tip.is_empty());
    let node = h.get_by_label(issues_tip::NAME);
    assert_eq!(node.accesskit_node().description().as_deref(), Some(tip.as_str()), "the same text, as the description");
    node.focus();
    h.run_steps(4);
    let first = rows_of(&h)[0].cause.clone();
    assert!(h.query_by_label_contains(&first).is_some(), "focus shows the tooltip");
}

/// The band is the word alone, so the warning lines and the struck-fixture
/// lines that it used to hold are in the card's Stale row.
#[test]
fn the_stale_card_row_keeps_the_warning_lines_of_the_band() {
    let (h, _why, _sub, _line) = stale_case();
    let lines = crate::egui_app::op_page::status_text(&h.state().state, "Contour1").2;
    assert!(!lines.is_empty(), "the seed's stale path has warning lines");
    let row = rows_of(&h).into_iter().find(|r| r.level == Level::Stale).expect("a stale row");
    for l in &lines {
        assert!(row.cause.contains(l.as_str()), "the card keeps: {l}");
    }
}

/// The pill tooltip stops at 8 lines and says how many more there are.
#[test]
fn the_pill_tooltip_is_capped_in_lines() {
    let many = (0..20).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
    let cut = issues_tip::capped(&many);
    assert_eq!(cut.lines().count(), 9, "8 lines and the rest note: {cut}");
    assert!(cut.ends_with("and 12 more"), "{cut}");
    let few = "a\nb";
    assert_eq!(issues_tip::capped(few), few);
}

/// A frame with no edit builds no Stale lines (the #2201 per-frame rule);
/// an edit builds them once.
#[test]
fn the_stale_lines_are_built_once_per_change() {
    let (mut h, ..) = stale_case();
    let _ = rows_of(&h);
    let built = h.state().state.checks_cache.stale_lines.built();
    assert!(built >= 1, "the first collect builds them");
    for _ in 0..10 {
        let _ = rows_of(&h);
    }
    assert_eq!(h.state().state.checks_cache.stale_lines.built(), built, "10 frames with no edit build nothing");
    h.state_mut().state.doc_version += 1;
    let _ = rows_of(&h);
    assert_eq!(h.state().state.checks_cache.stale_lines.built(), built + 1, "an edit builds them once");
    let _ = rows_of(&h);
    assert_eq!(h.state().state.checks_cache.stale_lines.built(), built + 1);
}

/// The cache holds only the Stale operations: an operation that stops being
/// Stale (regenerated or cleared), or goes, leaves no entry (no leak).
#[test]
fn the_stale_lines_cache_keeps_only_the_live_stale_operations() {
    let (mut h, ..) = stale_case();
    let _ = rows_of(&h);
    let c = &h.state().state.checks_cache.stale_lines;
    assert_eq!(c.len(), 1, "the one stale op");
    // Two more names, as if two more operations had been stale, then gone.
    {
        let st = &h.state().state;
        let (w, m) = (st.doc_version, 1);
        for n in ["Gone1", "Gone2"] {
            let _ = crate::egui_app::issues_card::stale_lines::lines_of(st, n, None, w as usize, m);
        }
    }
    assert_eq!(h.state().state.checks_cache.stale_lines.len(), 3);
    let _ = rows_of(&h);
    assert_eq!(h.state().state.checks_cache.stale_lines.len(), 1, "the two that are not stale are dropped");
    h.state_mut().state.pending.push_back(CommandKind::ClearToolpath("Contour1".into()));
    h.run_steps(3);
    let _ = rows_of(&h);
    assert_eq!(h.state().state.checks_cache.stale_lines.len(), 0, "a cleared operation leaves no entry");
}

/// A change of only the warning count, or only the move count, builds the
/// lines again; the same key does not.
#[test]
fn the_stale_lines_key_has_the_warning_and_move_counts() {
    let (h, ..) = stale_case();
    let st = &h.state().state;
    let f = crate::egui_app::issues_card::stale_lines::lines_of;
    let _ = f(st, "Keyed", None, 5, 7);
    let n = st.checks_cache.stale_lines.built();
    let _ = f(st, "Keyed", None, 5, 7);
    assert_eq!(st.checks_cache.stale_lines.built(), n, "same key");
    let _ = f(st, "Keyed", None, 6, 7);
    assert_eq!(st.checks_cache.stale_lines.built(), n + 1, "only the warning count moved");
    let _ = f(st, "Keyed", None, 6, 8);
    assert_eq!(st.checks_cache.stale_lines.built(), n + 2, "only the move count moved");
}
