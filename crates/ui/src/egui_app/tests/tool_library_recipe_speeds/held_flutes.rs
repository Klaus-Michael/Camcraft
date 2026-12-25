//! #6137: a flute count edit keeps the held value on every row, on both
//! tabs. The row maths (lead row, plain rows, one refusal puts the count
//! back for all rows) runs on a bare egui frame; the window tests drive
//! the real combos, Apply (one undo step), Cancel and Suggest, and count
//! the row snapshots built over idle frames (none).
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own tests over the draft and the AccessKit tree; no
//! HSMWorks material involved.

use super::super::tool_library_editor::{H, click_window_button, draft, library_window, open_in_window, tool};
use super::super::tool_library_recipes::pick_from_menu;
use super::super::*;
use super::{brass, open};
use crate::egui_app::tool_library_dialog::recipes_actions::SUGGEST;
use crate::egui_app::tool_library_dialog::recipes_held::{self as held, Held, NOTICE_BUILDS, Notice, ROW_BUILDS, flutes_after};
use crate::egui_app::tool_library_dialog::recipes_tab::TAB;
use crate::state::ToolUi;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{ToolMaterial, WorkMaterial};
use camcraft_app::units::Unit;
use egui::accesskit::Role;

fn in_ui<R>(f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let ctx = egui::Context::default();
    let mut f = Some(f);
    let mut out = None;
    let mut full = ctx.run_ui(egui::RawInput::default(), |ui| {
        if let Some(f) = f.take() {
            out = Some(f(ui));
        }
    });
    full.textures_delta.clear();
    match out {
        Some(r) => r,
        None => panic!("the frame ran"),
    }
}

/// A draft: the first (rpm, feed) is the default row, the others are
/// plain material rows.
fn draft_of(rows: &[(f64, f64)], z: Option<u32>) -> ToolUi {
    let (rpm, feed) = rows.first().copied().unwrap_or_default();
    let cutting = rows.iter().skip(1).zip(WorkMaterial::ALL).map(|(r, m)| CuttingRow::plain(Some(m), r.0, r.1)).collect();
    ToolUi { flutes: z, rpm, feed, cutting, ..ToolUi::default() }
}

/// The draft after the flute count moved to `z`, and the line shown.
fn edit(choice: Held, mut t: ToolUi, z: Option<u32>) -> (ToolUi, String) {
    let z0 = t.flutes;
    t.flutes = z;
    in_ui(move |ui| {
        held::set_held(ui, choice);
        flutes_after(ui, &mut t, z0, Unit::Millimeters, camcraft_app::cutting_limits::Limits::default());
        let said = ui.data(|d| d.get_temp::<Notice>(held::notice_id())).map(|n| n.text.to_string()).unwrap_or_default();
        (t, said)
    })
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn hold_chip_load_moves_every_row_feed_with_the_flute_count_and_hold_feed_keeps_them() {
    let rows = [(6000.0, 900.0), (8000.0, 1200.0)];
    // fz 0.05 mm/tooth on both rows: 3 -> 4 teeth is 4/3 of each feed.
    let (t, said) = edit(Held::ChipLoad, draft_of(&rows, Some(3)), Some(4));
    assert_eq!(t.flutes, Some(4));
    assert!(near(t.feed, 1200.0), "the default row follows: {}", t.feed);
    assert!(t.cutting.iter().all(|r| near(r.feed, 1600.0)), "the plain row follows: {:?}", t.cutting);
    assert!(said.starts_with("Chip load held"), "{said}");

    let (t, said) = edit(Held::Feed, draft_of(&rows, Some(3)), Some(4));
    assert_eq!(t.flutes, Some(4));
    assert!(near(t.feed, 900.0) && t.cutting.iter().all(|r| near(r.feed, 1200.0)), "Hold feed keeps every feed");
    assert!(said.contains("held; chip load derived"), "{said}");
}

#[test]
fn one_refused_row_puts_the_flute_count_back_for_all_rows() {
    // The third row overflows at 4 teeth (feed x 4/3 is not finite).
    let rows = [(6000.0, 900.0), (8000.0, 1200.0), (1.0, 1.7e308)];
    let (t, said) = edit(Held::ChipLoad, draft_of(&rows, Some(3)), Some(4));
    assert_eq!(t.flutes, Some(3), "the count goes back");
    assert!(near(t.feed, 900.0), "no row moved: {}", t.feed);
    assert!(t.cutting.first().is_some_and(|r| near(r.feed, 1200.0)), "no row moved");
    assert!(said.starts_with("Refused:") && said.contains("flute count stays"), "{said}");
    // "Not stated" cannot keep a chip load: refused, the count stays.
    let (t, said) = edit(Held::ChipLoad, draft_of(&rows[..2], Some(3)), None);
    assert_eq!(t.flutes, Some(3));
    assert!(said.starts_with("Refused:"), "{said}");
}

#[test]
fn stating_the_flute_count_under_hold_chip_load_is_not_refused() {
    let rows = [(6000.0, 900.0), (8000.0, 1200.0)];
    let (t, said) = edit(Held::ChipLoad, draft_of(&rows, None), Some(4));
    assert_eq!(t.flutes, Some(4), "the count is stated: {said}");
    assert!(near(t.feed, 900.0) && t.cutting.iter().all(|r| near(r.feed, 1200.0)), "the feeds stay");
    // A row at rpm 0 has no chip load: it keeps its feed, the others move.
    let rows = [(6000.0, 900.0), (0.0, 100.0)];
    let (t, said) = edit(Held::ChipLoad, draft_of(&rows, Some(3)), Some(4));
    assert_eq!(t.flutes, Some(4), "{said}");
    assert!(near(t.feed, 1200.0) && t.cutting.iter().all(|r| near(r.feed, 100.0)), "{:?}", t.cutting);
}

/// Pick `label` in the Flutes combo (the Tool tab's; the Recipes tab draws
/// the same function lower down, out of the window's first view).
fn pick_flutes(h: &mut H, label: &str) {
    click_window_button(h, "Tool");
    library_window(h).get_by_role_and_label(Role::ComboBox, "Flutes").click();
    h.run_steps(2);
    let Some(node) = h.query_all_by_role_and_label(Role::Button, label).next() else {
        panic!("the Flutes combo has no entry {label}");
    };
    node.click();
    h.run_steps(3);
}

fn prepared(h: &mut H) -> String {
    let name = open(h);
    draft(h).flutes = Some(3);
    h.run_steps(2);
    name
}

#[test]
fn the_flutes_combo_keeps_the_held_value_and_apply_is_one_undo_step() {
    let mut h = shell_harness();
    let name = prepared(&mut h);
    let before = tool(&h, &name);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, "Hold chip load");
    pick_flutes(&mut h, "4");
    assert_eq!(draft(&mut h).flutes, Some(4));
    assert!(near(brass(&mut h).feed, 1600.0), "fz 0.05 x 4 x 8000: {}", brass(&mut h).feed);
    assert_eq!(h.state().state.history.done_len(), done, "the edit queues no command");
    assert_eq!(tool(&h, &name), before, "the edit writes the draft only");

    click_window_button(&mut h, "Apply");
    assert_eq!(h.state().state.history.done_len(), done + 1, "one Apply is one undo step");
    let landed = tool(&h, &name);
    assert_eq!(landed.flutes, Some(4));
    let row = landed.cutting.iter().find(|r| r.material == Some(WorkMaterial::Brass)).copied();
    assert!(row.is_some_and(|r| near(r.feed, 1600.0)), "Apply lands the feed: {row:?}");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(2);
    assert_eq!(tool(&h, &name), before, "one undo restores the tool");
}

#[test]
fn cancel_drops_a_flute_edit_and_its_feeds() {
    let mut h = shell_harness();
    let name = prepared(&mut h);
    let before = tool(&h, &name);
    let done = h.state().state.history.done_len();
    click_window_button(&mut h, "Hold chip load");
    pick_flutes(&mut h, "4");
    assert!(near(brass(&mut h).feed, 1600.0), "the draft moved");
    click_window_button(&mut h, "Cancel");
    // #8275: Cancel asks first; its named Discard drops the edit.
    h.get_by_label(&format!("Discard {name}")).click();
    h.run_steps(3);
    assert!(h.state().state.tool_library.as_ref().is_some_and(|v| v.editor.is_none()), "Cancel closes the editor");
    assert_eq!(h.state().state.history.done_len(), done, "Cancel queues no command");
    assert_eq!(tool(&h, &name), before, "the tool is as it was");
    open_in_window(&mut h, &name);
    click_window_button(&mut h, TAB);
    assert_eq!(draft(&mut h).flutes, Some(3), "the new draft has the old count");
    assert!(near(brass(&mut h).feed, 1200.0), "and the old feed");
}

#[test]
fn the_flutes_combo_states_a_missing_count_under_hold_chip_load() {
    let mut h = shell_harness();
    open(&mut h);
    draft(&mut h).flutes = None;
    h.run_steps(2);
    click_window_button(&mut h, "Hold chip load");
    pick_flutes(&mut h, "4");
    assert_eq!(draft(&mut h).flutes, Some(4), "the count is stated, not refused");
    assert!(near(brass(&mut h).feed, 1200.0), "the feed stays");
    assert!(library_window(&h).query_all_by_label_contains("Refused").next().is_none());
}

#[test]
fn the_tool_tab_flutes_combo_respects_the_hold() {
    let mut h = shell_harness();
    let name = prepared(&mut h);
    click_window_button(&mut h, "Hold chip load");
    click_window_button(&mut h, "Tool");
    pick_flutes(&mut h, "4");
    assert_eq!(draft(&mut h).flutes, Some(4));
    assert!(near(brass(&mut h).feed, 1600.0), "the Tool tab combo keeps the chip load of {name}: {}", brass(&mut h).feed);
}

#[test]
fn suggest_sets_both_numbers_whatever_is_held_and_says_so() {
    let mut h = shell_harness();
    let name = open(&mut h);
    click_window_button(&mut h, "Hold chip load");
    let before = tool(&h, &name);
    pick_from_menu(&mut h, SUGGEST, WorkMaterial::Brass.label());
    // #6889: the same judged machine the suggestion reads.
    let (machine, _default) = camcraft_app::cutting_limits::judged_machine(&h.state().state.world, None);
    let want = camcraft_app::cutting::compute(&name, &before, 3, ToolMaterial::Carbide, WorkMaterial::Brass, None, machine.as_ref());
    let Ok(want) = want else { panic!("the table gives a Brass row") };
    let row = brass(&mut h);
    assert_eq!((row.rpm, row.feed), (want.rpm, want.feed), "Suggest sets the rpm and the feed");
    assert!(h.state().state.status.contains("rpm and feed set"), "{}", h.state().state.status);
}

#[test]
fn idle_frames_build_no_row_snapshot() {
    let mut h = shell_harness();
    prepared(&mut h);
    click_window_button(&mut h, "Hold chip load");
    ROW_BUILDS.with(|c| c.set(0));
    NOTICE_BUILDS.with(|c| c.set(0));
    h.run_steps(30);
    assert_eq!(ROW_BUILDS.with(std::cell::Cell::get), 0, "30 frames with nothing changed build no row list");
    assert_eq!(NOTICE_BUILDS.with(std::cell::Cell::get), 0, "30 idle frames make no text: the rule is static");
    let held_rows = h.state().state.tool_library.as_ref().map(|v| v.recipes.held_rows.len());
    assert_eq!(held_rows, Some(2), "the snapshot is the default row and the Brass row");
    pick_flutes(&mut h, "4");
    let n = ROW_BUILDS.with(std::cell::Cell::get);
    assert!((1..=3).contains(&n), "one flute edit builds a few lists, not one a frame: {n}");
}
