//! The pose rows of the multi-axis kinds (#8075): the tool lead angle,
//! the side tilt angle and the max tilt, with their hints. Split out of
//! `kind_editors.rs` (at the line law) so that each page that shows a
//! pose names its rows from one place.
//!
//! The names follow common machining use. "Lead" and "lag" are the two
//! senses of one lean along the feed (lag is a negative lead). A lean
//! across the feed is a "side tilt". The stored field of the side tilt
//! stays `lag_deg` in the project file and in MCP. Multi-Axis Deburr is
//! the one kind whose `lag_deg` is a true lag (a backward lean along
//! the travel, `lead - lag`), so its rows keep that name.
//!
//! Provenance: our own page law; the lead and side tilt sense is the one
//! of `camcraft_motion::multiaxis::tilt` (public multi-axis milling
//! literature); no vendor material.

use super::super::fields::*;

/// The row of the forward lean along the feed.
pub(crate) const LEAD: &str = "Tool lead angle";
/// The row of the lean across the feed (stored as `lag_deg`).
pub(crate) const SIDE_TILT: &str = "Side tilt angle";
/// The row of the clamp cone.
pub(crate) const MAX_TILT: &str = "Max tilt";
/// The sign of a lead, said once for each pose that takes a signed lead.
pub(crate) const LEAD_SIGN: &str = "a negative lead leans the tool back, trailing the cut";
/// The sign of a side tilt: `tilt::command_axis` turns the axis about
/// the feed tangent, so + tips the spindle end to the right of the feed.
pub(crate) const SIDE_TILT_SIGN: &str =
    "+ leans the spindle end to the right of the feed direction, seen from the spindle; - leans it to the left";

/// The axis trio both 5-axis kinds carry (M5.1 stage C). The law lives
/// in `camcraft_motion::multiaxis::tilt`: lead leans along the feed, side
/// tilt leans across it, and the max tilt is the cone half-angle the
/// spindle may open from the surface normal - past it the commanded
/// direction folds onto the cone's edge. All three are degrees, so
/// they ride `num_unit` with a degree sign: the unit is a lens on
/// lengths and feeds, never on angles.
pub(crate) fn axis_editor(ui: &mut Ui, lead_deg: &mut f64, lag_deg: &mut f64, max_tilt_deg: &mut f64) {
    prop_row(ui, LEAD, |ui| num_unit(ui, lead_deg, "°"));
    hint(ui, &format!("lean with the feed, off the surface normal - tips the shank away from the wall ahead of the cut; {LEAD_SIGN}"));
    prop_row(ui, SIDE_TILT, |ui| num_unit(ui, lag_deg, "°"));
    hint(ui, &format!("lean across the feed - clears the wall the tool has just cut. {SIDE_TILT_SIGN}"));
    prop_row(ui, MAX_TILT, |ui| num_unit(ui, max_tilt_deg, "°"));
    hint(ui, "the cone the spindle may open from the normal; where the surface demands more, the lean folds onto the cone's edge");
}

/// The axis trio, worded for the rotary twins: the leans pose off the
/// RADIAL, not the surface normal - the wall of a turn answers for the
/// whole ring at once, and the law lives in
/// `camcraft_motion::multiaxis::rotary` (M5.1 stage E).
pub(crate) fn rotary_axis_editor(ui: &mut Ui, lead_deg: &mut f64, lag_deg: &mut f64, max_tilt_deg: &mut f64) {
    prop_row(ui, LEAD, |ui| num_unit(ui, lead_deg, "°"));
    hint(ui, &format!("lean with the feed, off the radial from the fitted axis - tips the shank away from the wall ahead of the cut; {LEAD_SIGN}"));
    prop_row(ui, SIDE_TILT, |ui| num_unit(ui, lag_deg, "°"));
    hint(ui, &format!("lean across the feed, off the radial - clears the wall the tool has just cut. {SIDE_TILT_SIGN}"));
    prop_row(ui, MAX_TILT, |ui| num_unit(ui, max_tilt_deg, "°"));
    hint(ui, "the cone the spindle may open from the radial; where the stance demands more, the lean folds onto the cone's edge");
}

/// Multi-Axis Deburr's trio (#1894): both leans are along the travel,
/// each 0 or more, and the ride takes `lead - lag`
/// (`camcraft_motion::multiaxis::deburr_axis`). Thus here the lag is a
/// true lag, and the row keeps its name.
pub(crate) fn deburr_axis_editor(ui: &mut Ui, lead_deg: &mut f64, lag_deg: &mut f64, max_tilt_deg: &mut f64) {
    prop_row(ui, LEAD, |ui| num_unit(ui, lead_deg, "°"));
    hint(ui, "lean forward along the travel, 0 or more");
    prop_row(ui, "Tool lag angle", |ui| num_unit(ui, lag_deg, "°"));
    hint(ui, "lean back along the travel, 0 or more: the ride leans by the lead minus the lag. Not a side tilt");
    prop_row(ui, MAX_TILT, |ui| num_unit(ui, max_tilt_deg, "°"));
    hint(ui, "the most the axis may turn off the edge's natural pose; the lead minus the lag must stay inside it");
}
