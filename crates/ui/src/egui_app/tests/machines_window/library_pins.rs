//! #6570: pins of the machine library that one earlier test did not hold: a
//! blocked machine under a double click, two entries of one file, the frame
//! cost with each source, the keyboard, and a draft that outlives its page.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window and ui::egui_app::machines_pane.

use std::sync::Arc;

use camcraft_app::machine::library::MachineEntry;

use super::super::super::machines_edit::draft_at;
use super::*;

/// A double click on a machine that "Use for" refuses queues nothing: the
/// machine in use, and a file that fails validation.
#[test]
fn a_double_click_on_a_blocked_machine_queues_nothing() {
    let mut h = undrained();
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    st.drain_actions();
    h.run_steps(3);
    let in_use = label_of(&h, "Lathe");
    let bad = MachineEntry::from_text("Broken", MachineSource::File("pin-6570-broken.mch".into()), "{}");
    h.state_mut().state.machines_pane.list.as_mut().map(Arc::make_mut).expect("listed").push(bad.clone());
    h.run_steps(3);
    for label in [in_use, row_label(&bad)] {
        double_click(&mut h, &label);
        let p = &h.state().state.machines_pane;
        let e = p.selected.and_then(|i| p.list.as_ref()?.get(i)).expect("the click selects");
        assert_eq!(row_label(e), label);
        assert!(h.state().state.pending.is_empty(), "{label}: {:?}", h.state().state.pending);
    }
}

/// Two entries name one file. A new read keeps the selection on the same one
/// of them; when one of them is gone it is dropped, and never goes to the
/// other one.
#[test]
fn a_new_read_never_moves_the_selection_to_a_twin_of_one_file() {
    let dir = user_dir("library_twins");
    std::fs::write(dir.join("shop.mch"), camcraft_app::posting::builtin_machine_text("Lathe").expect("shipped")).expect("write");
    let path = dir.join("shop.mch").display().to_string();
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    let twins = |h: &H| -> Vec<usize> {
        let list = h.state().state.machines_pane.list.clone().expect("listed");
        (0..list.len()).filter(|&i| list[i].source.mount_path() == path).collect()
    };
    // The session names the same file, as a drop on the browser build does.
    let text = std::fs::read_to_string(&path).expect("read");
    camcraft_app::session_files::add_machine(&path, &text, |t| camcraft_app::machine::parse_mch(t).map_err(|e| e.to_string())).expect("kept");
    act(&mut h, "Refresh");
    let both = twins(&h);
    assert_eq!(both.len(), 2, "the folder and the session list it");
    for at in both {
        h.state_mut().state.machines_pane.browse.show_all();
        open_groups(&mut h);
        h.state_mut().state.machines_pane.selected = Some(at);
        h.run_steps(2);
        act(&mut h, "Refresh");
        assert_eq!(h.state().state.machines_pane.selected, Some(at), "it stays on its own one");
    }
    std::fs::remove_file(&path).expect("remove");
    act(&mut h, "Refresh");
    assert_eq!(twins(&h).len(), 1, "the session keeps its copy");
    assert_eq!(h.state().state.machines_pane.selected, None, "not moved to the other one");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #2238: a still frame builds no row and reads no setup, with each source
/// and with and without a search.
#[test]
fn a_still_frame_builds_and_reads_nothing_with_each_source() {
    let mut h = library_page();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Haas DM-1")));
    h.run_steps(5);
    for source in 0..crate::egui_app::machines_window::rows::SOURCES.len() {
        for query in ["", "haas"] {
            let browse = &mut h.state_mut().state.machines_pane.browse;
            (browse.source, browse.query) = (source, query.to_owned());
            h.run_steps(5);
            let seen = |h: &H| (h.state().state.machines_pane.rows.builds, Arc::clone(&h.state().state.machines_pane.used));
            let before = seen(&h);
            h.run_steps(10);
            let now = seen(&h);
            assert_eq!(now.0, before.0, "source {source}, search {query:?}: no build");
            assert!(Arc::ptr_eq(&now.1, &before.1), "source {source}, search {query:?}: no read of the setups");
        }
    }
    // With "In project" on, a setup that takes a machine adds its row.
    let shown = |h: &H| h.state().state.machines_pane.rows.view().groups.iter().map(|g| g.rows.len()).sum::<usize>();
    let browse = &mut h.state_mut().state.machines_pane.browse;
    (browse.source, browse.query) = (crate::egui_app::machines_window::rows::IN_PROJECT, String::new());
    h.run_steps(3);
    let before = shown(&h);
    for kind in [CommandKind::ActivateSetup(Some("Setup1".to_owned())), CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe"))] {
        h.state_mut().state.pending.push_back(kind);
    }
    h.run_steps(5);
    assert_eq!(shown(&h), before + 1, "status: {}", h.state().state.status);
}

/// The keyboard and AccessKit see a row as the old list's: a button with its
/// whole name and its selected state; Enter and Space on it select it.
#[test]
fn a_row_is_a_button_that_enter_and_space_select() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let mut h = library_page();
        let label = label_of(&h, "Haas DM-1");
        let toggled = |h: &H| h.get_by_role_and_label(Role::Button, &label).accesskit_node().toggled();
        h.get_by_role_and_label(Role::Button, &label).scroll_to_me();
        h.run_steps(10);
        assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::False));
        h.get_by_role_and_label(Role::Button, &label).focus();
        h.run_steps(2);
        h.key_press(key);
        h.run_steps(3);
        assert_eq!(selected(&h).as_deref(), Some("Haas DM-1"), "{key:?}");
        assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::True), "{key:?}");
        assert!(h.state().state.machines_pane.window.is_some(), "{key:?} answers no footer button");
    }
}

/// A row is one Tab stop, as in the old list: Tab goes to the next row, not to
/// the cells of this one.
#[test]
fn tab_goes_from_row_to_row() {
    let mut h = library_page();
    let view = h.state().state.machines_pane.rows.view();
    let keys: Vec<String> = view.groups[0].rows.iter().take(2).map(|r| r.key.clone()).collect();
    h.get_by_role_and_label(Role::Button, &keys[0]).focus();
    h.run_steps(2);
    h.key_press(egui::Key::Tab);
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, &keys[1]).accesskit_node().is_focused());
}

/// The page with a changed draft of "Haas DM-1" open.
fn with_draft() -> H {
    let mut h = library_page();
    click_machine(&mut h, "Haas DM-1");
    act(&mut h, "Duplicate");
    type_into(&mut h, "Model", "DRAFT 6570");
    assert_eq!(model(&h).as_deref(), Some("DRAFT 6570"));
    h
}

fn model(h: &H) -> Option<String> {
    draft_at(h, "/general/model").and_then(|v| v.as_str().map(str::to_owned))
}

fn to_page(h: &mut H, page: &str) {
    let at = h.get_by_role_and_label(Role::Tab, page).rect().center();
    click_steps(h, at);
}

#[test]
fn a_draft_survives_a_page_switch() {
    let mut h = with_draft();
    to_page(&mut h, "This setup");
    assert!(h.query_by_label("Close editor").is_none(), "the editor is on the Library page");
    to_page(&mut h, "Library");
    h.get_by_label("Close editor");
    assert_eq!(model(&h).as_deref(), Some("DRAFT 6570"));
}

#[test]
fn a_draft_survives_a_close_and_a_new_open_of_the_window() {
    let mut h = with_draft();
    for _ in 0..3 {
        if h.state().state.machines_pane.window.is_some() {
            h.key_press(egui::Key::Escape); // the first can end the text field
            h.run_steps(3);
        }
    }
    assert!(h.state().state.machines_pane.window.is_none());
    open_window(&mut h, "Setup1");
    to_page(&mut h, "Library");
    h.get_by_label("Close editor");
    assert_eq!(model(&h).as_deref(), Some("DRAFT 6570"));
}

#[test]
fn a_draft_survives_a_change_of_the_use_for_setup() {
    let mut h = with_draft();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, library::USE_FOR).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Setup1").click();
    h.run_steps(5);
    h.get_by_role_and_label(Role::Button, "Use for Setup1");
    h.get_by_label("Close editor");
    assert_eq!(model(&h).as_deref(), Some("DRAFT 6570"));
}

/// #2238: a selection and a fold filter and sort nothing; each input that the
/// rows are built from builds them once.
#[test]
fn the_rows_are_built_once_per_change_of_an_input() {
    let mut h = library_page();
    let builds = |h: &H| h.state().state.machines_pane.rows.builds;
    let before = builds(&h);
    h.run_steps(5);
    click_machine(&mut h, "Haas DM-1");
    open_groups(&mut h);
    h.run_steps(5);
    assert_eq!(builds(&h), before, "nothing that the rows are built from changed");
    type Change = fn(&mut H);
    let changes: [(&str, Change); 6] = [
        ("the search", |h| h.state_mut().state.machines_pane.browse.query = "haas".to_owned()),
        ("the source", |h| h.state_mut().state.machines_pane.browse.source = 3),
        ("the marks", |h| h.state_mut().state.session_prefs.library.favorite_machines.push("x.mch".to_owned())),
        ("the order", |h| h.state_mut().state.machines_pane.browse.order.sort = solidcraft_ui_kit::Sort::Descending),
        ("the catalogue", |h| h.state_mut().state.machines_pane.list = None),
        ("the mounted machine", |h| {
            h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
        }),
    ];
    for (what, change) in changes {
        let before = builds(&h);
        change(&mut h);
        h.run_steps(5);
        let now = builds(&h);
        assert!(now > before && now <= before + 2, "{what}: {before} to {now}");
    }
}

/// The window can name a setup that is not the active one (the Browser's
/// Machine node of Setup1 while Setup2 is active). "Use for" and a double
/// click write the ACTIVE setup's machine, so the Library page says that the
/// named setup is not the active one, and the button names the active one.
/// With the active setup named, the warning is not drawn.
#[test]
fn the_library_page_warns_when_the_window_names_an_inactive_setup() {
    let warn = |h: &H, setup: &str| h.query_by_label_contains(&format!("{setup} is not the active setup")).is_some();
    let mut h = undrained();
    assert!(!warn(&h, "Setup2") && !warn(&h, "Setup1"), "the window names the active setup");
    h.state_mut().state.open_machines_window("Setup1");
    h.run_steps(3);
    assert!(warn(&h, "Setup1"), "the window names Setup1, and Setup2 is active");
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup2").is_some(), "the button names the active setup");
    assert!(h.query_by_role_and_label(Role::Button, "Use for Setup1").is_none());
    click_machine(&mut h, "Lathe");
    h.state_mut().state.pending.clear();
    let label = label_of(&h, "Lathe");
    double_click(&mut h, &label);
    let queued = format!("{:?}", h.state().state.pending);
    assert_eq!(queued, format!("{:?}", [CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe"))]), "a double click writes the active setup");
    h.state_mut().state.open_machines_window("Setup2");
    h.run_steps(3);
    assert!(!warn(&h, "Setup1") && !warn(&h, "Setup2"), "the window names the active setup again");
}
