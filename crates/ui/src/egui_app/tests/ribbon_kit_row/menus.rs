//! #5889 P1: every group's label opens a menu of all its commands, Escape
//! and a pick close it, and a theme with a narrow `cell_w` changes nothing
//! on the kit row (the clamp of #5530 has no code left to panic in).
//! Provenance: our own structural tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::commands::theme_set;
use camcraft_app::operation::Section;
use camcraft_app::schema::ThemeRef;

use super::*;

#[test]
fn a_group_label_opens_its_menu_and_escape_closes_it() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    h.get_by_role_and_label(Role::Button, &panes::group_name("Setup")).click();
    h.run_steps(2);
    let rows = drop_rows(&h);
    let setup: Vec<Cmd> = rows.iter().map(|(c, _)| *c).collect();
    assert_eq!(setup, vec![Cmd::Setups, Cmd::Stock, Cmd::Origin, Cmd::Tools], "the Setup menu lists its group");
    let label = drawn(&h).groups.iter().find(|g| g.title == "Setup").and_then(|g| g.label).expect("the Setup label is drawn");
    assert!(rows.iter().all(|(_, r)| r.top() >= label.bottom()), "the menu opens under its label");
    assert!(h.query_all_by_role(Role::MenuItem).count() >= 4, "its rows are menu items");
    let (first, name) = (rows[0].1, label.center().x);
    assert!(first.left() <= name && name <= first.right(), "the menu {first:?} hangs under the name at {name}");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.query_all_by_role(Role::MenuItem).count(), 0, "Escape closes the menu");
    // A family's menu is the document door state.
    h.get_by_role_and_label(Role::Button, &panes::group_name("2D")).click();
    h.run_steps(2);
    assert_eq!(h.state().state.ribbon_more, Some(Section::Mill2D));
    let kinds: Vec<Cmd> = drop_rows(&h).iter().map(|(c, _)| *c).collect();
    assert_eq!(kinds.len(), 13, "the 2D menu lists every kind, drawn or not: {kinds:?}");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().state.ribbon_more, None, "Escape closes the 2D menu");
}

/// "More" opens the kinds of its family that have no button in the row,
/// under the button itself; with the row they are the whole family. A second
/// click closes it, and a pick makes the operation.
#[test]
fn more_opens_the_rest_of_the_family_under_the_button() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    let more = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(Role::Button, "More 2D operations").rect();
    let at = more(&h);
    h.get_by_role_and_label(Role::Button, "More 2D operations").click();
    h.run_steps(2);
    let rows = drop_rows(&h);
    let row = drawn(&h);
    assert!(!rows.is_empty() && rows.iter().all(|(c, _)| !row.cells.iter().any(|x| x.cmd == *c)), "no kind of the row again: {rows:?}");
    let mut family: Vec<Cmd> = row.cells.iter().map(|x| x.cmd).filter(|c| row.groups[1].cmds.contains(c)).collect();
    family.extend(rows.iter().map(|(c, _)| *c));
    assert_eq!(family, row.groups[1].cmds, "the row and More are the whole family, in its order");
    let (_, first) = rows[0];
    assert!((first.left() - at.left()).abs() < 1.0, "the list {first:?} hangs under More {at:?}");
    assert!(first.top() >= drawn(&h).groups[1].label.expect("the 2D label").bottom(), "below the row");
    h.get_by_role_and_label(Role::Button, "More 2D operations").click();
    h.run_steps(2);
    assert_eq!(h.state().state.ribbon_more, None, "a second click closes it");
    h.get_by_role_and_label(Role::Button, "More 2D operations").click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "V-Carve").click();
    h.run_steps(2);
    assert_eq!(h.state().state.ribbon_more, None, "a pick closes it");
}

#[test]
fn a_fixed_menu_row_runs_its_command_and_closes() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    h.get_by_role_and_label(Role::Button, &panes::group_name("Setup")).click();
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "Tools").click();
    h.run_steps(2);
    assert!(h.state().state.tool_library.is_some(), "the row opened the Tool library");
    assert_eq!(h.query_all_by_role(Role::MenuItem).count(), 0, "the menu closed");
}

#[test]
fn the_2d_menu_holds_every_kind_at_every_width() {
    let all = crate::ribbon_tabs::kinds_of(Section::Mill2D, Kind::Mill, &[]);
    for w in [2400.0, 1280.0, 900.0, 600.0] {
        let mut h = shell_on(w, 720.0, Kind::Mill);
        let row = drawn(&h);
        let two_d = row.groups.iter().find(|g| g.title == "2D").expect("a 2D group");
        assert!(two_d.label.is_some(), "the 2D group stands on the row at {w}");
        if w >= 2400.0 {
            assert_eq!(two_d.shown, all.len(), "a wide row shows every kind at {w}");
        }
        h.state_mut().state.ribbon_more = Some(Section::Mill2D);
        h.run_steps(2);
        let reach: Vec<usize> = drop_rows(&h).iter().filter_map(|(c, _)| if let Cmd::Create(i) = c { Some(*i) } else { None }).collect();
        assert_eq!(reach, all, "every kind once in the menu at {w}");
    }
}

#[test]
fn a_theme_with_a_narrow_cell_width_draws_the_row() {
    // The theme table is shared by every frame: hold the theme lock.
    let _g = snapshot_guard();
    let json = r#"{
        "format": "camcraft-theme/1",
        "descriptor": { "name": "Narrow Cells" },
        "base": "dark",
        "geometry": { "cell_w": 24.0, "cell_h": 24.0, "glyph_px": 8.0 }
    }"#;
    let dir = std::env::temp_dir().join(format!("camcraft_cell24_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create test theme dir");
    let path = dir.join("narrow.json");
    std::fs::write(&path, json).expect("write test theme file");
    let mut h = shell_on(1024.0, 640.0, Kind::Mill);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::File(path.to_string_lossy().into_owned()));
    h.run_steps(3);
    assert!((theme::current().cell_w - 24.0).abs() < f32::EPSILON, "the narrow theme is active");
    let row = drawn(&h);
    assert!(!row.cells.is_empty(), "the row draws its buttons");
    for cell in &row.cells {
        assert!(cell.rect.width() >= panes::BUTTON_MIN_W - 0.5, "{:?}: the kit's size, not cell_w", cell.cmd);
    }
    assert!(unreachable(&h, &row).is_empty());
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
    h.run_steps(2);
    theme::set_current(&theme::Tokens::DARK);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_group_menu_lists_its_group() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    for g in drawn(&h).groups {
        h.get_by_role_and_label(Role::Button, &panes::group_name(g.title)).click();
        h.run_steps(2);
        let rows: Vec<Cmd> = drop_rows(&h).iter().map(|(c, _)| *c).collect();
        assert_eq!(rows, g.cmds, "the {} menu lists its group", g.title);
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
}

/// The menu half of Generate has the other ways to generate; a pick of a
/// row runs its command (flow v1 2.2).
#[test]
fn the_generate_button_has_a_menu_half() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    h.get_by_role_and_label(Role::Button, panes::GENERATE_MENU_NAME).click();
    assert!(super::super::menu_acts::run_until(&mut h, |h| h.query_by_role_and_label(Role::Button, "Regenerate all").is_some()), "the menu shows");
    assert!(h.get_by_role_and_label(Role::Button, "Regenerate stale").accesskit_node().is_disabled(), "nothing is stale");
    let before = h.state().state.history.done_len();
    h.get_by_role_and_label(Role::Button, "Regenerate all").click();
    h.run_steps(3);
    h.state_mut().state.settle();
    assert_eq!(h.state().state.history.done_len(), before + 1, "{}", h.state().state.status);
}

#[test]
fn the_more_menu_lists_every_hidden_group() {
    // #5493: a window too narrow for the groups puts the last ones in "»";
    // the submenu of each hidden group lists all of that group.
    let mut h = shell_on(480.0, 640.0, Kind::Mill);
    let row = drawn(&h);
    assert!(row.more, "a group is in the » menu at 480 points");
    let hidden: Vec<(&str, Vec<Cmd>)> = row.groups.iter().filter(|g| g.rect.is_none()).map(|g| (g.title, g.cmds.clone())).collect();
    // Flow slice 20: the pinned Run group (with Post) is never in the » menu.
    assert!(hidden.iter().all(|(_, c)| !c.contains(&Cmd::Post)), "Post stays on the row: {hidden:?}");
    for (title, cmds) in &hidden {
        h.get_by_role_and_label(Role::Button, "\u{bb}").click();
        h.run_steps(2);
        h.get_all_by_role_and_label(Role::Button, title).last().expect("the » menu lists the group").hover();
        h.run_steps(3);
        for c in cmds {
            let label = panes::row_text(*c, &h.state().state);
            assert!(h.query_all_by_role_and_label(Role::Button, &label).count() > 0, "the {title} submenu lists {label}");
        }
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
    }
    // Not clicked through: at this width a click on a flyout row does not
    // register in the harness (the flyout opens at the window's right edge).
}
