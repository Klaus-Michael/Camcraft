//! The Face start and exit groups on Geometry (#3326, #8123).
//! Off shows the automatic corner. Switching on seeds that corner, so
//! the path stays until the user moves the point.
//! Provenance: our own page over the Face raster; no vendor material.

use egui::Ui;

use camcraft_app::geo2d::Point2;
use camcraft_app::path_picks::PathPicks;
use camcraft_app::units::Unit;

use crate::start_exit_pick::StartExitRole;

use super::start_exit_rows::{EXIT_GROUP, START_GROUP, PickGroup, typed_group};

/// The automatic Face raster's two corners, and the footprint box they
/// sit on, so the page can name the low or high side.
pub(super) struct FaceAuto {
    pub lo: Point2,
    pub hi: Point2,
    pub start: Point2,
    pub exit: Point2,
}

fn x_side(x: f64, lo: f64, hi: f64) -> &'static str {
    if (x - lo).abs() <= (x - hi).abs() {
        "low"
    } else {
        "high"
    }
}

/// #3326: the Face's Start point and Exit point groups, typed in model
/// X and Y. Apply commits the draft through the undoable command.
pub(super) fn raster_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks, auto: Option<FaceAuto>) {
    let start = [
        "Choose the start point",
        "Start X",
        "Start Y",
        "Clear start",
    ];
    let exit = ["Choose the exit point", "Exit X", "Exit Y", "Clear exit"];
    let help = "click the part or the stock in the viewport; the raster snaps to the corner of the face nearest the click";
    let (start_seed, exit_seed, start_line, exit_line) = match auto {
        Some(a) => (
            Some(a.start),
            Some(a.exit),
            format!(
                "Automatic: the {} X, low Y corner",
                x_side(a.start.x, a.lo.x, a.hi.x)
            ),
            format!(
                "Automatic: the {} X side of the high Y edge",
                x_side(a.exit.x, a.lo.x, a.hi.x)
            ),
        ),
        None => (
            None,
            None,
            "Automatic: the low Y edge is cut first".to_owned(),
            "Automatic: the raster ends on the high Y edge".to_owned(),
        ),
    };
    typed_group(
        ui,
        u,
        START_GROUP,
        start,
        PickGroup {
            says: "the raster starts at the corner of the face nearest this point; the first row and the step direction follow from that corner",
            seed: start_seed,
            automatic: Some(&start_line),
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
            says: "the last row ends on the side nearest this point; a side that the row count cannot reach from the start corner is refused by name",
            seed: exit_seed,
            automatic: Some(&exit_line),
        },
        Some((StartExitRole::Exit, help)),
        &mut picks.exit,
    );
}
