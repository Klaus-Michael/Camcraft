//! The one-line summaries of the plan-B page's folded groups (#5502),
//! from the draft (`state.op_ui`): what a folded group would show if it
//! were open, in a few words. Pure; the tests read it.
//!
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::units;

use crate::state::State;

use super::super::heights_row::Reading;
use super::super::op_tabs::{SEC_ACCURACY, SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};

const DOT: &str = " \u{b7} ";

/// The summary of the group `sec` of the edited operation; empty for a
/// kind that is not the Contour, or a section it has no group for.
#[must_use]
pub(crate) fn summary(state: &State, sec: usize) -> String {
    let u = state.units();
    let len = |v: f64| units::len(v, u, 3);
    let OpParams::Contour {
        stock_to_leave, clearance_z, top_z, bottom_z, feed, climb, side, lead, tolerance, tab_count, entry, links, tilt, finish, ..
    } = &state.op_ui.params
    else {
        return String::new();
    };
    match sec {
        SEC_FEEDS => {
            let tool = if state.op_ui.tool.is_empty() { "no tool" } else { state.op_ui.tool.as_str() };
            let mut s = format!("{tool}{DOT}F {}", units::feed(*feed, u));
            let coolant = model::find_by_name(&state.world, &state.op_ui.name)
                .and_then(|e| model::operation_of(&state.world, &e))
                .map(|o| o.coolant.label());
            if let Some(c) = coolant {
                s.push_str(DOT);
                s.push_str(c);
            }
            s
        }
        SEC_GEO => {
            // #7528: the source reads as the Geometry body does
            // (geo_page.rs), so a default source is not "no picks".
            let ui = &state.op_ui;
            let picks = if ui.src_kind == 1 && !ui.src_name.is_empty() {
                format!("whole of '{}'", ui.src_name)
            } else if ui.src_kind != 2 {
                "whole stock contour (default)".to_owned()
            } else {
                match ui.geo.len() {
                    0 => "no picks".to_owned(),
                    1 => "1 pick".to_owned(),
                    n => format!("{n} picks"),
                }
            };
            let side = match side {
                Side::Auto => "Auto",
                Side::Inside => "Inside",
                Side::Outside => "Outside",
            };
            let dir = if *climb { "Climb" } else { "Conventional" };
            format!("{picks}{DOT}{side}{DOT}{dir}")
        }
        SEC_HEIGHTS => {
            let setup = model::find_by_name(&state.world, &state.op_ui.name)
                .and_then(|e| model::operation_of(&state.world, &e))
                .and_then(|o| o.setup);
            let src = state.op_ui.src();
            let (mut world_z, mut axis) = (false, false);
            let mut z = |h| {
                let (t, reading) = super::super::heights_row::summary_z(&state.world, setup.as_deref(), Some(&src), *tilt, h);
                world_z |= reading == Reading::World;
                axis |= reading == Reading::Axis;
                t
            };
            let (c, t, b) = (z(clearance_z), z(top_z), z(bottom_z));
            let tail = match (world_z, axis) {
                (true, _) => " (world Z)",
                (false, true) => " (tool axis)",
                (false, false) => "",
            };
            format!("Clearance {c}{DOT}Top {t}{DOT}Bottom {b}{tail}")
        }
        SEC_PASSES => {
            let tabs = match tab_count {
                0 => "no tabs".to_owned(),
                1 => "1 tab".to_owned(),
                n => format!("{n} tabs"),
            };
            let fin = if finish.is_some() { format!("{DOT}finish") } else { String::new() };
            format!("leave {}{DOT}{tabs}{fin}", len(*stock_to_leave))
        }
        SEC_LEADS => {
            let lead = match lead {
                Lead::None => "no lead".to_owned(),
                Lead::Linear { length } => format!("Linear {}", len(*length)),
                Lead::Perpendicular { length } => format!("Perpendicular {}", len(*length)),
                Lead::Arc { radius } => format!("Arc {}", len(*radius)),
                Lead::Tangential { radius } => format!("Tangential {}", len(*radius)),
            };
            format!("{lead}{DOT}{} entry", super::super::lead_page::entry_name(*entry))
        }
        SEC_ACCURACY => {
            format!("tol {}{DOT}{}", len(*tolerance), super::super::approach_page::compensation_name(links.approach.compensation))
        }
        _ => String::new(),
    }
}
