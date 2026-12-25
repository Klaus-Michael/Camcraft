//! The 2D Offset's and the Circular's Start point and Exit point groups (#3325): typed in
//! model X and Y or clicked in the viewport; Apply commits the draft
//! through the undoable command.
//!
//! Provenance: our own pick rows (`start_exit_rows`); no vendor material.

use camcraft_app::operation::OpParams;
use camcraft_app::units::Unit;
use egui::Ui;

use super::start_exit_rows::{EXIT_GROUP, START_GROUP, PickGroup, typed_group};
use crate::start_exit_pick::StartExitRole;

/// Both groups for a 2D Offset draft, the Start point group alone for a
/// 2D Adaptive draft (#3327); nothing for another kind.
pub(super) fn offset_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    if let OpParams::Adaptive2D { picks, .. } = params {
        typed_group(
            ui,
            u,
            START_GROUP,
            ["Start point stated", "Start X", "Start Y", "Clear start"],
            PickGroup {
                says: "the helix or the dive of each level goes down at this point; a point outside the area the tool centre can reach, or one that the entry or the plan cannot hold, is refused by name",
                seed: None,
                automatic: None,
            },
            Some((StartExitRole::Start, "click the part or the stock in the viewport, inside the region")),
            &mut picks.start,
        );
        return;
    }
    let OpParams::Offset2D { picks, .. } = params else { return };
    let start = ["Start point stated", "Start X", "Start Y", "Clear start"];
    let exit = ["Exit point stated", "Exit X", "Exit Y", "Clear exit"];
    let help = "click the part or the stock in the viewport, on or beside the ring";
    typed_group(
        ui,
        u,
        START_GROUP,
        start,
        PickGroup {
            says: "each level's first ring starts and descends nearest this point; the first ring is the one that Pass starts at gives, and a point far from it is refused by name",
            seed: None,
            automatic: None,
        },
        Some((StartExitRole::Start, help)),
        &mut picks.start,
    );
    typed_group(
        ui,
        u,
        EXIT_GROUP,
        exit,
        PickGroup {
            says: "each level's last ring runs on to its point nearest this one; a point far from the last ring is refused by name",
            seed: None,
            automatic: None,
        },
        Some((StartExitRole::Exit, help)),
        &mut picks.exit,
    );
}

/// Both groups for a Circular draft (#3325); nothing for another kind. A
/// pick is a ray from the circle's centre: only its X and Y are read.
pub(super) fn circular_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let OpParams::Circular { picks, .. } = params else { return };
    let start = ["Start point stated", "Start X", "Start Y", "Clear start"];
    let exit = ["Exit point stated", "Exit X", "Exit Y", "Clear exit"];
    let help = "click inside the circle; the ray from the circle's centre through the click is read";
    typed_group(
        ui,
        u,
        START_GROUP,
        start,
        PickGroup {
            says: "the first ring starts on the ray from the circle's centre through this point; a point at the centre or outside the circle is refused by name",
            seed: None,
            automatic: None,
        },
        Some((StartExitRole::Start, help)),
        &mut picks.start,
    );
    typed_group(
        ui,
        u,
        EXIT_GROUP,
        exit,
        PickGroup {
            says: "the last ring cuts a full turn, then runs on to the ray through this point; a point at the centre or outside the circle is refused by name",
            seed: None,
            automatic: None,
        },
        Some((StartExitRole::Exit, help)),
        &mut picks.exit,
    );
}
