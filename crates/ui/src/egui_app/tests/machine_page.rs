//! #1440: the setup's Machine page follows the WCS page's layout - titled
//! groups (which machine, the machine file, the actions), the overview as
//! label | value rows, equal action buttons - and keeps what it said with
//! no machine. Structural twin: labels, order and coarse placement, no
//! pixels. #6570: the page stands in the Machines window (its left column),
//! not in Properties; the tests read that column. Provenance: our own page law.

use super::*;
use crate::egui_app::machine_page::{FILE_HELP, GROUPS, NO_MACHINE};
use super::machines_window::{click_left, has_left, in_left_column, left_column_room, left_rects};
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

/// The shell at the app's default height (800 px). Kept for the click
/// tests: before #2105 was fixed the 720 px harness left the machine
/// page's button row below the fold (the ribbon grew 22 px in #2027).
fn tall_harness() -> H {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 800.0))
        .build_ui_state(frame, ShellUi::seeded())
}

fn open_machine(h: &mut H, machine: Option<&str>) {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    // A fresh document has no machine: `None` loads nothing.
    if let Some(m) = machine {
        h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(m.into()));
    }
    h.run_steps(2);
    super::machines_window::open_window(h, "Setup1");
}

fn rect(h: &H, label: &str) -> egui::Rect {
    // With the window open the page is its left column; without it (the Post
    // page) the page is in the Properties leaf, as before.
    let props = h.state().dock.body_of(&Tab::Properties).expect("the properties leaf");
    let open = h.state().state.machines_pane.window.is_some();
    let hits: Vec<_> = h
        .query_all_by_label(label)
        .filter(|n| if open { left_rects(h, label).contains(&n.rect()) } else { n.rect().center().y >= props.top() })
        .collect();
    // #1119: a field takes its caption's text as its name; the caption's
    // own text node is the one this helper means.
    let texts: Vec<egui::Rect> =
        hits.iter().filter(|n| egui_kittest::kittest::NodeT::accesskit_node(*n).role() == egui::accesskit::Role::Label).map(|n| n.rect()).collect();
    let all: Vec<egui::Rect> = if texts.is_empty() { hits.iter().map(|n| n.rect()).collect() } else { texts };
    assert_eq!(all.len(), 1, "{label:?} drawn exactly once: {all:?}");
    all[0]
}

fn top(h: &H, label: &str) -> f32 {
    rect(h, label).top()
}

/// The value drawn on `label`'s row (Kind and Workspace can read alike).
fn value_on_row(h: &H, value: &str, label: egui::Rect) -> egui::Rect {
    let all: Vec<egui::Rect> = h.query_all_by_label(value).map(|n| n.rect()).filter(|r| in_left_column(h, *r)).collect();
    // On the row: the value's middle stands between the label's top and bottom.
    let near: Vec<egui::Rect> = all.iter().copied().filter(|r| label.top() <= r.center().y && r.center().y <= label.bottom()).collect();
    assert_eq!(near.len(), 1, "{value:?} once on the row of {label:?}: {all:?}");
    near[0]
}

/// Every label once, top to bottom in the order given.
fn assert_stacked(h: &H, labels: &[&str]) {
    let tops: Vec<f32> = labels.iter().map(|l| top(h, l)).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "{labels:?} stack top to bottom: {tops:?}");
}

fn rows_of(h: &H) -> Vec<(&'static str, String)> {
    let st = &h.state().state;
    camcraft_app::machine::of(&st.world).1.map(|m| m.rows(st.units())).unwrap_or_default()
}

/// Each overview row is its label then its value, on one row, label left.
fn assert_overview_rows(h: &H, lo: f32, hi: f32) {
    let rows = rows_of(h);
    assert_eq!(rows.len(), 7, "the overview states seven facts: {rows:?}");
    let mut last = lo;
    for (label, value) in rows.iter().map(|(k, v)| (*k, v.clone())).chain([("Source", "Built-in: Tormach 770MX".to_owned())]) {
        let l = rect(h, label);
        let v = value_on_row(h, &value, l);
        assert!(l.top() > last && l.top() < hi, "{label} between the group titles: {l:?}");
        assert!(l.left() < v.left(), "{label} left of its value");
        last = l.top();
    }
}

#[test]
fn the_machine_page_is_laid_out_in_groups_like_the_wcs_page() {
    let mut h = shell_harness();
    open_machine(&mut h, Some("Tormach 770MX"));
    assert_stacked(&h, &GROUPS);
    // Which machine: the own / document choice sits under its title.
    let own = rect(&h, "This setup has its own machine");
    assert!(own.top() > top(&h, GROUPS[0]) && own.top() < top(&h, GROUPS[1]), "ownership under 'Which machine'");
    assert!(h.query_by_label_contains("Use the document's machine").is_some());
    assert!(h.query_by_label_contains("Setups with different machines post one at a time").is_some());
    // Machine file: helper line, then the Library row, then the overview.
    assert_stacked(&h, &[GROUPS[1], FILE_HELP, "Library"]);
    assert!(top(&h, "Library") < top(&h, "Kind") && top(&h, "Source") < top(&h, GROUPS[2]));
    assert_overview_rows(&h, top(&h, "Library"), top(&h, GROUPS[2]));
    assert!(has_left(&h, "Built-in: Tormach 770MX"));
    assert!(!has_left(&h, NO_MACHINE), "the empty message is only for no machine");
    // Change machine: three buttons under their title, left to right.
    // #6191: the "one row within 1 px" and "equal widths" pins left.
    let b: Vec<egui::Rect> = ["Load other", "Edit", "Clear"].iter().map(|l| rect(&h, l)).collect();
    assert!(b.iter().all(|r| r.top() > top(&h, GROUPS[2])), "buttons under their title: {b:?}");
    assert!(b.windows(2).all(|w| w[0].left() < w[1].left()), "left to right: {b:?}");
    assert!(!has_left(&h, "Load machine (.mch)"), "the no-machine button is not drawn with a machine");
}

/// #2105 / #6191: at the minimum window (1280 x 720) the machine page's
/// actions and its Close footer stay reachable. The body may scroll to
/// them (the maintainer's rule on #6191); before, this test pinned the
/// buttons above the fold, which kept the kit's 28 pt table rows out
/// (gap 1 of #6159).
#[test]
fn the_machine_page_buttons_are_reachable_at_720_px() {
    let mut h = shell_harness();
    open_machine(&mut h, Some("Tormach 770MX"));
    // #6570: the page's room is the window's left column; the window's own
    // Close is the Escape key (`the_window_close_drops_it_and_queues_nothing`).
    h.set_size(super::fit_rule::MIN_WINDOW);
    h.run_steps(3);
    let room = left_column_room(&h);
    super::fit_rule::assert_reachable(&mut h, "Machine page", room, &["Load other", "Edit", "Clear"]);
}

/// A lathe states its own facts in the same rows - the page draws no
/// mill-only row and drops none.
#[test]
fn the_machine_page_lays_out_a_lathe_in_the_same_rows() {
    let mut h = shell_harness();
    open_machine(&mut h, Some("Lathe"));
    let rows = rows_of(&h);
    assert_eq!(rows.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ["Kind", "Machine", "Spindle", "Axes", "Tool changer", "Coolant", "Workspace"]);
    assert_stacked(&h, &[GROUPS[1], "Library", "Kind", "Machine", "Spindle", "Axes", "Tool changer", "Coolant", "Workspace", "Source", GROUPS[2]]);
    for (label, value) in &rows {
        let l = rect(&h, label);
        let v = value_on_row(&h, value, l);
        assert!(l.left() < v.left(), "{label}: {l:?} {v:?}");
    }
    assert!(has_left(&h, "Built-in: Lathe"));
    assert!(rows.iter().any(|(k, v)| *k == "Kind" && v == "Turning"), "a lathe: {rows:?}");
}

/// With no machine the page says what it said before the tidy, in the
/// same places, keeps the library and offers the load.
#[test]
fn the_machine_page_keeps_its_message_and_load_button_with_no_machine() {
    let mut h = shell_harness();
    open_machine(&mut h, None);
    assert!(rows_of(&h).is_empty(), "no machine is loaded");
    assert_stacked(&h, &[GROUPS[0], GROUPS[1], FILE_HELP, "Library", NO_MACHINE, GROUPS[2], "Load machine (.mch)"]);
    assert!(h.query_by_label_contains("Use the document's machine").is_some());
    assert!(has_left(&h, "This setup has its own machine"));
    for gone in ["Kind", "Spindle", "Axes", "Source", "Load other", "Edit", "Clear"] {
        assert!(!has_left(&h, gone), "{gone} is drawn only with a machine");
    }
}

#[test]
fn the_machine_page_buttons_still_queue_their_commands() {
    let mut h = tall_harness();
    open_machine(&mut h, Some("Tormach 770MX"));
    assert!(camcraft_app::machine::of(&h.state().state.world).1.is_some());
    click_left(&mut h, "Clear");
    h.run_steps(3);
    assert!(camcraft_app::machine::of(&h.state().state.world).1.is_none(), "Clear dropped the machine");
    assert!(has_left(&h, NO_MACHINE), "and the page follows");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(camcraft_app::machine::of(&h.state().state.world).1.is_some(), "undo restores it");
    assert!(has_left(&h, "Load other"));
}

/// "Load other" and "Edit" each queue their OWN dialog (undrained, so
/// the rfd modal never opens).
#[test]
fn load_other_and_edit_queue_their_own_dialogs() {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 800.0))
        .build_ui_state(frame_undrained, ShellUi::seeded());
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    st.drain_actions();
    crate::actions::target(st, UiTarget::SetupNode("Setup1".into(), SetupPage::Machine));
    st.drain_actions();
    h.run_steps(3);
    for (label, want_load) in [("Load other", true), ("Edit", false)] {
        h.state_mut().state.pending.clear();
        h.get_by_label(label).click();
        h.run_steps(2);
        let q: Vec<_> = h.state().state.pending.iter().collect();
        let load = q.iter().any(|c| matches!(c, CommandKind::LoadMachineDialog));
        let edit = q.iter().any(|c| matches!(c, CommandKind::EditMachineDialog));
        assert_eq!((load, edit), (want_load, !want_load), "{label} queued {q:?}");
    }
}

/// With no setups the Post page's hint runs straight into the post
/// rows: no separator between them (upstream's layout).
#[test]
fn the_post_page_without_setups_has_no_extra_separator() {
    let mut h = shell_harness();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode(String::new(), SetupPage::Post));
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some(""), "the Post node opens the window");
    // The window is the host now: its hint and its "Post" caption (the Properties pane filter of `rect` does not apply).
    let one = |label: &str| {
        let hits: Vec<_> = h.query_all_by_label(label).map(|n| n.rect()).collect();
        assert!(!hits.is_empty(), "{label:?} is in the window");
        hits[0]
    };
    let hint = one("A document without setups uses the document's machine and post.");
    let post = h.query_all_by_label("Post").map(|n| n.rect()).filter(|r| r.top() > hint.bottom()).fold(None::<egui::Rect>, |a, r| a.map_or(Some(r), |b| Some(if r.top() < b.top() { r } else { b }))).expect("the Post caption under the hint");
    let gap = post.top() - hint.bottom();
    // #6571: the post line is a kit row (28 pt, its text 7 pt in); a separator would add 8 pt and more.
    assert!(gap < 14.0, "hint and post rows sit one item spacing apart, got {gap}");
}

/// A rotary machine's raised-rotary rows still come last, under the
/// actions.
#[test]
fn the_machine_page_keeps_the_rotary_rows_last() {
    let mut h = shell_harness();
    open_machine(&mut h, Some("Tormach 770MX + microARC 4"));
    assert_stacked(&h, &[GROUPS[2], "Clear", crate::egui_app::setup_rotary_page::HEADING]);
}

/// A setup that is not the active one draws the activate prompt and none
/// of the groups.
#[test]
fn the_machine_page_of_an_inactive_setup_offers_only_activation() {
    let mut h = shell_harness();
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    }
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup1".into())));
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup2".into(), SetupPage::Machine));
    h.run_steps(3);
    assert!(h.query_by_label("Activate Setup2").is_some());
    for gone in GROUPS {
        assert!(h.query_by_label(gone).is_none(), "{gone} waits for activation");
    }
}

/// #1119: the Machine page's library combo carries an accessible name.
#[test]
fn the_machine_page_names_every_input() {
    let mut h = shell_harness();
    open_machine(&mut h, Some("Tormach 770MX"));
    let (bad, seen) = super::super::fixture_plate_tests::unnamed_inputs(&h);
    assert!(seen >= 1, "only {seen} inputs found on the machine page");
    assert!(bad.is_empty(), "unnamed inputs on machine page: {bad:?}");
}
