//! The link settings of the V2 pocket (#7786; the contour keeps its own
//! since #7779): each one that the planner does not honour, by name.
//! Provenance: our own design records `docs/decisions/7774-v2-contour.md`
//! and `docs/decisions/7786-v2-pocket.md`.

use crate::approach::{Approach, Compensation};
use crate::links::{Link, Links};

/// The refusal of an approach setting that is not its default.
pub(super) const APPROACH_SETTINGS: &str = "does not plan the Lead in / Lead out approach settings (entry shape, lead-out, extensions, overlap, entry feeds) yet";

/// The refusal text (after the operation's lead) of the first link setting
/// that V2 does not honour. Each field is named, so a new field does not
/// compile until its author decides.
pub(super) fn supported_links(links: &Links) -> Result<(), &'static str> {
    let Links { transition, ramp_angle: _, helix_pitch: _, level, pass, max_stay_down: _, approach: _ } = links;
    supported_approach(links)?;
    if transition.is_some() {
        return Err("does not plan a level transition yet");
    }
    if !matches!(level, Link::Clearance | Link::Auto) {
        return Err("does not plan a retract-plane or keep-down link between levels yet");
    }
    if !matches!(pass, Link::Clearance | Link::Retract) {
        return Err("does not plan a keep-down link between passes yet");
    }
    Ok(())
}

/// The refusal text of the compensation or the approach setting that V2
/// does not honour; the level and pass links are each kind's own (#7796).
pub(super) fn supported_approach(links: &Links) -> Result<(), &'static str> {
    let approach = &links.approach;
    if approach.compensation != Compensation::Computer {
        return Err("does not plan cutter compensation yet: choose In computer");
    }
    // What the application lays over each generation is not a user choice.
    let mut a: Approach = *approach;
    let d = Approach::DEFAULT;
    a.center_cutting = d.center_cutting;
    a.tool_corner = d.tool_corner;
    a.tool_flute = d.tool_flute;
    a.stock_top = d.stock_top;
    a.material_top = d.material_top;
    a.stay_down_closed = d.stay_down_closed;
    // The level ladder reads this one (`equal_steps::cut_levels_for`).
    a.equal_steps = d.equal_steps;
    if a != d {
        return Err(APPROACH_SETTINGS);
    }
    Ok(())
}
