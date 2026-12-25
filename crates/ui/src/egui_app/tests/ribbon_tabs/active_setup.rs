//! #8256: the ribbon tabs, the Operations menu, the command search and the
//! button gates speak of the machine of the ACTIVE setup, not of the first.
//! Gate map: covers ui::egui_app::panes::mode_tabs, ui::egui_app::panes::gates, ui::egui_app::panes::menu_bar, ui::egui_app::panes::app_bar_row, ui::egui_app::panes::ribbon_search, app::part_in_spindle.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use camcraft_app::machine::{Kind, kind_of_setup};
use camcraft_app::operation::{OpType, Section};
use egui::accesskit::Role;

use crate::egui_app::setup_pages;
use crate::ribbon_tabs::section_word;
use crate::state::SetupPage;

use super::*;

type H = Harness<'static, ShellUi>;

/// A document whose Setup1 and Setup2 each mount their own machine, with
/// Setup1 active (#8256).
fn two_machines(first: &str, second: &str, tools: &[&str]) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    for k in [
        CommandKind::CreateSetup { name: None, datum_from: None },
        CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) },
        CommandKind::LoadBuiltinMachine(second.into()),
        CommandKind::ActivateSetup(Some("Setup1".into())),
        CommandKind::LoadBuiltinMachine(first.into()),
    ] {
        h.state_mut().state.pending.push_back(k);
        h.state_mut().state.drain_actions();
    }
    rack(&mut h.state_mut().state, tools);
    h.run_steps(3);
    let kind = |name: &str| kind_of_setup(&h.state().state.world, Some(name));
    let want = |m: &str| match m {
        "Lathe" => Kind::Lathe,
        "Sodick ALC400G" => Kind::WireEdm,
        _ => Kind::Mill,
    };
    assert_eq!((kind("Setup1"), kind("Setup2")), (want(first), want(second)), "the input state");
    h
}

/// Make `name` active with the radio on its Settings page.
fn activate(h: &mut H, name: &str) {
    h.state_mut().state.ui_target = UiTarget::SetupNode(name.into(), SetupPage::Settings);
    h.run_steps(3);
    h.get_by_label(setup_pages::ACTIVE_SETUP_LABEL).click();
    h.run_steps(4);
    assert_eq!(camcraft_app::setup::active(&h.state().state.world).as_deref(), Some(name));
}

/// The tabs and command search offer the kinds of `yes`, and none of `no`.
/// Stage five removes the old Operations menu and its More overflow.
fn offers(h: &mut H, yes: Section, no: Section) {
    let tab = |h: &H, s| h.query_by_role_and_label(Role::Tab, section_word(s)).is_some();
    assert!(tab(h, yes) && !tab(h, no), "the tabs offer {yes:?}, not {no:?}");
    for i in yes.kinds() {
        assert!(!panes::tip_of(Cmd::Create(i), &h.state().state).contains("do not drive"), "the tip of kind {i}");
    }
    let to_machine = |s: Section| s.kinds().into_iter().filter(|i| panes::gate_route(Cmd::Create(*i), &h.state().state) == Some(panes::GateRoute::Machine)).count();
    assert!(to_machine(yes) == 0 && to_machine(no) > 0, "a dark {no:?} button leads to the machine list, a {yes:?} one does not");
    for (s, listed) in [(yes, true), (no, false)] {
        let all = s.kinds();
        let hits = panes::search_hits(&h.state().state, s.label());
        assert_eq!(hits.iter().any(|x| matches!(x.cmd, Cmd::Create(i) if all.contains(&i))), listed, "search {s:?}");
    }
    for width in [1366.0, 420.0] {
        h.set_size(Vec2::new(width, 768.0));
        h.run_steps(4);
        assert!(h.query_by_role_and_label(Role::Button, "Operations menu").is_none(), "{width}: the old menu is gone");
        assert!(!h.query_all_by_role_and_label(Role::Button, "More").any(|n| n.rect().top() < 40.0), "{width}: no top-bar More");
        assert!(tab(h, yes) && !tab(h, no), "{width}: the ribbon tabs still follow the active setup");
    }
    h.set_size(Vec2::new(1366.0, 768.0));
    h.run_steps(4);
}

/// Click `button` on the tab of `section`; the setups of the operations of kind `ty`.
fn create(h: &mut H, section: Section, button: &str, ty: OpType) -> Vec<Option<String>> {
    h.get_by_role_and_label(Role::Tab, section_word(section)).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, button).click();
    h.run_steps(4);
    let world = &h.state().state.world;
    let ops = camcraft_app::setup::operation_order(world).into_iter().filter_map(|(_, e)| model::operation_of(world, &e));
    ops.filter(|op| op.params.kind() == ty).map(|op| op.setup).collect()
}

/// #8256: the window offers the kinds of the ACTIVE setup's machine, not of
/// the first setup's, and a click adds the operation to the active setup.
#[test]
fn a_wire_setup_after_a_mill_setup_offers_the_wire_kinds() {
    use Section::{Mill2D, WireEdm};
    let mut h = two_machines("VMC 3-axis", "Sodick ALC400G", &["EDM-W025"]);
    offers(&mut h, Mill2D, WireEdm);
    activate(&mut h, "Setup2");
    offers(&mut h, WireEdm, Mill2D);
    assert_eq!(create(&mut h, WireEdm, "Wire Contour", OpType::WireContour), [Some("Setup2".to_owned())], "{}", *h.state().state.status);
    activate(&mut h, "Setup1");
    offers(&mut h, Mill2D, WireEdm);
}

/// #8256, the reverse direction: a lathe in Setup1 and a mill in Setup2.
#[test]
fn a_mill_setup_after_a_lathe_setup_offers_the_mill_kinds() {
    use Section::{Mill2D, Turning};
    let mut h = two_machines("Lathe", "VMC 3-axis", &["TN-1600-0R8"]);
    offers(&mut h, Turning, Mill2D);
    activate(&mut h, "Setup2");
    offers(&mut h, Mill2D, Turning);
    assert_eq!(create(&mut h, Mill2D, "Pocket", OpType::Pocket), [Some("Setup2".to_owned())], "{}", *h.state().state.status);
    activate(&mut h, "Setup1");
    offers(&mut h, Turning, Mill2D);
}
