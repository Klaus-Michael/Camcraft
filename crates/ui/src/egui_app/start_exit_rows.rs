//! The contour's user-set start and exit points on the "Lead in / Lead
//! out" tab (#1448, #1473 item 2): two optional groups, switched in their
//! header alongside a viewport Pick button and a Clear button. Off writes
//! `None` (the automatic seam, as every earlier file); toggling on seeds
//! the origin for typing, while viewport picking leaves `None` until a
//! part or stock click lands. Draws into the draft params; the page's
//! Apply / Generate commits them through `EditOperationParams`, so undo
//! puts the old point back. The generator owns the law: a point it
//! cannot hold is refused by name.
//!
//! Provenance: our own UI over the general machining practice of a
//! chosen entry and exit position on a closed profile; no vendor
//! material or text.

use egui::{Align, Layout, Margin, RichText, Ui};

use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, OpType, PickCapability};
use camcraft_app::path_picks::{PathPick, PathPicks, PickRole};
use camcraft_app::units::Unit;

use crate::start_exit_pick::{StartExitAct, StartExitRole, act_id, armed_id};

use super::fields::num;
use super::layout::{GROUP_GAP, check_row, checkbox, consequence, fold_open, group, group_id, hint, list_row, note, prop_row, small_button};
use super::pick_button::pick_button;

/// The two group titles, as the tab's structural tests find them.
pub(super) const START_GROUP: &str = "Start point";
pub(super) const EXIT_GROUP: &str = "Exit point";

struct PointRows {
    role: StartExitRole,
    title: &'static str,
    x: &'static str,
    y: &'static str,
    pick: &'static str,
    pick_help: &'static str,
    clear: &'static str,
    clear_help: &'static str,
    help: &'static str,
    says: &'static str,
}

const START: PointRows = PointRows {
    role: StartExitRole::Start,
    title: START_GROUP,
    x: "Start X",
    y: "Start Y",
    pick: "Pick start",
    pick_help: "click a face, edge or corner in the viewport to place the Contour start point",
    clear: "Clear start",
    clear_help: "reset the start point to automatic",
    help: "a point in model X and Y: the nearest closed contour starts its cut where this point meets its wall",
    says: "the lead-in goes in here; where it cannot fit, the operation is refused by name - the start never moves",
};

const EXIT: PointRows = PointRows {
    role: StartExitRole::Exit,
    title: EXIT_GROUP,
    x: "Exit X",
    y: "Exit Y",
    pick: "Pick exit",
    pick_help: "click a face, edge or corner in the viewport to place the Contour exit point",
    clear: "Clear exit",
    clear_help: "reset the exit point to automatic",
    help: "a point in model X and Y: the nearest closed contour is cut all the way round, then on to where this point meets its wall",
    says: "the lead-out leaves here; where it cannot fit, the operation is refused by name - the exit never moves",
};

// #3325: the Slot's words. A slot pick names one of the two ends.
const SLOT_START: PointRows = PointRows {
    pick_help: "click a face, edge or corner in the viewport to place the Slot start point",
    help: "a point in model X and Y: the pass starts at the slot end nearest this point",
    says: "the cutter goes down at that end; a point far from the slot or between its ends is refused by name - the start never moves",
    ..START
};

const SLOT_EXIT: PointRows = PointRows {
    pick_help: "click a face, edge or corner in the viewport to place the Slot exit point",
    help: "a point in model X and Y: the pass stops at the slot end nearest this point",
    says: "the row count decides where a pass can stop; an exit that the start point makes impossible is refused by name - the exit never moves",
    ..EXIT
};

/// Both groups, for a kind whose pick is one of two ends (the Slot, #3325).
pub(super) fn end_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    pick_list_group(ui, u, &SLOT_START, &mut picks.start, Point2::default());
    pick_list_group(ui, u, &SLOT_EXIT, &mut picks.exit, Point2::default());
}

const TROCHOID_START: PointRows = PointRows {
    pick_help: "click a face, edge or corner in the viewport to place the Trochoidal Slot start point",
    help: "the bore starts at the slot end nearest this model X and Y point",
    says: "a point out of reach or equally distant from both ends is refused by name",
    ..START
};

const TROCHOID_EXIT: PointRows = PointRows {
    pick_help: "click a face, edge or corner in the viewport to place the Trochoidal Slot exit point",
    help: "the last loop ends at the slot end nearest this model X and Y point",
    says: "the exit must be opposite the entry bore. Picks at the same end are refused by name",
    ..EXIT
};

/// Both groups for the Trochoidal Slot, seeded at the authored ends.
pub(super) fn trochoidal_end_groups(ui: &mut Ui, u: Unit, a: Point2, b: Point2, picks: &mut PathPicks) {
    pick_list_group(ui, u, &TROCHOID_START, &mut picks.start, a);
    pick_list_group(ui, u, &TROCHOID_EXIT, &mut picks.exit, b);
}

/// Both groups, for the closed 2D contour's lead tab.
pub(super) fn start_exit_groups(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    pick_list_group(ui, u, &START, &mut picks.start, Point2::default());
    pick_list_group(ui, u, &EXIT, &mut picks.exit, Point2::default());
}

fn pick_list_group(ui: &mut Ui, u: Unit, rows: &PointRows, list: &mut Vec<PathPick>, seed: Point2) {
    let mut pt = list.first().map(|p| p.xy);
    point_group(ui, u, rows, &mut pt, seed);
    match pt {
        Some(xy) if list.is_empty() => list.push(PathPick::xy(xy)),
        Some(xy) => {
            if let Some(first) = list.first_mut() {
                first.xy = xy;
            }
        }
        None => list.clear(),
    }
}

/// The wire's threading point uses the same Start point group on Geometry.
pub(super) fn wire_start_group(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    group(ui, START_GROUP, None, |ui| {
        let mut stated = !picks.start.is_empty();
        check_row(ui, "Start hole stated", &mut stated);
        match (stated, picks.start.first_mut()) {
            (true, Some(p)) => {
                prop_row(ui, "Start hole X", |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, "Start hole Y", |ui| num(ui, u, &mut p.xy.y));
            }
            (true, None) => picks.start.push(PathPick::xy(Point2::new(0.0, 0.0))),
            (false, _) => picks.start.clear(),
        }
    });
}

struct HoleRows {
    title: &'static str,
    stated: &'static str,
    x: &'static str,
    y: &'static str,
    says: &'static str,
}

const FIRST_HOLE: HoleRows = HoleRows {
    title: START_GROUP,
    stated: "First hole stated",
    x: "First hole X",
    y: "First hole Y",
    says: "the hole under this point is cut first; the other holes keep the list order from there. A point that is on no hole is refused by name",
};

const LAST_HOLE: HoleRows = HoleRows {
    title: EXIT_GROUP,
    stated: "Last hole stated",
    x: "Last hole X",
    y: "Last hole Y",
    says: "the hole under this point is cut last. A point that is on no hole is refused by name",
};

/// #3328: the first hole and the last hole of a Drill, a Bore or a Thread
/// (`PickCapability::HoleOrder`), typed in model X and Y. Switching a
/// group on seeds the first (or the last) hole of the list, so the seed
/// is a point that the generator takes. Other kinds draw nothing here.
pub(super) fn hole_order_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    if params.kind().info().pick() != PickCapability::HoleOrder {
        return;
    }
    let (first, last) = match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => {
            (holes.first().map(|h| h.xy), holes.last().map(|h| h.xy))
        }
        _ => (None, None),
    };
    let Some(picks) = params.path_picks_mut() else {
        return;
    };
    hole_group(ui, u, &FIRST_HOLE, StartExitRole::Start, first, &mut picks.start);
    hole_group(ui, u, &LAST_HOLE, StartExitRole::Exit, last, &mut picks.exit);
}

fn hole_group(ui: &mut Ui, u: Unit, rows: &HoleRows, role: StartExitRole, seed: Option<Point2>, list: &mut Vec<PathPick>) {
    group(ui, rows.title, None, |ui| {
        let help = format!("click a hole of the operation in the viewport to place the {}", role.label());
        pick_row(ui, role, &help);
        let mut stated = !list.is_empty();
        check_row(ui, rows.stated, &mut stated);
        match (stated, list.first_mut()) {
            (true, Some(p)) => {
                prop_row(ui, rows.x, |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, rows.y, |ui| num(ui, u, &mut p.xy.y));
                consequence(ui, rows.says);
            }
            (true, None) => list.push(PathPick::xy(seed.unwrap_or(Point2::new(0.0, 0.0)))),
            (false, _) => list.clear(),
        }
    });
}

/// #4674: the Pick button of a group that has no header row of its own.
/// It arms the viewport pick for `role`, or disarms it; `op_page` reads
/// the act after the groups are drawn.
fn pick_row(ui: &mut Ui, role: StartExitRole, help: &str) {
    let armed: Option<StartExitRole> = ui.ctx().data(|d| d.get_temp(armed_id())).flatten();
    let is_armed = armed == Some(role);
    let label = if is_armed { "Stop picking" } else if role == StartExitRole::Start { "Pick start" } else { "Pick exit" };
    // One row high: `with_layout` alone would take the whole space below.
    let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        if pick_button(ui, is_armed, label).on_hover_text(help).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(act_id(), Some(StartExitAct::Toggle(role))));
            ui.ctx().request_repaint();
        }
    });
}

/// A saved wire exit stays visible and editable beside the threading point.
/// Apply commits the draft through the same undoable command as other wire fields.
pub(super) fn wire_exit_group(ui: &mut Ui, u: Unit, picks: &mut PathPicks) {
    group(ui, EXIT_GROUP, None, |ui| {
        let mut stated = !picks.exit.is_empty();
        check_row(ui, "Exit point stated", &mut stated);
        if stated {
            if picks.exit.is_empty() {
                picks.exit.push(PathPick::xy(Point2::new(0.0, 0.0)));
            }
            if let Some(p) = picks.exit.first_mut() {
                prop_row(ui, "Exit X", |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, "Exit Y", |ui| num(ui, u, &mut p.xy.y));
            }
            if small_button(ui, "Clear exit").clicked() {
                stated = false;
            }
            hint(ui, "an open run ends nearest this point; a closed profile completes its lap before leaving at this point");
        }
        if !stated {
            picks.exit.clear();
        }
    });
}

/// #3325: the start and exit groups that seat a closed loop in model X/Y.
pub(super) fn closed_loop_groups(ui: &mut Ui, u: Unit, params: &mut OpParams) {
    let picks = match params {
        OpParams::Trace { picks, .. } | OpParams::Engrave { picks, .. } => &mut picks.path,
        OpParams::Chamfer2D { picks, .. } => picks,
        _ => return,
    };
    let start = ["Start point stated", "Start X", "Start Y", "Clear start"];
    let exit = ["Exit point stated", "Exit X", "Exit Y", "Clear exit"];
    let none = PickGroup { says: "", seed: None, automatic: None };
    typed_group(ui, u, START_GROUP, start, PickGroup { says: "the loop nearest this point is cut first, from where the point meets its line; a point far from every loop is refused by name", ..none }, None, &mut picks.start);
    typed_group(ui, u, EXIT_GROUP, exit, PickGroup { says: "the loop nearest this point is cut last, and its pass starts and stops where the point meets its line; a start and an exit at two places of one loop are refused by name", ..none }, None, &mut picks.exit);
}

/// The sentence, the seed and the off-state line of one pick group.
#[derive(Copy, Clone)]
pub(super) struct PickGroup<'a> {
    pub says: &'a str,
    pub seed: Option<Point2>,
    pub automatic: Option<&'a str>,
}

/// One typed pick group: a switch, the X and Y rows, a Clear button and
/// what the pick does. `labels` is [switch, X, Y, clear].
pub(super) fn typed_group(
    ui: &mut Ui,
    u: Unit,
    title: &str,
    labels: [&str; 4],
    words: PickGroup<'_>,
    pick: Option<(StartExitRole, &str)>,
    list: &mut Vec<PathPick>,
) {
    group(ui, title, None, |ui| {
        if let Some((role, help)) = pick {
            pick_row(ui, role, help);
        }
        let mut stated = !list.is_empty();
        check_row(ui, labels[0], &mut stated);
        if stated {
            if list.is_empty() {
                list.push(PathPick::xy(words.seed.unwrap_or(Point2::new(0.0, 0.0))));
            }
            if let Some(p) = list.first_mut() {
                prop_row(ui, labels[1], |ui| num(ui, u, &mut p.xy.x));
                prop_row(ui, labels[2], |ui| num(ui, u, &mut p.xy.y));
            }
            if small_button(ui, labels[3]).clicked() {
                stated = false;
            }
            hint(ui, words.says);
        }
        if !stated {
            if let Some(line) = words.automatic {
                consequence(ui, line);
            }
            list.clear();
        }
    });
}

/// #3324: the Start point / Exit point groups of a kind that does not
/// take that pick. Each says so by name, with the registry's reason
/// (`KindInfo::pick`), so no page hides that the planner chooses alone.
pub(super) fn not_taken_groups(ui: &mut Ui, kind: OpType) {
    let cap = kind.info().pick();
    for (role, title) in [(PickRole::Start, START_GROUP), (PickRole::Exit, EXIT_GROUP)] {
        if cap.takes(role) {
            continue;
        }
        let why = match cap {
            PickCapability::NotTaken(why) => why,
            _ => "this kind takes a start point only",
        };
        group(ui, title, None, |ui| {
            note(ui, format!("{NOT_TAKEN}{why}"));
        });
    }
}

/// The lead words of a not-taken group's line, as the tests find it.
pub(super) const NOT_TAKEN: &str = "Not taken - ";

fn point_group(ui: &mut Ui, u: Unit, rows: &PointRows, p: &mut Option<Point2>, seed: Point2) {
    let was_on = p.is_some();
    let mut on = was_on;
    let mut q = p.unwrap_or(seed);
    let armed: Option<StartExitRole> = ui.ctx().data(|d| d.get_temp(armed_id())).flatten();
    let is_armed = armed == Some(rows.role);
    let pick_label = if is_armed { "Stop picking" } else { rows.pick };
    let mut picked = false;
    let mut cleared = false;

    let id = group_id(ui, rows.title);
    // #5962: the one fold reader seeds this ad hoc header, as for `group`.
    let open = fold_open(ui.ctx(), id, true);
    let collapsing = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    let header = collapsing.show_header(ui, |ui| {
        checkbox(ui, &mut on, "").on_hover_text(format!("use {}", rows.title));
        list_row(ui, RichText::new(rows.title).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pick_button(ui, is_armed, pick_label).on_hover_text(rows.pick_help).clicked() {
                picked = true;
            }
        });
    });
    header.body(|ui| {
        if on {
            egui::Frame::NONE
                .inner_margin(Margin { left: 2, right: 0, top: 0, bottom: 2 })
                .show(ui, |ui| {
                    prop_row(ui, rows.x, |ui| num(ui, u, &mut q.x));
                    hint(ui, rows.help);
                    prop_row(ui, rows.y, |ui| num(ui, u, &mut q.y));
                    hint(ui, rows.help);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if small_button(ui, rows.clear).on_hover_text(rows.clear_help).clicked() {
                            cleared = true;
                        }
                    });
                    consequence(ui, rows.says);
                });
        }
    });
    ui.add_space(GROUP_GAP);

    if cleared {
        on = false;
    }
    *p = on.then_some(q);
    if picked {
        ui.ctx().data_mut(|d| d.insert_temp(act_id(), Some(StartExitAct::Toggle(rows.role))));
        ui.ctx().request_repaint();
    } else if was_on && !on {
        ui.ctx().data_mut(|d| d.insert_temp(act_id(), Some(StartExitAct::ClearIf(rows.role))));
        ui.ctx().request_repaint();
    } else if was_on != on {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
#[path = "start_exit_tests.rs"]
mod tests;
