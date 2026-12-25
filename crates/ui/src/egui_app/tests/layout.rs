//! The dock layout law's frame tests: the viewport is permanent, a
//! closed pane comes back through View > Panels at its default
//! side, Reset layout restores all three, and none of it touches the
//! command queue or the history (layout is view state).
//! Provenance: our own tests, specced from the workspace seam and
//! the egui_kittest vendored sources; no HSMWorks material involved.

use super::*;
use crate::state::{LayoutRequest, Panel};

fn blank_harness() -> Harness<'static, ShellUi> {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::blank())
}

fn click(h: &mut Harness<'static, ShellUi>, at: egui::Pos2) {
    set_pos(h, at);
    button_at(h, egui::PointerButton::Primary, at, true);
    button_at(h, egui::PointerButton::Primary, at, false);
    h.run_steps(2);
}

/// The laid-out rect of the leaf holding `tab` (None when closed).
pub(super) fn leaf_rect(dock: &Workspace, tab: &Tab) -> Option<egui::Rect> {
    dock.rect_of(tab)
}

/// Nothing the layout law does may ride the command lane.
fn assert_no_commands(h: &Harness<'static, ShellUi>) {
    let st = &h.state().state;
    assert!(st.pending.is_empty(), "layout queued a command: {:?}", st.pending);
    assert!(st.history.is_empty(), "layout landed in the history");
}

#[test]
fn the_viewport_tab_is_permanent() {
    assert!(!workspace::closeable(&Tab::Viewport), "the viewport must not close or float");
    assert!(workspace::closeable(&Tab::Browser));
    assert!(workspace::closeable(&Tab::Properties));
}

#[test]
fn a_closed_browser_comes_back_through_view_panels() {
    let mut h = blank_harness();
    h.run();
    let vp = leaf_rect(&h.state().dock, &Tab::Viewport).expect("viewport laid out");
    // The tab's X removes the tab from the dock - the same removal.
    h.state_mut().dock.apply(LayoutRequest::Toggle(Panel::Browser));
    h.run_steps(2);
    assert!(!h.state().dock.is_open(&Tab::Browser));
    assert!(!h.state().state.panels_open.browser, "the mirror follows the dock");
    super::menu_acts::pick_panel(&mut h, "Browser");
    let dock = &h.state().dock;
    assert!(dock.is_open(&Tab::Browser), "the toggle reopens the browser");
    assert!(h.state().state.panels_open.browser);
    let br = leaf_rect(dock, &Tab::Browser).expect("browser laid out");
    let vp_now = leaf_rect(dock, &Tab::Viewport).expect("viewport laid out");
    assert!(br.right() <= vp_now.left() + 1.0, "the browser returns at the left: {br:?} vs {vp_now:?}");
    assert!((vp_now.width() - vp.width()).abs() < 2.0, "the viewport gets its width back");
    // And the same toggle closes it again.
    super::menu_acts::pick_panel(&mut h, "Browser");
    assert!(!h.state().dock.is_open(&Tab::Browser));
    assert_no_commands(&h);
}

#[test]
fn a_closed_properties_pane_returns_at_the_right() {
    let mut h = blank_harness();
    h.run();
    h.state_mut().dock.apply(LayoutRequest::Toggle(Panel::Properties));
    h.run_steps(2);
    super::menu_acts::pick_panel(&mut h, "Properties");
    let dock = &h.state().dock;
    let pr = leaf_rect(dock, &Tab::Properties).expect("properties reopened");
    let vp = leaf_rect(dock, &Tab::Viewport).expect("viewport laid out");
    assert!(pr.left() + 1.0 >= vp.right(), "properties return at the right: {pr:?} vs {vp:?}");
    assert_no_commands(&h);
}

#[test]
fn reset_layout_restores_all_three_panes() {
    let mut h = blank_harness();
    h.run();
    let want: Vec<_> = [Tab::Browser, Tab::Viewport, Tab::Properties]
        .iter()
        .map(|t| leaf_rect(&h.state().dock, t).expect("default layout"))
        .collect();
    h.state_mut().dock.apply(LayoutRequest::Toggle(Panel::Browser));
    h.state_mut().dock.apply(LayoutRequest::Toggle(Panel::Properties));
    h.run_steps(2);
    super::menu_acts::in_panel_setups(&mut h, |h| h.get_by_role_and_label(egui::accesskit::Role::Button, "Reset to default").click());
    h.run_steps(3);
    let dock = &h.state().dock;
    for (t, w) in [Tab::Browser, Tab::Viewport, Tab::Properties].iter().zip(&want) {
        let got = leaf_rect(dock, t).expect("reset reopens every pane");
        assert!(
            (got.min - w.min).length() < 1.0 && (got.max - w.max).length() < 1.0,
            "{t:?} back at its default rect: {got:?} vs {w:?}"
        );
    }
    assert_no_commands(&h);
}

/// The panels list has no row for the view: it is always open.
#[test]
fn the_view_has_no_row_in_the_panels_list() {
    use egui::accesskit::Role;
    let mut h = blank_harness();
    h.run();
    super::menu_acts::in_panel_setups(&mut h, |h| {
        assert!(h.query_by_role_and_label(Role::CheckBox, "Browser").is_some());
        assert!(h.query_by_role_and_label(Role::CheckBox, "Viewport").is_none());
    });
    assert!(h.state().dock.is_open(&Tab::Viewport));
    assert_no_commands(&h);
}

// ---------------------------------------------------------- Debug info

/// #2262: the Debug info panel is a dock tab, not a fixed window.
#[test]
fn the_debug_info_panel_is_present_docked_and_undocked() {
    let mut h = blank_harness();
    h.run();
    assert!(h.query_by_label("Copy").is_none(), "closed on a fresh state");
    assert!(!h.state().state.debug_info_open);
    // The status strip's door docks it, beside the properties pane.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Debug info").click();
    h.run_steps(3);
    assert!(h.state().dock.is_open(&Tab::DebugInfo), "the door docks the panel");
    assert!(h.state().state.debug_info_open, "the flag mirrors the dock");
    assert!(h.query_by_label("Copy").is_some(), "the docked panel draws its Copy button");
    assert_no_commands(&h);
    // Undock: drag the tab out to a floating window.
    h.state_mut().dock.close(&Tab::DebugInfo);
    h.state_mut().dock.float(Tab::DebugInfo, None);
    h.run_steps(3);
    assert!(h.state().dock.is_open(&Tab::DebugInfo), "a float still counts as open");
    assert!(h.query_by_label("Copy").is_some(), "the floating panel draws its Copy button");
    // The door closes it wherever it is. #5229: the floating card's own
    // tab is a "Debug info" button too; the door is the one in the status
    // strip, at the bottom.
    let door = h
        .query_all_by_role_and_label(egui::accesskit::Role::Button, "Debug info")
        .max_by(|a, b| a.rect().center().y.total_cmp(&b.rect().center().y))
        .expect("the status strip's door")
        .rect()
        .center();
    set_pos(&mut h, door);
    button_at(&mut h, egui::PointerButton::Primary, door, true);
    button_at(&mut h, egui::PointerButton::Primary, door, false);
    h.run_steps(3);
    assert!(!h.state().dock.is_open(&Tab::DebugInfo));
    assert!(!h.state().state.debug_info_open);
    assert!(h.query_by_label("Copy").is_none());
    assert_no_commands(&h);
}

/// Click the status strip's Debug info door and let the dock settle.
fn debug_door(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Debug info").click();
    h.run_steps(3);
}

/// #2262 review: on a document with operations the "N Operations" label
/// sat on the door centre and swallowed a pointer press. A press at the
/// centre of the door rect opens the panel on the seeded document.
#[test]
fn the_debug_info_door_opens_at_its_centre_on_a_document_with_operations() {
    let mut h = shell_harness();
    h.run();
    let st = &h.state().state;
    let ops = camcraft_app::model::named_entities(&st.world).into_iter().filter(|(_, e)| camcraft_app::model::is_operation(&st.world, e)).count();
    assert!(ops > 0, "the seed has operations: the status strip draws its count label");
    let door = h.get_by_role_and_label(egui::accesskit::Role::Button, "Debug info").rect();
    click(&mut h, door.center());
    assert!(h.state().dock.is_open(&Tab::DebugInfo), "a press at the door centre {door:?} opens the panel");
}

/// #2262: the door lands the panel as a tab in the properties pane's leaf,
/// like the Machines pane, not as a window of its own.
#[test]
fn the_debug_info_door_docks_a_tab_beside_properties() {
    let mut h = blank_harness();
    h.run();
    debug_door(&mut h);
    let dock = &h.state().dock;
    assert!(dock.is_open(&Tab::DebugInfo), "the door docked the panel");
    assert!(dock.is_open(&Tab::Properties), "properties still open");
    assert!(dock.same_pane(&Tab::DebugInfo, &Tab::Properties), "a tab in the properties pane's leaf");
    assert_eq!(h.state().state.layout_request, None, "the request was settled");
    assert_no_commands(&h);
}

/// #2262: the tab's own X (the dock removes the tab, no door press) closes
/// the panel and the open flag follows the dock. Replaces the old window's
/// close-button test (#698).
#[test]
fn closing_the_debug_info_tab_clears_the_flag_and_the_panel() {
    let mut h = blank_harness();
    h.run();
    debug_door(&mut h);
    assert!(h.state().state.debug_info_open);
    assert!(h.state().dock.is_open(&Tab::DebugInfo), "docked");
    h.state_mut().dock.close(&Tab::DebugInfo);
    h.run_steps(3);
    assert!(!h.state().state.debug_info_open, "the flag follows the dock");
    assert!(h.query_by_label("Copy").is_none(), "the panel is gone");
    // The door opens it again: closing left no stale state behind.
    debug_door(&mut h);
    assert!(h.state().dock.is_open(&Tab::DebugInfo));
    assert!(h.query_by_label("Copy").is_some());
    assert_no_commands(&h);
}

/// #2262: Copy puts the report on the clipboard and says so (the old
/// window's Copy test, kept for the docked panel).
#[test]
fn the_docked_debug_info_copy_button_copies_the_report() {
    let mut h = blank_harness();
    h.run();
    debug_door(&mut h);
    h.get_by_label("Copy").click();
    h.step();
    let copied = h.output().platform_output.commands.iter().any(|c| {
        matches!(c, egui::OutputCommand::CopyText(t)
            if t.starts_with("CamCraft ") && t.contains("Frame rate:"))
    });
    assert!(copied, "Copy put the report, frame-rate line included, on the clipboard");
    h.run();
    assert_eq!(h.state().state.status, "debug info copied to the clipboard");
    assert_no_commands(&h);
}
