//! #6570: the Library page of the Machines window through the real shell: its
//! layout at the two small screens, the commands behind its controls, the
//! selection under search, sort and fold, and its frame cost.
//! Provenance: our own window law; no HSMWorks material involved.
//!
//! Gate map: covers ui::egui_app::machines_window, ui::egui_app::library_view
//! and ui::egui_app::kit_window.

use camcraft_app::machine::library::MachineSource;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::machines_edit::{act, type_into, user_dir};
use super::super::machines_pane::{click_steps, open_groups};
use super::*;
use crate::egui_app::machines_pane::row_label;
use crate::egui_app::machines_window::{Page, card, library};

#[path = "hosts.rs"]
mod hosts;
#[path = "library_pins.rs"]
mod pins;
#[path = "marks.rs"]
mod marks;
#[path = "second_action.rs"]
mod second_action;
#[path = "library_start.rs"]
mod start;

/// The shell at `size` with one setup and the window open on its Library
/// page, as a click on the page switch leaves it.
fn library_at(size: Vec2, dir: Option<std::path::PathBuf>) -> H {
    let mut sh = ShellUi::seeded();
    sh.state.machines_pane.user_dir = Some(dir);
    let mut h = Harness::builder().with_size(size).build_ui_state(frame, sh);
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    open_window(&mut h, "Setup1");
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    assert_eq!(h.state().state.machines_pane.page, Page::Library);
    h
}

fn library_page() -> H {
    library_at(Vec2::new(1280.0, 720.0), None)
}

/// The row label of the shipped machine `name`.
fn label_of(h: &H, name: &str) -> String {
    let list = h.state().state.machines_pane.list.as_ref().expect("the catalogue was read");
    list.iter().find(|e| e.name == name).map(row_label).unwrap_or_else(|| panic!("{name} is shipped"))
}

fn click_label(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(10);
    let at = h.get_by_label(label).rect().center();
    click_steps(h, at);
}

fn click_machine(h: &mut H, name: &str) {
    let label = label_of(h, name);
    click_label(h, &label);
}

fn selected(h: &H) -> Option<String> {
    let p = &h.state().state.machines_pane;
    p.selected.and_then(|i| p.list.as_ref()?.get(i)).map(|e| e.name.clone())
}

fn mounted(h: &H) -> String {
    camcraft_app::machine::of(&h.state().state.world).0
}

fn off(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().is_disabled()
}

#[test]
fn the_detail_sheet_names_the_kind_as_milling() {
    let mut h = library_page();
    click_machine(&mut h, "VMC 3-axis");
    h.get_by_role_and_label(Role::Label, "Kind");
    h.get_by_role_and_label(Role::Label, "milling");
}

/// The window law's layout check at both small screens: the header in one
/// row, the heads left to right, the table left of the detail, the footer
/// under both, and every action in reach.
#[test]
fn layout_window_machines_library() {
    let _g = snapshot_guard();
    for size in [Vec2::new(1366.0, 768.0), Vec2::new(1280.0, 720.0)] {
        let mut h = library_at(size, None);
        click_machine(&mut h, "VMC 3-axis");
        let room = card(h.ctx.content_rect());
        assert!(h.ctx.content_rect().contains_rect(room), "{size:?}: the card {room:?} is on the screen");
        let row = |names: &[(Role, &str)]| {
            // The ribbon's Run group has a Post button too (flow slice 20): the one in the card.
            let rects: Vec<egui::Rect> = names
                .iter()
                .map(|(role, n)| {
                    // The lowest match: the window stands below the ribbon.
                    h.get_all_by_role_and_label(*role, n).map(|x| x.rect()).filter(|r| room.contains_rect(*r)).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("{size:?}: {n} in the card"))
                })
                .collect();
            for (pair, (_, name)) in rects.windows(2).zip(&names[1..]) {
                assert!(pair[0].right() <= pair[1].left() + 1.0, "{size:?}: {name} right of the one before it: {pair:?}");
                assert!((pair[0].center().y - pair[1].center().y).abs() < 4.0, "{size:?}: {name} in one row: {pair:?}");
            }
            rects.iter().for_each(|r| assert!(room.contains_rect(*r), "{size:?}: {r:?} in the card {room:?}"));
            rects[0]
        };
        let pages = row(&[(Role::Tab, "This setup"), (Role::Tab, "Library")]);
        let head = row(&[
            (Role::TextInput, library::SEARCH), (Role::Button, "All"), (Role::Button, "Shipped"), (Role::Button, "My machines"),
            (Role::Button, "In project"), (Role::Button, "Favourites"), (Role::ComboBox, library::USE_FOR), (Role::Button, "Refresh"),
        ]);
        let heads = row(&["Name", "Axes", "Units", "Post", "State"].map(|n| (Role::Button, n)));
        let foot = row(&[
            (Role::ComboBox, "New..."), (Role::Button, "Duplicate"), (Role::Button, "Edit machine"), (Role::Button, "Load other..."),
            (Role::Button, "Use for Setup1"),
        ]);
        assert!(pages.bottom() <= head.top() && head.bottom() <= heads.top() && heads.bottom() < foot.top(), "{size:?}: top to bottom");
        let detail = h.get_by_label("Valid machine").rect();
        let state = h.get_by_role_and_label(Role::Button, "State").rect();
        assert!(detail.left() > state.right() && detail.top() > head.bottom(), "{size:?}: the detail right of the table: {detail:?}");
        let reach = ["New...", "Duplicate", "Load other...", "Use for Setup1", library::SEARCH, "Refresh"];
        super::super::fit_rule::assert_reachable(&mut h, "Machines library", room, &reach);
    }
}

/// The page in a shell that keeps its queue, with the machine "Lathe" picked:
/// what a click queues can be read.
fn undrained() -> H {
    let mut sh = ShellUi::seeded();
    sh.state.machines_pane.user_dir = Some(None);
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).with_step_dt(1.0 / 60.0).build_ui_state(frame_undrained, sh);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.drain_actions();
    st.open_machines_window("Setup2");
    st.machines_pane.page = Page::Library;
    open_groups(&mut h);
    h.run_steps(3);
    click_machine(&mut h, "Lathe");
    h.state_mut().state.pending.clear();
    h
}

fn double_click(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(60); // an earlier click is old, so the next two are a double click
    let at = h.get_by_label(label).rect().center();
    for pressed in [true, false, true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
}

/// Each control of the page queues the command that the old catalogue and
/// the setup page queue, and only that one.
#[test]
fn each_control_queues_its_one_command() {
    let queue = |h: &H| format!("{:?}", h.state().state.pending);
    let lathe = || vec![CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe"))];
    let mut h = undrained();
    act(&mut h, "Use for Setup2");
    assert_eq!(queue(&h), format!("{:?}", lathe()), "the primary action");

    let mut h = undrained();
    let label = label_of(&h, "Lathe");
    double_click(&mut h, &label);
    assert_eq!(queue(&h), format!("{:?}", lathe()), "a double click");

    let mut h = undrained();
    act(&mut h, "Load other...");
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::LoadMachineDialog]), "Load other");

    let mut h = undrained();
    h.get_by_role_and_label(Role::ComboBox, library::USE_FOR).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Setup1").click();
    h.run_steps(3);
    assert_eq!(queue(&h), format!("{:?}", [CommandKind::ActivateSetup(Some("Setup1".to_owned()))]), "the setup list");

    // The controls that open a file draft, and the view controls, queue nothing.
    let mut h = undrained();
    for label in ["Shipped", "All", "Name", "Refresh", "Duplicate"] {
        act(&mut h, label);
    }
    assert!(h.state().state.machines_pane.editor.is_some(), "Duplicate opened a draft");
    assert_eq!(queue(&h), "[]");
}

/// "Use for" mounts the selected machine, and is shut with no machine and
/// for the machine in use, whoever asks.
#[test]
fn use_for_mounts_the_selected_machine_and_is_shut_for_the_one_in_use() {
    let mut h = library_page();
    assert!(off(&h, "Use for Setup1"), "nothing is selected");
    open_groups(&mut h);
    h.run_steps(2);
    click_machine(&mut h, "Lathe");
    assert!(!off(&h, "Use for Setup1"));
    act(&mut h, "Use for Setup1");
    assert_eq!(mounted(&h), camcraft_app::posting::builtin_path("Lathe"), "status: {}", h.state().state.status);
    assert!(off(&h, "Use for Setup1"), "it is the setup's machine now");
    h.get_by_label("Cannot assign: it is already this setup's machine");
    let state = &mut h.state_mut().state;
    library::assign(state);
    assert!(state.pending.is_empty(), "a blocked machine queues nothing");
}

/// The page opens on the machine in use: its group open, its row in view.
#[test]
fn the_page_opens_on_the_machine_in_use() {
    let mut h = library_page();
    close_window(&mut h);
    h.state_mut().state.machines_pane.selected = None;
    h.state_mut().state.pending.push_back(CommandKind::UseCatalogueMachine(MachineSource::Builtin("Lathe")));
    h.run_steps(3);
    open_window(&mut h, "Setup1");
    let at = h.get_by_role_and_label(Role::Tab, "Library").rect().center();
    click_steps(&mut h, at);
    h.run_steps(30);
    assert_eq!(selected(&h).as_deref(), Some("Lathe"));
    let row = h.get_by_label(&label_of(&h, "Lathe")).rect();
    let head = h.get_by_role_and_label(Role::Button, "Name").rect();
    let count = h.get_by_label(&h.state().state.machines_pane.rows.view().count).rect();
    assert!(row.top() >= head.bottom() && row.bottom() <= count.top(), "{row:?} between {head:?} and {count:?}");
}

/// A sorted, searched list: the click, the detail and the command all mean
/// the machine of the row under the pointer.
#[test]
fn a_sorted_and_searched_list_acts_on_the_row_that_was_clicked() {
    let mut h = library_page();
    type_into(&mut h, library::SEARCH, "tormach");
    let shown = |h: &H| {
        let view = h.state().state.machines_pane.rows.view();
        view.groups.iter().flat_map(|g| g.rows.iter().map(|r| r.key.clone())).collect::<Vec<_>>()
    };
    let listed = shown(&h);
    assert!(listed.len() > 3 && listed.iter().all(|k| k.contains("Tormach")), "{listed:?}");
    for _ in 0..2 {
        let at = h.get_by_role_and_label(Role::Button, "Name").rect().center();
        click_steps(&mut h, at);
    }
    let sorted = shown(&h);
    assert_ne!(sorted, listed, "Z to A");
    for key in &sorted {
        click_label(&mut h, key);
        let p = &h.state().state.machines_pane;
        let e = p.selected.and_then(|i| p.list.as_ref()?.get(i)).expect("the click selects");
        assert_eq!(&row_label(e), key, "the click selects its own row");
    }
    let last = selected(&h).expect("a selection");
    act(&mut h, "Use for Setup1");
    assert_eq!(mounted(&h), camcraft_app::posting::builtin_path(&last), "the command took the selected machine");
}

/// A search, a source, or a closed group that hides the selected machine
/// drops the selection, so no hidden machine is the target of an action.
#[test]
fn a_hidden_selection_is_dropped_and_its_actions_shut() {
    let hide: [fn(&mut H); 3] = [
        |h| type_into(h, library::SEARCH, "lathe"),
        |h| h.get_by_role_and_label(Role::Button, "My machines").click(),
        |h| {
            let at = h.get_by_role_and_label(Role::DisclosureTriangle, "Mill").rect().center();
            click_steps(h, at);
        },
    ];
    for (i, hide) in hide.into_iter().enumerate() {
        let mut h = library_page();
        click_machine(&mut h, "Haas DM-1");
        assert_eq!(selected(&h).as_deref(), Some("Haas DM-1"));
        assert!(!off(&h, "Use for Setup1") && !off(&h, "Duplicate") && !off(&h, "Edit machine"));
        if i == 2 {
            h.get_by_role_and_label(Role::DisclosureTriangle, "Mill").scroll_to_me();
            h.run_steps(10);
        }
        hide(&mut h);
        h.run_steps(3);
        assert_eq!(selected(&h), None, "way {i} drops it");
        assert!(off(&h, "Use for Setup1") && off(&h, "Duplicate") && off(&h, "Edit machine"), "way {i}");
    }
}

/// A catalogue that is read again can list its machines at other places: the
/// selection follows its machine.
#[test]
fn a_new_read_of_the_catalogue_keeps_the_selected_machine() {
    let dir = user_dir("library_reread");
    let mill = |model: &str| {
        format!(
            r#"{{ "general": {{ "model": "{model}", "kind": "mill" }}, "kinematics": {{ "default": {{ "units": {{ "length": "mm" }}, "parts": [
            {{ "name": "X", "type": "linear" }}, {{ "name": "Y", "type": "linear" }}, {{ "name": "Z", "type": "linear" }} ] }} }} }}"#
        )
    };
    std::fs::write(dir.join("m.mch"), mill("SHOP M")).expect("write");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    click_machine(&mut h, "SHOP M");
    let before = h.state().state.machines_pane.selected;
    std::fs::write(dir.join("a.mch"), mill("SHOP A")).expect("write");
    act(&mut h, "Refresh");
    assert_ne!(h.state().state.machines_pane.selected, before, "the catalogue moved it");
    assert_eq!(selected(&h).as_deref(), Some("SHOP M"));
    std::fs::remove_file(dir.join("m.mch")).expect("remove");
    act(&mut h, "Refresh");
    assert_eq!(selected(&h), None, "a machine that is gone is not replaced by its neighbour");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A refused machine that is only viewed: the window says the state words, the
/// action is shut, and neither the window nor the document's issues name why.
#[test]
fn a_viewed_refused_machine_shows_state_words_only() {
    let dir = user_dir("library_refused");
    std::fs::write(dir.join("broken.mch"), "{}").expect("write");
    let mut h = library_at(Vec2::new(1280.0, 720.0), Some(dir.clone()));
    open_groups(&mut h);
    h.run_steps(2);
    let bad = h.state().state.machines_pane.list.as_ref().and_then(|l| l.iter().find(|e| !e.is_valid()).cloned()).expect("listed");
    click_label(&mut h, &row_label(&bad));
    h.get_by_label(crate::egui_app::machines_pane::CANNOT_ASSIGN);
    h.get_by_label(crate::egui_app::machines_pane::VIEWED_HINT);
    h.get_by_label("refused");
    assert!(off(&h, "Use for Setup1"));
    let why = bad.refusals[0].to_string();
    assert_eq!(h.query_all_by_label_contains(&why).count(), 0, "the window prints no reason");
    let rows = crate::egui_app::issues_card::rows::collect(&h.state().state);
    assert!(rows.iter().all(|r| !r.cause.contains(&why)), "viewing is no issue: {rows:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The setup list shows the active setup, which "Use for" writes; a pick
/// activates that setup and takes the window with it.
#[test]
fn the_setup_list_activates_the_picked_setup() {
    let mut h = library_page();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    let active = |h: &H| camcraft_app::setup::active(&h.state().state.world);
    assert_eq!(active(&h).as_deref(), Some("Setup2"));
    h.get_by_role_and_label(Role::Button, "Use for Setup2");
    h.get_by_role_and_label(Role::ComboBox, library::USE_FOR).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Setup1").click();
    h.run_steps(3);
    assert_eq!(active(&h).as_deref(), Some("Setup1"));
    assert_eq!(h.state().state.machines_pane.window.as_deref(), Some("Setup1"));
    h.get_by_role_and_label(Role::Button, "Use for Setup1");
}

/// Escape in the search box ends the search; the next one closes the window.
/// The window opens on the setup's page again.
#[test]
fn escape_clears_the_search_before_it_closes_the_window() {
    let mut h = library_page();
    type_into(&mut h, library::SEARCH, "haas");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    let p = &h.state().state.machines_pane;
    assert!(p.browse.query.is_empty() && p.window.is_some(), "the first press ends the search");
    close_window(&mut h);
    open_window(&mut h, "Setup1");
    assert_eq!(h.state().state.machines_pane.page, Page::Setup);
}

/// A draft opens in the detail's place; the actions that would replace it
/// wait, and the list with "Use for" stays.
#[test]
fn an_open_draft_stands_in_the_details_place_and_shuts_the_file_actions() {
    let mut h = library_page();
    click_machine(&mut h, "Haas DM-1");
    act(&mut h, "Duplicate");
    assert!(h.state().state.machines_pane.editor.is_some());
    assert!(off(&h, "Duplicate") && off(&h, "Edit machine") && !off(&h, "Use for Setup1"));
    assert!(h.get_by_role_and_label(Role::ComboBox, "New...").accesskit_node().is_disabled());
    assert!(h.query_by_label("Valid machine").is_none(), "the editor has the detail's place");
}
