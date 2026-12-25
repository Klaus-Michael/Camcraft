//! #4484: the one command table. The ribbon and the menu bar list the same
//! command ids, each command has a label, a tip and an enabled rule, no two
//! commands share a shortcut, and the menu rows run the actions layer. The
//! menu bar's named layout test is here too (#1953).
//! Gate map: covers ui::egui_app::panes, ui::egui_app::shell.
//! Provenance: our own tests over our own command table; no HSMWorks
//! material involved.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use super::*;

type H = Harness<'static, ShellUi>;

fn kinds() -> Vec<camcraft_app::machine::Kind> {
    crate::machine_modes::MACHINE_MODES.iter().map(|(k, _, _)| *k).collect()
}

fn ids(cmds: &[Cmd]) -> BTreeSet<String> {
    cmds.iter().map(|c| panes::id_of(*c)).collect()
}

/// The menu bar shows every ribbon command, on every machine, and with no
/// pins the two lists differ only by the table's menu-only rows.
#[test]
fn ribbon_and_menu_bar_list_the_same_command_ids() {
    let menu_only: BTreeSet<String> = panes::TABLE
        .iter()
        .filter(|r| r.ribbon.is_none() && r.menu.is_some())
        .map(|r| r.id.to_owned())
        .collect();
    assert!(!menu_only.is_empty());
    for machine in kinds() {
        let menu = ids(&panes::menu_cmds(machine));
        let ribbon = ids(&panes::ribbon_cmds(machine, &[]));
        let extra: BTreeSet<String> = menu.difference(&ribbon).cloned().collect();
        assert_eq!(extra, menu_only, "{}: menu-only commands", machine.word());
        let missing: Vec<&String> = ribbon.difference(&menu).collect();
        assert!(missing.is_empty(), "{}: ribbon commands not in the menu: {missing:?}", machine.word());
        // Pins move a kind onto the bar; the menu still lists it.
        let pinned = ids(&panes::ribbon_cmds(machine, &[0, 2, 5]));
        let lost: Vec<&String> = pinned.difference(&menu).collect();
        assert!(lost.is_empty(), "{}: pinned commands not in the menu: {lost:?}", machine.word());
    }
}

/// Each command has a unique id, a label, a tip and an enabled rule; each
/// ribbon command is also on a menu.
#[test]
fn every_command_has_a_label_a_tip_and_an_enabled_rule() {
    let h = shell_harness();
    let state = &h.state().state;
    let mut seen = BTreeSet::new();
    for r in panes::TABLE {
        assert!(seen.insert(r.id), "two rows have the id {}", r.id);
        assert_eq!(panes::id_of(r.cmd), r.id);
        assert!(!r.label.is_empty(), "{}: no label", r.id);
        assert_eq!(panes::label_of(r.cmd), r.label, "{}: one label", r.id);
        assert!(!panes::tip_of(r.cmd, state).trim().is_empty(), "{}: no tip", r.id);
        let _ = panes::enabled(r.cmd, state);
        if r.ribbon.is_some() {
            assert!(r.menu.is_some(), "{}: on the ribbon but on no menu", r.id);
        }
    }
    let mut all = Vec::new();
    for machine in kinds() {
        all.extend(panes::menu_cmds(machine));
    }
    for c in all {
        assert!(!panes::text_of(c).is_empty(), "{c:?}: no label");
        assert!(!panes::tip_of(c, state).trim().is_empty(), "{c:?}: no tip");
        let _ = panes::enabled(c, state);
    }
}

/// One key press never fires two commands, and each tip names its key.
#[test]
fn no_two_commands_share_a_shortcut() {
    let h = shell_harness();
    let state = &h.state().state;
    let keyed: Vec<_> = panes::TABLE.iter().filter_map(|r| r.key.map(|k| (r, k))).collect();
    assert!(keyed.len() >= 10, "the keyboard layer reads the table");
    for (i, (a, ka)) in keyed.iter().enumerate() {
        for (b, kb) in &keyed[i + 1..] {
            assert!(!ka.overlaps(kb), "{} and {} share the shortcut {}", a.id, b.id, ka.hint());
        }
        assert!(
            panes::tip_of(a.cmd, state).ends_with(&format!("\t{}", ka.hint())),
            "{}: the tip names the key {}",
            a.id,
            ka.hint()
        );
    }
}

/// A disabled menu row says why (the gates without a refusal of their own).
#[test]
fn disabled_menu_rows_give_the_reason() {
    let h = shell_harness();
    let state = &h.state().state;
    assert!(!panes::enabled(Cmd::Redo, state));
    assert_eq!(panes::disabled_reason(Cmd::Redo, state), Some("Nothing to redo"));
    assert!(!panes::enabled(Cmd::Paste, state));
    assert_eq!(panes::disabled_reason(Cmd::Paste, state), Some("Copy an operation first"));
    assert_eq!(panes::disabled_reason(Cmd::Post, state), None, "a live command has no reason");
}

fn open_menu(h: &mut H, title: &str) {
    h.get_by_role_and_label(Role::Button, &format!("{title} menu")).click();
    h.run_steps(2);
}

/// A menu row runs the actions layer: File > Quit queues the same Quit
/// command as the window close button and Ctrl+Q.
#[test]
fn file_menu_quit_runs_the_actions_layer() {
    let mut h = shell_harness();
    h.run();
    open_menu(&mut h, "File");
    h.get_by_role_and_label(Role::Button, "Quit").click();
    h.run_steps(1);
    let st = &h.state().state;
    // The Quit command either waits in the queue, has run, or has asked
    // the unsaved-changes prompt first (#107).
    assert!(
        st.pending.iter().any(|c| matches!(c, CommandKind::Quit)) || st.request_quit || st.unsaved_prompt.is_some(),
        "File > Quit did not reach the Quit command: {:?}",
        st.pending
    );
}

/// The former View and Edit menu commands retain their shared ribbon path.
#[test]
fn view_and_edit_commands_stay_on_the_shared_action_path() {
    let mut h = shell_harness();
    h.run();
    let before = h.state().state.cam.projection;
    panes::run_cmd(Cmd::Projection, &mut h.state_mut().state);
    h.run_steps(2);
    assert_ne!(h.state().state.cam.projection, before, "Toggle projection flips the camera");
    assert!(
        !panes::enabled(Cmd::Paste, &h.state().state),
        "Paste stays disabled with nothing copied"
    );
}

/// A kind indexed under the former Operation menu still creates through the
/// actions layer, like the ribbon's operation cell.
#[test]
fn an_indexed_operation_kind_creates_through_the_actions_layer() {
    let mut h = shell_harness();
    h.run();
    panes::run_cmd(
        Cmd::Create(camcraft_app::operation::OpType::Pocket.ordinal()),
        &mut h.state_mut().state,
    );
    h.run_steps(3);
    let st = &h.state().state;
    assert!(
        model::find_by_name(&st.world, "2D Pocket1").is_some(),
        "the indexed Pocket command did not create (status: {})",
        st.status
    );
}

/// #4498: the menu text of each row. A row that opens a dialog ends with
/// "…"; a row that acts at once does not.
#[test]
fn menu_rows_end_with_an_ellipsis_only_where_they_open_a_dialog() {
    const DIALOG: [&str; 6] =
        ["file.model", "file.project", "file.save_as", "file.post", "file.settings", "operation.apply_cut_recipe"];
    for m in panes::Menu::ALL {
        for r in panes::menu_rows(m) {
            let text = r.menu_label.unwrap_or(r.label);
            assert_eq!(text.ends_with('\u{2026}'), DIALOG.contains(&r.id), "{}: menu text {text:?}", r.id);
            assert!(!r.label.ends_with('\u{2026}') || r.ribbon.is_none(), "{}: the ribbon keeps its short caption", r.id);
        }
    }
}

/// The ids of one menu, one inner list for each group, in menu order.
fn groups(m: panes::Menu) -> Vec<Vec<&'static str>> {
    let mut out: Vec<Vec<&'static str>> = Vec::new();
    let mut last = None;
    for r in panes::menu_rows(m) {
        if last != Some(r.group) {
            out.push(Vec::new());
            last = Some(r.group);
        }
        if let Some(g) = out.last_mut() {
            g.push(r.id);
        }
    }
    out
}

/// #4498: the File and Edit menus list their groups in the stated order.
#[test]
fn file_and_edit_menus_list_their_groups_in_order() {
    assert_eq!(
        groups(panes::Menu::File),
        vec![
            vec!["file.new", "file.project"],
            vec!["file.save", "file.save_as"],
            vec!["file.model"],
            vec!["file.post"],
            vec!["file.settings"],
            vec!["file.quit"],
        ]
    );
    assert_eq!(
        groups(panes::Menu::Edit),
        vec![vec!["edit.undo", "edit.redo"], vec!["edit.copy", "edit.paste", "edit.delete"]]
    );
    assert_eq!(
        groups(panes::Menu::View),
        vec![
            vec!["view.panels", "view.theme"],
            vec!["inspect.frame", "view.projection", "view.measure"],
            vec!["view.front", "view.back", "view.left", "view.right", "view.top", "view.bottom", "view.iso"],
            vec!["view.orbit", "view.pan", "view.zoom", "view.wireframe"],
        ]
    );
    // The section submenus sit between group 0 and Generate (menu_body).
    assert_eq!(
        groups(panes::Menu::Operation),
        vec![
            vec!["setup.setups", "setup.stock", "setup.origin"],
            vec!["operation.run", "operation.regenerate_stale", "operation.regenerate_all", "operation.apply_cut_recipe"],
            vec!["inspect.simulate", "inspect.paths", "inspect.deviate"],
        ]
    );
    assert_eq!(groups(panes::Menu::Window), vec![vec!["setup.tools"]]);
}

/// #7030: File shows the dialog rows with "…"; the command that makes a
/// toolpath remains "Generate" in the ribbon and command index.
#[test]
fn file_menu_text_and_generate_in_ribbon_and_menu() {
    let mut h = shell_harness();
    h.run();
    // #5500: Generate stands on the operation tabs.
    panes::select_tab(&mut h.state_mut().state, crate::ribbon_tabs::WorkTab::Ops(camcraft_app::operation::Section::Mill2D));
    h.run_steps(2);
    assert_eq!(panes::text_of(Cmd::Run), "Generate", "the ribbon's word");
    assert_eq!(h.query_all_by_role_and_label(Role::Button, panes::GENERATE_NAME).count(), 1, "the ribbon cell");
    assert!(h.query_by_role_and_label(Role::Button, "Run").is_none(), "no cell says Run");
    open_menu(&mut h, "File");
    for row in ["Open\u{2026}", "Save As\u{2026}", "Import model\u{2026}", "Post\u{2026}", "Settings\u{2026}", "Quit"] {
        assert!(h.query_by_role_and_label(Role::Button, row).is_some(), "File menu row {row:?}");
    }
    assert!(
        panes::menu_rows(panes::Menu::Operation)
            .iter()
            .any(|row| row.cmd == Cmd::Run),
        "Generate remains in the command index"
    );
}

/// #1953: File sits in the 34-point application bar and the ribbon starts
/// below it.
#[test]
fn layout_window_menu_bar() {
    let mut h = shell_harness();
    h.run_steps(3);
    let bar_h = panes::menu_bar_h(&theme::current());
    let r = h.get_by_role_and_label(Role::Button, panes::FILE_MENU).rect();
    let bar = egui::Rect::from_min_max(
        egui::pos2(r.left(), 8.0),
        egui::pos2(r.right(), 8.0 + bar_h),
    );
    assert!(r.center().y >= bar.top() && r.center().y <= bar.bottom(), "File leaves the bar");
    assert!(
        r.intersect(bar).height() >= bar_h.min(18.0) - 0.5,
        "File is too short"
    );
    for title in ["Edit", "View", "Operations", "Window"] {
        assert!(
            h.query_by_role_and_label(Role::Button, &format!("{title} menu")).is_none(),
            "{title} is not a title-bar menu"
        );
    }
    let bottom = bar.bottom();
    for cell in ["New", "Save", "Undo", "Tools"] {
        let r = h.get_by_role_and_label(Role::Button, cell).rect();
        assert!(r.top() >= bottom, "ribbon cell {cell} {r:?} must sit under the menu bar");
    }
    let tab = h.get_by_role_and_label(Role::Tab, "Setup").rect();
    assert!(tab.top() >= bottom - 1.0, "the workspace tabs {tab:?} sit under the menu bar");
}
