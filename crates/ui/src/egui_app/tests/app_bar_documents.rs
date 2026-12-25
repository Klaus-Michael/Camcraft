//! Multi-document behavior in the application bar.
//! Gate map: covers ui::egui_app::panes, ui::egui_app::shell.
//! Provenance: CamCraft's own shell tests and document lifecycle.

use egui::accesskit::Role;

use super::*;

fn create_setup(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup {
        name: None,
        datum_from: None,
    });
    h.run();
}

fn click_tab(h: &mut Harness<'static, ShellUi>, at: egui::Pos2, button: egui::PointerButton) {
    h.input_mut().events.push(Event::PointerMoved(at));
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos: at, button, pressed, modifiers: Modifiers::NONE,
        });
        h.run();
    }
    h.run_steps(2);
}

/// Two tabs keep separate documents and a click activates the parked one.
#[test]
fn the_tab_strip_switches_between_open_documents() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.project_path = Some(std::path::PathBuf::from("first.camproj"));
    create_setup(&mut h);
    let first = h.state().state.document_id();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(4);
    assert_eq!(h.state().state.document_count(), 2);
    assert_ne!(h.state().state.document_id(), first);
    h.get_by_role_and_label(Role::Tab, "first.camproj •").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.document_id(),
        first,
        "the first tab activates its parked document"
    );
    assert_eq!(
        h.state().state.project_path.as_deref(),
        Some(std::path::Path::new("first.camproj"))
    );
}

/// The plus is a Start-page control. It does not create an empty tab until
/// the user chooses New or Open there.
#[test]
fn the_tab_plus_opens_home_without_creating_a_document() {
    let mut h = shell_harness();
    h.run_steps(3);
    let count = h.state().state.document_count();
    let name = panes::document_name(&h.state().state);
    let tab = h
        .get_by_role_and_label(Role::Tab, &name)
        .rect();
    let plus = h.get_by_role_and_label(Role::Button, panes::NEW_TAB).rect();
    assert!(
        plus.left() - tab.right() < 8.0,
        "the new-document plus follows the last document tab: tab {tab:?}, plus {plus:?}"
    );
    h.get_by_role_and_label(Role::Button, panes::NEW_TAB).click();
    h.run_steps(2);
    assert_eq!(h.state().state.document_count(), count);
    assert!(super::super::home::is_open(&mut h.state_mut().state));
}

/// The active tab remains visible when the other tabs overflow.
#[test]
fn the_tab_strip_moves_hidden_documents_to_its_own_menu() {
    let mut h = shell_harness();
    h.set_size(egui::Vec2::new(900.0, 768.0));
    h.run_steps(3);
    for index in 0..4 {
        h.state_mut().state.project_path =
            Some(std::path::PathBuf::from(format!("document-{index}.camproj")));
        create_setup(&mut h);
        h.state_mut().state.pending.push_back(CommandKind::NewDocument);
        h.run_steps(3);
    }
    assert!(h.state().state.document_count() >= 4);
    let active = panes::document_name(&h.state().state);
    assert!(
        h.query_by_role_and_label(Role::Tab, &active).is_some(),
        "the active tab remains in the strip"
    );
    assert!(
        h.query_by_role_and_label(Role::Button, panes::MORE_TABS).is_some(),
        "hidden tabs have their own overflow menu"
    );
    let overflow = h.get_by_role_and_label(Role::Button, panes::MORE_TABS).rect();
    let plus = h.get_by_role_and_label(Role::Button, panes::NEW_TAB).rect();
    assert!(plus.left() >= overflow.right() - 1.0, "plus {plus:?} follows overflow {overflow:?}");
    h.get_by_role_and_label(Role::Button, panes::MORE_TABS).click();
    h.run_steps(2);
    assert!(
        h.query_by_role_and_label(Role::Button, "document-0.camproj •").is_some(),
        "the overflow menu names a hidden document"
    );
    let first = h
        .state()
        .state
        .document_summaries()
        .into_iter()
        .find(|document| document.name == "document-0.camproj")
        .map(|document| document.id)
        .unwrap_or_else(|| panic!("the first parked document is summarized"));
    h.get_by_role_and_label(Role::Button, "document-0.camproj •").click();
    h.run_steps(3);
    assert_eq!(
        h.state().state.document_id(),
        first,
        "an overflow pick activates its hidden tab"
    );
}

#[test]
fn the_narrow_tab_strip_keeps_plus_before_the_right_controls() {
    for width in [700.0, 900.0] {
        let mut h = shell_harness();
        h.set_size(egui::Vec2::new(width, 768.0));
        h.run_steps(3);
        for index in 0..4 {
            h.state_mut().state.project_path =
                Some(std::path::PathBuf::from(format!("document-{index}.camproj")));
            create_setup(&mut h);
            h.state_mut().state.pending.push_back(CommandKind::NewDocument);
            h.run_steps(3);
        }
        h.state_mut().state.project_path =
            Some("a-long-project-name-for-the-fixture-plate.camproj".into());
        h.state_mut().state.history.mark_clean();
        h.run_steps(3);
        let active = panes::document_name(&h.state().state);
        let tab = h.get_by_role_and_label(Role::Tab, &active).rect();
        let overflow = h.get_by_role_and_label(Role::Button, panes::MORE_TABS).rect();
        let plus = h.get_by_role_and_label(Role::Button, panes::NEW_TAB).rect();
        assert!(tab.right() <= overflow.left() + 1.0, "{width}: tab {tab:?}, overflow {overflow:?}");
        assert!(overflow.right() <= plus.left() + 1.0, "{width}: overflow {overflow:?}, plus {plus:?}");
        let right = [panes::FEEDBACK, panes::HELP, super::super::settings_drop::SETTINGS]
            .into_iter()
            .filter_map(|name| h.query_by_role_and_label(Role::Button, name).map(|node| node.rect().left()))
            .reduce(f32::min)
            .expect("a right-side control is visible");
        assert!(plus.right() <= right + 1.0, "{width}: plus {plus:?}, controls start at {right}");
    }
}

#[test]
fn the_parked_tab_cross_closes_its_document_and_asks_for_dirty_work() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.project_path = Some("parked.camproj".into());
    create_setup(&mut h);
    let parked = h.state().state.document_id();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(4);
    let active = h.state().state.document_id();
    assert_ne!(parked, active);
    let tab = h.get_by_role_and_label(Role::Tab, "parked.camproj •").rect();
    click_tab(&mut h, egui::pos2(tab.right() - 15.0, tab.center().y), egui::PointerButton::Primary);
    assert_eq!(h.state().state.document_id(), parked);
    assert!(matches!(h.state().state.unsaved_prompt, Some(CommandKind::CloseDocument(id)) if id == parked));
    assert!(h.state().state.history.is_dirty());
    assert_eq!(h.state().state.document_count(), 2);
    h.state_mut().state.run(CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::DontSave));
    h.run_steps(2);
    assert_eq!(h.state().state.document_count(), 1);
    assert_eq!(h.state().state.document_id(), active);
}

#[test]
fn middle_click_closes_a_parked_clean_tab_without_activating_it() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.project_path = Some("clean.camproj".into());
    h.state_mut().state.history.mark_clean();
    let parked = h.state().state.document_id();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(4);
    let active = h.state().state.document_id();
    let tab = h.get_by_role_and_label(Role::Tab, "clean.camproj").rect();
    click_tab(&mut h, tab.center(), egui::PointerButton::Middle);
    assert_eq!(h.state().state.document_count(), 1);
    assert_eq!(h.state().state.document_id(), active);
    assert_ne!(h.state().state.document_id(), parked);
    assert!(h.state().state.unsaved_prompt.is_none());
}

/// The active document always keeps its tab when the strip overflows (#8630):
/// at the reported narrow widths its long name is shortened, never replaced
/// by a neighbour in the strip.
#[test]
fn the_narrow_tab_strip_keeps_the_active_documents_tab() {
    for width in [720.0, 740.0, 760.0] {
        let mut h = shell_harness();
        h.set_size(egui::Vec2::new(width, 768.0));
        h.run_steps(3);
        for index in 0..4 {
            h.state_mut().state.project_path =
                Some(std::path::PathBuf::from(format!("document-{index}.camproj")));
            create_setup(&mut h);
            h.state_mut().state.pending.push_back(CommandKind::NewDocument);
            h.run_steps(3);
        }
        h.state_mut().state.project_path =
            Some("a-long-project-name-for-the-fixture-plate.camproj".into());
        h.state_mut().state.history.mark_clean();
        h.run_steps(3);
        let active = panes::document_name(&h.state().state);
        assert!(
            h.query_by_role_and_label(Role::Tab, &active).is_some(),
            "{width}px: the active document keeps its tab in the strip: {active}"
        );
    }
}

#[test]
fn a_parked_read_only_tab_keeps_its_label() {
    let mut h = shell_harness();
    h.run_steps(3);
    h.state_mut().state.project_path = Some("read-only.camproj".into());
    h.state_mut().state.project_read_only = true;
    h.state_mut().state.history.mark_clean();
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Tab, "read-only.camproj [read only]").is_some());
}
