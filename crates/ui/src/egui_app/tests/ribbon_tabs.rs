//! Flow slice 21 (flow v1 2.2): the ribbon is one labelled row without
//! tabs. The machine of the active setup decides its families, no command of
//! the old tabs is lost, and the row never follows the selection inside a
//! setup.
//! Gate map: covers ui::egui_app::panes::row_plan, ui::egui_app::panes::mode_button, ui::ribbon_tabs.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use camcraft_app::machine::Kind;
use camcraft_app::operation::{KindInfo, OpType, Section};

use crate::machine_modes::MACHINE_MODES;
use crate::ribbon_tabs::families;

use super::panes::{Cmd, RowFacts};
use super::ribbon_kit_row::{drawn, shell_on};
use super::*;

mod active_setup;

/// The commands of the row on `kind`: the menus of all its groups.
fn reach(kind: Kind, turns: bool) -> Vec<Cmd> {
    let facts = RowFacts { families: families(kind, turns, &[]), setup: None, setups: 1 };
    let mut plan = panes::left_groups(&facts, &[]);
    plan.push(panes::run_group());
    plan.into_iter().flat_map(|g| g.menu).collect()
}

/// Every command of the ribbon before (`ribbon_plan`: the file, setup,
/// edit, inspect and view commands and every kind) has a place now: in the
/// row, or in a menu of the application bar. The commands that left the row
/// are named here one by one, with their menu.
#[test]
fn every_command_of_the_old_ribbon_has_a_place() {
    use panes::Menu;
    let moved = [
        (Cmd::New, Menu::File),
        (Cmd::Project, Menu::File),
        (Cmd::Model, Menu::File),
        (Cmd::Save, Menu::File),
        (Cmd::SaveAs, Menu::File),
        (Cmd::Undo, Menu::Edit),
        (Cmd::Redo, Menu::Edit),
        (Cmd::Delete, Menu::Edit),
        (Cmd::Frame, Menu::View),
        (Cmd::View, Menu::View),
        (Cmd::Theme, Menu::View),
        (Cmd::Paths, Menu::Operation),
    ];
    for (kind, caption, _) in MACHINE_MODES {
        let row = reach(kind, true);
        for c in panes::ribbon_plan(kind, &[]).into_iter().flat_map(|g| g.cells) {
            match moved.iter().find(|(m, _)| *m == c) {
                Some((_, menu)) => {
                    assert!(!row.contains(&c), "{caption}: {c:?} left the row");
                    assert!(panes::menu_rows(*menu).iter().any(|r| r.cmd == c), "{caption}: {c:?} is in the {} menu", menu.title());
                }
                None => assert!(row.contains(&c), "{caption}: {c:?} is lost"),
            }
        }
        // Each kind stands once.
        let mut kinds: Vec<usize> = row.iter().filter_map(|c| if let Cmd::Create(i) = c { Some(*i) } else { None }).collect();
        let n = kinds.len();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), n, "{caption}: a kind stands twice");
    }
}

/// A kind that the row leaves out for want of a rotary axis is still in the
/// Operations menu and in the command search.
#[test]
fn a_kind_that_is_not_in_the_row_is_in_the_operations_menu_and_the_search() {
    let h = shell_on(1366.0, 768.0, Kind::Mill);
    let st = &h.state().state;
    let row = reach(Kind::Mill, false);
    let menu = panes::menu_cmds(Kind::Mill);
    let mut left_out = 0;
    for (i, k) in KindInfo::ALL.iter().enumerate().filter(|(_, k)| k.admits(Kind::Mill)) {
        let c = Cmd::Create(i);
        assert!(menu.contains(&c), "{} is in the Operations menu", k.label);
        assert!(panes::search_hits(st, k.label).iter().any(|x| x.cmd == c), "the search finds {}", k.label);
        if !row.contains(&c) {
            assert_eq!(k.section, Section::MultiAxis, "{}", k.label);
            left_out += 1;
        }
    }
    assert!(left_out > 0, "a 3-axis row has no multi-axis kinds");
}

/// Mount the shipped machine `name` through the command queue.
fn mount(h: &mut Harness<'static, ShellUi>, name: &str) {
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(name.to_owned()));
    h.run_steps(3);
    let (_, m) = camcraft_app::machine::of(&h.state().state.world);
    assert!(m.is_some(), "{name} is mounted: {}", h.state().state.status);
}

fn titles(h: &Harness<'static, ShellUi>) -> Vec<&'static str> {
    drawn(h).groups.iter().map(|g| g.title).collect()
}

/// The families follow the machine: a document without one and a 3-axis mill
/// show the same row; a machine with a rotary axis adds Multi-axis.
#[test]
fn the_families_follow_the_machine() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    let three_axis = ["Setup", "2D", "Drill", "3D", "Probe", "Run"];
    assert_eq!(titles(&h), three_axis, "a document without a machine");
    mount(&mut h, "VMC 3-axis");
    assert_eq!(titles(&h), three_axis);
    let rotary = camcraft_app::posting::MACHINES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| {
            let mut s = State::new();
            s.pending.push_back(CommandKind::LoadBuiltinMachine((*name).to_owned()));
            s.drain_actions();
            camcraft_app::machine::kind_of(&s.world) == Kind::Mill && camcraft_app::setup_mount::has_rotary(&s.world, None)
        })
        .expect("a shipped mill with a rotary axis");
    mount(&mut h, rotary);
    assert_eq!(titles(&h), ["Setup", "2D", "Drill", "3D", "Multi-axis", "Probe", "Run"], "{rotary}");
    let h = shell_on(1366.0, 768.0, Kind::WireEdm);
    assert_eq!(titles(&h), ["Setup", "Wire EDM", "Run"]);
    let h = shell_on(1366.0, 768.0, Kind::Lathe);
    assert_eq!(titles(&h), ["Setup", "Turning", "Drill", "Run"]);
}

/// The row does not follow the selection: with the setup, an operation or
/// nothing selected, each button stands at the same place.
#[test]
fn the_row_does_not_follow_the_selection() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    let cells = |h: &Harness<'static, ShellUi>| drawn(h).cells.iter().map(|c| (c.cmd, c.rect)).collect::<Vec<_>>();
    let before = cells(&h);
    h.get_by_label("Browser: Contour1").click();
    h.run_steps(3);
    assert_eq!(cells(&h), before, "an operation is selected");
    h.get_by_role_and_label(Role::Button, "Setup").click();
    h.run_steps(3);
    assert_eq!(cells(&h), before, "the setups are selected");
    assert!(matches!(h.state().state.ui_target, UiTarget::Setups), "this document names no setup");
}

/// Face, then Drill, then Pocket: one click each, no tab between them.
#[test]
fn one_click_makes_each_common_kind() {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["DR-0400"]);
    h.set_size(Vec2::new(1366.0, 768.0));
    h.run();
    for (kind, name) in [(OpType::Face, "Face1"), (OpType::Drill, "Drill1"), (OpType::Pocket, "2D Pocket1")] {
        let at = drawn(&h).cells.iter().find(|c| c.cmd == Cmd::Create(kind.ordinal())).expect("the kind is in the row").rect.center();
        set_pos(&mut h, at);
        button_at(&mut h, egui::PointerButton::Primary, at, true);
        button_at(&mut h, egui::PointerButton::Primary, at, false);
        h.run_steps(3);
        assert!(model::find_by_name(&h.state().state.world, name).is_some(), "{name}: {}", h.state().state.status);
    }
}

/// With two setups the Setup group says which one is active and its machine
/// kind, and its menu activates the other one (flow v2 4.2, V6).
#[test]
fn the_setup_group_names_the_active_setup_and_its_menu_changes_it() {
    let mut h = shell_harness();
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        h.run_steps(2);
    }
    let names = camcraft_app::setup::names(&h.state().state.world);
    assert!(names.len() >= 2, "{names:?}");
    let active = |h: &Harness<'static, ShellUi>| camcraft_app::setup::active(&h.state().state.world).expect("an active setup");
    let painted = |h: &Harness<'static, ShellUi>, want: &str| super::structural::painted(h).iter().any(|(t, _)| t == want);
    let now = active(&h);
    assert!(painted(&h, &format!("{now} \u{b7} Milling")), "the caption names {now}");
    let other = names.iter().find(|n| **n != now).expect("another setup").clone();
    h.get_by_role_and_label(Role::Button, &panes::group_name("Setup")).click();
    h.run_steps(2);
    let row = |h: &Harness<'static, ShellUi>, n: &str| h.get_by_role_and_label(Role::MenuItem, n).accesskit_node().toggled();
    assert_eq!(row(&h, &now), Some(egui::accesskit::Toggled::True), "the active setup is marked");
    h.get_by_role_and_label(Role::MenuItem, &other).click();
    h.run_steps(3);
    assert_eq!(active(&h), other);
    assert!(painted(&h, &format!("{other} \u{b7} Milling")), "the caption follows");
}

/// Flow v2 4.2: the ribbon and the menus speak of the machine of the ACTIVE
/// setup. With a mill in Setup1 and a wire EDM machine in Setup2,
/// Setup2 as the active setup shows the wire kinds and a click on Wire Contour
/// lands in it; with Setup1 active the mill kinds are back.
#[test]
fn a_setup_on_another_machine_gets_its_own_kinds_and_operations() {
    use camcraft_app::{model, setup};
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    for k in [
        CommandKind::CreateSetup { name: None, datum_from: None },
        CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) },
        CommandKind::LoadBuiltinMachine("Sodick ALC400G".into()),
        CommandKind::ActivateSetup(Some("Setup1".into())),
    ] {
        h.state_mut().state.run(k);
    }
    rack(&mut h.state_mut().state, &["EDM-W025"]);
    h.run_steps(3);
    let kind = |h: &Harness<'static, ShellUi>, name: &str| camcraft_app::machine::kind_of_setup(&h.state().state.world, Some(name));
    assert_eq!((kind(&h, "Setup1"), kind(&h, "Setup2")), (Kind::Mill, Kind::WireEdm));
    let has = |h: &Harness<'static, ShellUi>, family: &str| h.query_by_role_and_label(Role::Button, &panes::group_name(family)).is_some();
    let make_active = |h: &mut Harness<'static, ShellUi>, name: &str| {
        h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(name.to_owned())));
        h.run_steps(4);
        assert_eq!(setup::active(&h.state().state.world).as_deref(), Some(name));
    };
    assert!(has(&h, "2D") && !has(&h, "Wire EDM"), "Setup1 is active: the mill kinds");

    make_active(&mut h, "Setup2");
    assert!(has(&h, "Wire EDM") && !has(&h, "2D"), "Setup2 is active: the wire kinds");
    h.get_by_role_and_label(Role::Button, "Wire Contour").click();
    h.run_steps(4);
    let state = &h.state().state;
    let wire: Vec<Option<String>> = setup::operation_order(&state.world)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(&state.world, &e))
        .filter(|op| op.params.kind() == OpType::WireContour)
        .map(|op| op.setup)
        .collect();
    assert_eq!(wire, [Some("Setup2".to_owned())], "{}", *state.status);

    make_active(&mut h, "Setup1");
    assert!(has(&h, "2D") && has(&h, "3D") && !has(&h, "Wire EDM"), "the mill kinds are back");
}

/// The row reads the active setup, never the first one: Setup1 on a mill
/// with a rotary axis, Setup2 on a wire EDM machine. An active setup
/// brings the families of its own machine.
#[test]
fn the_families_are_those_of_the_active_setup() {
    let mut h = shell_harness();
    h.set_size(Vec2::new(1366.0, 768.0));
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        h.run_steps(2);
    }
    let names = camcraft_app::setup::names(&h.state().state.world);
    let [first, second] = [names[0].clone(), names[1].clone()];
    for (name, machine) in [(&first, "Tilt-head 5-axis"), (&second, "Sodick ALC400G")] {
        h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(name.clone())));
        h.run_steps(2);
        h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(machine.to_owned()));
        h.run_steps(3);
    }
    let kind = |h: &Harness<'static, ShellUi>, n: &str| camcraft_app::setup_mount::kind_of_setup(&h.state().state.world, Some(n));
    assert_eq!((kind(&h, &first), kind(&h, &second)), (Kind::Mill, Kind::WireEdm), "each setup has its own machine");
    let mill = ["Setup", "2D", "Drill", "3D", "Multi-axis", "Probe", "Run"];
    // The gates read the same machine: no button of the row names another one.
    let fits = |h: &Harness<'static, ShellUi>| {
        for c in drawn(h).cells.iter().filter(|c| matches!(c.cmd, Cmd::Create(_))) {
            let tip = panes::tip_of(c.cmd, &h.state().state);
            assert!(!tip.contains("do not drive it"), "{}: {tip}", panes::text_of(c.cmd));
        }
    };
    for _ in 0..2 {
        h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(second.clone())));
        h.run_steps(3);
        assert_eq!(titles(&h), ["Setup", "Wire EDM", "Run"], "{second} is active");
        fits(&h);
        h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(first.clone())));
        h.run_steps(3);
        assert_eq!(titles(&h), mill, "{first} is active again");
        fits(&h);
    }
}

/// A long setup name is cut with "…"; the machine kind stays whole and the
/// caption stays inside its group.
#[test]
fn a_long_setup_name_leaves_the_machine_kind_whole() {
    let mut h = shell_harness();
    let long = "Second side of the bearing housing";
    for name in ["A", long] {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: Some(name.to_owned()), datum_from: None });
        h.run_steps(2);
    }
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some(long.to_owned())));
    h.run_steps(3);
    let texts = super::structural::painted(&h);
    let (text, at) = texts.iter().find(|(t, _)| t.starts_with("Second side of") && t.ends_with("\u{2026} \u{b7} Milling")).expect("the caption");
    assert!(text.chars().count() < 40);
    let setup = drawn(&h).groups[0].rect.expect("the Setup group");
    assert!(at.x >= setup.left(), "the caption {at:?} stays in {setup:?}");
}

#[test]
fn ribbon_height_and_button_size_come_from_the_kit_tokens() {
    use solidcraft_ui_kit::ribbon as kit;
    let gaps = 2.0 * panes::RIBBON_GAP_Y;
    for t in [theme::Tokens::DARK, theme::Tokens::LIGHT] {
        assert!((t.cell_w - kit::BUTTON_MAX_WIDTH).abs() < f32::EPSILON, "the widest button is the kit's");
        assert!((t.cell_h - kit::BUTTON_HEIGHT).abs() < f32::EPSILON, "the labelled button is the kit's");
        assert!((theme::ribbon_h(&t) - kit::GROUP_HEIGHT).abs() < f32::EPSILON, "the row is the kit's labelled group");
        assert!((panes::ribbon_panel_h(&t, false) - (86.0 + gaps)).abs() < f32::EPSILON, "86 points at each window size");
        assert!((panes::ribbon_panel_h(&t, true) - (t.ribbon_tab_h + gaps)).abs() < f32::EPSILON, "folded");
    }
    assert!((panes::BUTTON_MIN_W - kit::BUTTON_MIN_WIDTH).abs() < f32::EPSILON, "the narrowest button is the kit's");
}

/// A shell with the machine type button on (43c: it is a preference).
fn with_mode_button() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.session_prefs.library.show_machine_type = true;
    h.run();
    h
}

fn press_mode(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME)).click();
}

/// D32: off by default the row has no machine type button; on, it stands
/// left of the Setup group, the row makes room, and its list changes the
/// machine through the question of #5489.
#[test]
fn the_machine_type_button_stands_left_of_the_setup_group() {
    let h = shell_on(1366.0, 768.0, Kind::Mill);
    assert!(h.query_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME)).is_none(), "off by default");
    let mut h = with_mode_button();
    let button = h.get_by_role_and_label(Role::Button, &format!("{}: Milling", panes::MODE_NAME)).rect();
    let row = drawn(&h);
    let first = row.groups[0].rect.expect("the Setup group");
    assert_eq!(row.groups[0].title, "Setup");
    assert!(button.right() <= first.left(), "{button:?} left of {first:?}");
    assert!(!row.more, "no group leaves the row for it");
    press_mode(&mut h);
    h.run_steps(2);
    h.get_by_role_and_label(Role::MenuItem, "Turning").click();
    h.run_steps(3);
    // #5489: the seed has Contour1, so the row asks before it mounts.
    h.get_by_label("Switch").click();
    h.run_steps(3);
    assert_eq!(camcraft_app::machine::kind_of(&h.state().state.world), Kind::Lathe);
    assert_eq!(titles(&h), ["Setup", "Turning", "Drill", "Run"], "the lathe has no 3D family");
}

#[test]
fn the_mode_list_closes_on_escape() {
    let mut h = with_mode_button();
    press_mode(&mut h);
    h.run_steps(3);
    assert!(h.state().state.ribbon_view.mode_open);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.ribbon_view.mode_open, "Escape closes the mode list");
    assert_eq!(camcraft_app::machine::kind_of(&h.state().state.world), Kind::Mill, "Escape switches nothing");
}

#[test]
fn arrow_keys_move_through_the_mode_list_rows() {
    let mut h = with_mode_button();
    press_mode(&mut h);
    h.run_steps(4);
    let first = MACHINE_MODES[0].1;
    let second = MACHINE_MODES[1].1;
    let focused = |h: &Harness<'static, ShellUi>, label: &str| h.get_by_role_and_label(Role::MenuItem, label).accesskit_node().is_focused();
    assert!(focused(&h, first), "the focus starts on the row of the current mode");
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(3);
    assert!(focused(&h, second), "Down moves to the next row");
    h.key_press(egui::Key::ArrowUp);
    h.run_steps(3);
    assert!(focused(&h, first), "Up moves back");
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(3);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert!(!h.state().state.ribbon_view.mode_open, "Enter on a row picks it and closes the list");
}
