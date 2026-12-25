//! Issue #207: on a fresh install (no pins) every ribbon cell wore its
//! glyph except the operation-section doors and the machine door, so the
//! whole Create run read as text - "missing icons" on Windows and Fedora.
//! Every command of every workspace's catalogue now names a glyph, except
//! the View and Theme submenus (lists captioned by their own words).
//! Provenance: our own tests over our own ribbon.

use super::panes::{Cmd, icon_of, ribbon_plan};
use crate::state::{CommandKind, State};

#[test]
fn every_ribbon_cell_of_every_workspace_wears_a_glyph() {
    for (kind, machine) in [
        (camcraft_app::machine::Kind::Mill, "VMC 3-axis"),
        (camcraft_app::machine::Kind::Lathe, "Lathe"),
        (camcraft_app::machine::Kind::MillTurn, "Mill-turn"),
    ] {
        let mut state = State::new();
        state.pending.push_back(CommandKind::LoadBuiltinMachine(machine.into()));
        state.drain_actions();
        assert_eq!(camcraft_app::machine::kind_of(&state.world), kind, "{machine} mounted");
        for group in ribbon_plan(kind, &[]) {
            for cell in group.cells {
                if matches!(cell, Cmd::View | Cmd::Theme) {
                    continue;
                }
                assert!(
                    icon_of(cell).is_some(),
                    "{machine}: the {:?} cell in '{}' has no glyph",
                    cell,
                    group.title
                );
            }
        }
    }
}
