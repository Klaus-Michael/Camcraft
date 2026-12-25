//! Pins found by the mutation runs of the one-row ribbon (flow slice 21): a
//! line that could go while the older tests stayed green.
//! Gate map: covers ui::egui_app::panes::row_plan, ui::egui_app::panes::run.
//! Provenance: our own tests over our own egui ribbon; no HSMWorks material.

use egui::accesskit::Role;

use camcraft_app::machine::Kind;

use crate::ribbon_tabs::families;

use super::panes::{Cmd, RowFacts};
use super::ribbon_kit_row::shell_on;
use super::*;

fn facts(setups: usize) -> RowFacts {
    RowFacts { families: families(Kind::Mill, false, &[]), setup: None, setups }
}

/// The Setup group always has its two buttons, and its menu has a row to
/// make a setup active for each setup, only when there are several.
#[test]
fn the_setup_group_has_its_two_buttons_and_a_row_for_each_setup_only_with_several() {
    for (setups, rows) in [(0, 0), (1, 0), (2, 2), (3, 3)] {
        let groups = panes::left_groups(&facts(setups), &[]);
        let group = groups.first().expect("the Setup group stands first");
        assert_eq!(group.title, "Setup");
        assert_eq!(group.cells, [Cmd::Setups, Cmd::Tools], "{setups} setups");
        let activates = group.menu.iter().filter(|c| matches!(c, Cmd::Activate(_))).count();
        assert_eq!(activates, rows, "{setups} setups");
        assert!(group.menu.starts_with(&[Cmd::Setups, Cmd::Stock, Cmd::Origin, Cmd::Tools]), "{setups} setups");
    }
}

/// The caption of the Setup group names the active setup only when the
/// document has more than one.
#[test]
fn the_setup_caption_names_a_setup_only_when_there_are_several() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    let read = |h: &Harness<'static, ShellUi>| RowFacts::read(&h.state().state);
    assert!(read(&h).setup.is_none(), "no setup");
    for count in [1, 2] {
        h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
        h.run_steps(3);
        let facts = read(&h);
        assert_eq!(facts.setups, count);
        match (count, facts.setup) {
            (1, None) => {}
            (2, Some((name, kind))) => {
                assert_eq!(Some(name), camcraft_app::setup::active(&h.state().state.world), "the active setup");
                assert_eq!(kind, "Milling");
            }
            (n, got) => panic!("{n} setups: caption {got:?}"),
        }
    }
}

/// The Setup button opens the page of the active setup, and the page of the
/// setups when the document has none.
#[test]
fn the_setup_button_opens_the_page_of_the_active_setup() {
    let mut h = shell_on(1366.0, 768.0, Kind::Mill);
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(3);
    let name = camcraft_app::setup::active(&h.state().state.world).expect("a setup");
    h.get_by_role_and_label(Role::Button, "Setup").click();
    h.run_steps(3);
    let target = &h.state().state.ui_target;
    assert!(matches!(target, UiTarget::SetupNode(n, crate::state::SetupPage::Settings) if *n == name), "the page of {name}");
}
