//! The lead plan of a sheet cut (#4586) on the operation page (#5107) of
//! the plasma, waterjet and laser profiles:
//! the lead-in and lead-out styles (with the angle of an angled lead),
//! the corner start, the edge start, the lead overrides of single
//! contours and the manual cut sequence, on Lead in / Lead out. Every
//! value edits the page draft; Apply rides the command history
//! (EditOperationParams, undoable). The plan's own refusals stay with
//! the command door (`LeadPlan::door`: an angle out of range, a contour
//! named twice) and Generate (an override or a sequence that does not fit
//! the cut, an unsafe sequence), which name them; the page does not
//! clamp, reorder or drop what it is given.
//!
//! Provenance: our own UI over our own lead-plan parameters (the lead
//! styles, start points and cut sequence as the SheetCam TNG manual
//! describes them, behaviour only); no vendor text.

use super::fields::*;
use camcraft_app::plasma::{ContourLead, LeadPlan, LeadStyle};

const STYLES: [&str; 4] = ["Arc", "Perpendicular", "Tangent", "Angled"];
const OWN_STYLES: [&str; 5] = ["Operation's", "Arc", "Perpendicular", "Tangent", "Angled"];
const OWN_CORNER: [&str; 3] = ["Operation's", "On", "Off"];
/// The angle a style picked as Angled starts from.
const ANGLE_SEED: f64 = 45.0;
/// The most overrides and sequence entries the page adds.
const MAX_ROWS: usize = 256;
/// The largest contour number a row takes.
const MAX_CONTOUR: usize = 9999;

fn style_index(s: LeadStyle) -> usize {
    match s {
        LeadStyle::Arc => 0,
        LeadStyle::Perpendicular => 1,
        LeadStyle::Tangent => 2,
        LeadStyle::Angled(_) => 3,
    }
}

/// The style of combo index `i`; the same index keeps `cur` (and its angle).
fn style_of(i: usize, cur: LeadStyle) -> LeadStyle {
    match (i, cur) {
        (3, LeadStyle::Angled(a)) => LeadStyle::Angled(a),
        (3, _) => LeadStyle::Angled(ANGLE_SEED),
        (1, _) => LeadStyle::Perpendicular,
        (2, _) => LeadStyle::Tangent,
        _ => LeadStyle::Arc,
    }
}

/// The angle row of an angled style.
fn angle_row(ui: &mut Ui, label: &str, s: &mut LeadStyle) {
    if let LeadStyle::Angled(a) = s {
        prop_row(ui, label, |ui| num_unit(ui, a, "deg"));
    }
}

/// A style combo and, for Angled, its angle. `what` names the rows.
fn style_rows(ui: &mut Ui, id: &str, what: &str, s: &mut LeadStyle) {
    let mut i = style_index(*s);
    prop_row(ui, &format!("{what} style"), |ui| combo(ui, id, &mut i, &STYLES));
    *s = style_of(i, *s);
    angle_row(ui, &format!("{what} angle"), s);
}

/// An override's style: the operation's (none) or its own.
fn own_style_rows(ui: &mut Ui, id: &str, what: &str, s: &mut Option<LeadStyle>) {
    let mut i = s.map_or(0, |s| style_index(s) + 1);
    prop_row(ui, &format!("{what} style"), |ui| combo(ui, id, &mut i, &OWN_STYLES));
    *s = match i {
        0 => None,
        i => Some(style_of(i - 1, s.unwrap_or_default())),
    };
    if let Some(st) = s {
        angle_row(ui, &format!("{what} angle"), st);
    }
}

/// A contour number row: a whole number from 1.
fn contour_row(ui: &mut Ui, label: &str, n: &mut usize) {
    prop_row(ui, label, |ui| int_range_row(ui, n, 1..=MAX_CONTOUR));
}

/// What an edge start does at the plate edge for the torch: no pierce.
pub(super) const EDGE_TORCH: &str = "with no pierce (a hole or an open run on the plate cannot take one)";
/// For the jet (#5107): no pierce on the plate, but the cut data has no
/// edge start record, so the post still dwells and starts the abrasive.
pub(super) const EDGE_JET: &str = "with no pierce on the plate (a hole or an open run on the plate cannot take one); the post still writes its pierce dwell and its valve and abrasive start at each start off the plate";
/// For the beam (#5107): no pierce on the plate, but the post still dwells.
pub(super) const EDGE_BEAM: &str = "with no pierce on the plate (a hole or an open run on the plate cannot take one); the post still writes its pierce dwell at each start off the plate";

/// The lead plan rows of the Lead in / Lead out tab. `id` keeps the
/// combos of each profile kind apart; `lead_in` and `lead_out` are the
/// operation's lengths, the seed of an override's own length; `edge`
/// says what an edge start does at the plate edge for this profile
/// (`EDGE_TORCH`, `EDGE_JET`, `EDGE_BEAM`).
#[allow(clippy::too_many_arguments)] // flat page args, same shape as the editors
pub(super) fn lead_plan_rows(ui: &mut Ui, u: Unit, kind: OpType, id: &str, leads: &mut LeadPlan, lead_in: f64, lead_out: f64, edge: &str) {
    style_rows(ui, &format!("{id}.lead_in_style"), "Lead-in", &mut leads.style_in);
    style_rows(ui, &format!("{id}.lead_out_style"), "Lead-out", &mut leads.style_out);
    check_row(ui, "Corner start", &mut leads.corner_start);
    check_row(ui, "Edge start", &mut leads.edge_start);
    hint(ui, &format!("an angled lead turns from the cut's tangent to the scrap side (0 to 180 degrees); a corner start begins each contour at an outside corner with room for the leads; an edge start leads each outer contour in from off the plate, {edge}"));
    override_rows(ui, u, kind, id, &mut leads.contours, lead_in, lead_out);
    sequence_rows(ui, &mut leads.order);
}

/// One row set for each contour override, then the add button.
fn override_rows(ui: &mut Ui, u: Unit, kind: OpType, id: &str, rows: &mut Vec<ContourLead>, lead_in: f64, lead_out: f64) {
    let mut remove = None;
    for (i, c) in rows.iter_mut().enumerate() {
        let k = i + 1;
        let what = format!("Override {k}");
        contour_row(ui, &format!("{what} contour"), &mut c.contour);
        own_style_rows(ui, &format!("{id}.override.{k}.in"), &format!("{what} lead-in"), &mut c.style_in);
        own_style_rows(ui, &format!("{id}.override.{k}.out"), &format!("{what} lead-out"), &mut c.style_out);
        let seed_in = auto_seed(kind, AutoField::LeadIn, SeedInputs::new().lead(lead_in));
        auto_opt(ui, &format!("{what} lead-in length"), "Operation's", &mut c.lead_in, &format!("{} {}", units::len(lead_in, u, 1), u.suffix()), seed_in, |ui, v| num(ui, u, v));
        let seed_out = auto_seed(kind, AutoField::LeadOut, SeedInputs::new().lead(lead_out));
        auto_opt(ui, &format!("{what} lead-out length"), "Operation's", &mut c.lead_out, &format!("{} {}", units::len(lead_out, u, 1), u.suffix()), seed_out, |ui, v| num(ui, u, v));
        let mut ci = match c.corner_start {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        };
        prop_row(ui, &format!("{what} corner start"), |ui| combo(ui, &format!("{id}.override.{k}.corner"), &mut ci, &OWN_CORNER));
        c.corner_start = match ci {
            0 => None,
            1 => Some(true),
            _ => Some(false),
        };
        prop_row(ui, &what, |ui| {
            if button(ui, format!("Remove override {k}")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
    }
    prop_row(ui, "Lead overrides", |ui| {
        if button_enabled(ui, rows.len() < MAX_ROWS, "Add lead override").clicked() {
            let contour = (1..).find(|n| rows.iter().all(|c| c.contour != *n)).unwrap_or(1);
            rows.push(ContourLead { contour, ..ContourLead::default() });
        }
    });
    hint(ui, "an override gives one closed contour its own leads; contours are numbered from 1 as Generate's messages name them: the closed contours first, then the open runs (an open run takes no lead)");
}

/// One row for each place of the manual cut sequence, then the add button.
fn sequence_rows(ui: &mut Ui, order: &mut Vec<usize>) {
    let mut remove = None;
    for (i, n) in order.iter_mut().enumerate() {
        let k = i + 1;
        prop_row(ui, &format!("Cut {k}"), |ui| {
            int_range_row(ui, n, 1..=MAX_CONTOUR);
            if button(ui, format!("Remove cut {k}")).clicked() {
                remove = Some(i);
            }
        });
    }
    if let Some(i) = remove {
        order.remove(i);
    }
    prop_row(ui, "Cut sequence", |ui| {
        if button_enabled(ui, order.len() < MAX_ROWS, "Add to cut sequence").clicked() {
            let next = (1..).find(|n| !order.contains(n)).unwrap_or(1);
            order.push(next);
        }
    });
    hint(ui, "empty: the automatic order, each hole before the outline that frees it; a sequence names each contour one time, and one that cuts a part free before its holes is refused at Generate");
}
