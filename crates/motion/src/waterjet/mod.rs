//! Waterjet profile cutting (#1883): 2D through-cuts of closed and open
//! contours with an abrasive jet - the kerf offset, inner contours
//! before the contour that frees them, straight or arc leads with the
//! pierce in the waste, tabs left as uncut gaps, and the tight-hole
//! rule. No torch height or THC: the jet has none.
//!
//! Provenance (public sources, behaviour only, our own words and code):
//! - General abrasive-waterjet shop practice as the public machine
//!   manuals and the umbrella #1525 state it: the kerf is about the
//!   mixing tube's bore, the cut path stands kerf / 2 off the part on
//!   the waste side, a pierce is made in the scrap and led in, the
//!   holes are cut before the outline that frees the part, and tabs
//!   (micro-joints) are short uncut gaps that hold a part in the sheet.
//! - RS-274 / ISO 6983 for G41/G42 and for linear-only controls (arcs
//!   sent as chords).
//! - The geometry is the shared sheet kernel ([`crate::sheet`]).
//!
//! The path is the jet-centre truth. Nothing here guesses: a contour
//! the kerf cannot enter, a lead with no room, a tab that lies on no
//! contour, two tabs that overlap, a lit move whose kerf would reach
//! the part, an edge the kerf never reaches - each is refused by name.

mod emit;
mod path_rules;
mod plan;
mod tab_marks;
mod seat;

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::GenError;
use crate::path_picks::PathPicks;
use crate::sheet::rules::PathRules;
use crate::sheet::{nest, order, ContourFinish, Voice};

pub use path_rules::rules_door;

/// The tabs of a jet cut and the most one operation lays: the shared
/// sheet tabs (#4585), under the name this module always gave them.
pub use crate::sheet::tabs::{AutoTabs, SheetTabs as JetTabs, TabOverride, MAX_TABS};
pub use tab_marks::waterjet_tab_marks;
/// The sheet lead plan (#4586), read by the jet as the torch reads it
/// (#5107).
pub use crate::sheet::lead::LeadStyle;
pub use crate::sheet::lead_plan::{ContourLead, LeadPlan};

/// How close (mm) a lit move's kerf may come to the part before the
/// law refuses it: the offset's round-join flattening and the arc fit,
/// with slack - the same figure the plasma laws hold.
pub const KERF_TOL: f64 = 0.025;

/// Which side of an open run's travel the kerf stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenSide {
    /// On the run's centre line (a parting cut).
    Center,
    Left,
    Right,
}

/// The shape of a lead: the operation's word from before the lead plan
/// (#5107). `Straight` lays an arc style of the plan as the
/// perpendicular line; every other style of the plan stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeadShape {
    Straight,
    Arc,
}

/// Everything the generator reads, resolved to plain numbers (mm,
/// mm/min, seconds).
#[derive(Clone, Debug, PartialEq)]
pub struct WaterjetParams {
    /// The kerf width (the nozzle tool's diameter, or the op's override).
    pub kerf: f64,
    /// Post G41/G42 (the control offsets the part contour) instead of
    /// the offset path the computer walked.
    pub control_comp: bool,
    /// Run outer contours counter-clockwise and holes clockwise.
    pub reversed: bool,
    pub lead_shape: LeadShape,
    /// Lead-in / lead-out length, mm (0 = none).
    pub lead_in: f64,
    pub lead_out: f64,
    /// The kerf side of every open run.
    pub open_side: OpenSide,
    pub tabs: Option<JetTabs>,
    /// Seconds the jet dwells to pierce, and the abrasive's delay
    /// before it; stated in the path's notes (the CL record that
    /// carries them to the post is #1882's).
    pub pierce_time: f64,
    pub abrasive_delay: f64,
    /// Send every arc as chords at this tolerance (mm), for a control
    /// with no G2/G3; `None` keeps the arcs.
    pub linearize: Option<f64>,
    pub feed: f64,
    pub clearance_z: f64,
    /// The plane the jet's moves ride (the sheet top).
    pub cut_z: f64,
    /// How much coarser than the importer's promise the model is, mm
    /// (#1053): the laws give it back out of [`KERF_TOL`].
    pub model_excess: f64,
    /// Who speaks in the refusals and the notes: [`Voice::WATERJET`],
    /// or [`Voice::LASER`] when the laser profile rides this generator
    /// (#4081).
    pub voice: Voice,
    /// Corner loops and the overcut of each closed contour with no
    /// tabs (#4584).
    pub finish: ContourFinish,
    /// The lead styles, the corner and edge starts, the lead overrides
    /// and the manual cut sequence (#4586, #5107); the default is the
    /// cut of each earlier file.
    pub leads: LeadPlan,
}

impl WaterjetParams {
    /// The kerf and cover laws' tolerance on this model (#1053).
    #[must_use]
    pub fn kerf_tol(&self) -> f64 {
        crate::verify::excess_floor(KERF_TOL, self.model_excess).unwrap_or(KERF_TOL)
    }

    /// The door: every refusal of the numbers by name, before any
    /// geometry is read.
    pub fn door(&self) -> Result<(), GenError> {
        let bad = |w: String| Err(self.voice.invalid(w));
        if !(self.kerf.is_finite() && self.kerf > 0.0) {
            return bad(format!("the kerf width must be a positive number (it is {})", self.kerf));
        }
        if !(self.feed.is_finite() && self.feed > 0.0) {
            return bad(format!("the cut feed must be a positive number (it is {})", self.feed));
        }
        for (name, v) in [
            ("lead-in", self.lead_in),
            ("lead-out", self.lead_out),
            ("pierce time", self.pierce_time),
            ("abrasive delay", self.abrasive_delay),
        ] {
            if !(v.is_finite() && v >= 0.0) {
                return bad(format!("the {name} must be zero or more (it is {v})"));
            }
        }
        if let Some(t) = self.linearize
            && !(t.is_finite() && t > 0.0)
        {
            return bad(format!("the arc linearization tolerance must be a positive number (it is {t})"));
        }
        if !(self.clearance_z.is_finite() && self.cut_z.is_finite() && self.clearance_z > self.cut_z) {
            return bad(format!(
                "the clearance plane ({}) must stand above the cut plane ({})",
                self.clearance_z, self.cut_z
            ));
        }
        self.finish.door(self.control_comp, self.voice)?;
        self.leads.door(self.voice, self.control_comp.then_some(self.kerf * 0.5))?;
        if self.control_comp {
            let r = self.kerf * 0.5;
            for (end, len) in [("in", self.lead_in), ("out", self.lead_out)] {
                if len + 1e-9 < r {
                    return bad(format!(
                        "control compensation (G41/G42) needs a straight lead-{end} of at least the kerf radius ({r:.3} mm) - the control builds the offset over it; the lead-{end} is {len:.3} mm"
                    ));
                }
            }
        }
        if let Some(t) = &self.tabs {
            t.door(self.voice)?;
        }
        Ok(())
    }
}

/// Cut `loops` (closed contours) and `chains` (open runs) with the jet.
/// `part` is the material the kerf must never reach - the model's
/// through-silhouette. With an empty region the roles and the part
/// itself are read from the closed contours by nesting parity (#4802,
/// said in the notes): each lead and each lit move is judged against
/// that part, never skipped.
pub fn waterjet_profile(loops: &[Loop], chains: &[Vec<Point2>], part: &Region, p: &WaterjetParams) -> Result<Toolpath, GenError> {
    waterjet_profile_on_plate(loops, chains, part, p, None)
}

/// [`waterjet_profile`] on a sheet whose outline is known (#5107): an
/// edge start ([`LeadPlan::edge_start`]) reads `plate`, as the plasma
/// cut does. `None` with an edge start is refused by name. The contours
/// are cut in the manual sequence of [`LeadPlan::order`] when it is
/// given and safe.
pub fn waterjet_profile_on_plate(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    part: &Region,
    p: &WaterjetParams,
    plate: Option<&Region>,
) -> Result<Toolpath, GenError> {
    waterjet_profile_picked(loops, chains, part, p, &PathPicks::default(), plate)
}

/// [`waterjet_profile_on_plate`] under the user's start and exit picks
/// (#3983, the plasma's rules of #3334): the lead-in of the closed
/// contour nearest the start pick lands on its projection on the
/// profile, so the pierce stands in the scrap beside it; the cut runs on
/// past its start to the exit pick's projection, and the lead-out and
/// the jet off are there. A pick that a law cannot hold is refused by
/// name, never moved. Empty picks give the path of
/// [`waterjet_profile_on_plate`], move for move.
pub fn waterjet_profile_picked(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    part: &Region,
    p: &WaterjetParams,
    picks: &PathPicks,
    plate: Option<&Region>,
) -> Result<Toolpath, GenError> {
    waterjet_profile_picked_ruled(loops, chains, part, p, (picks, plate), &PathRules::default())
}

/// [`waterjet_profile`] under the path rules and action points (#5052):
/// their feed factors slow the jet over the stretches they name. A THC
/// lock, a named signal and any rule under G41/G42 are refused by name
/// ([`rules_door`]).
pub fn waterjet_profile_ruled(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    part: &Region,
    p: &WaterjetParams,
    rules: &PathRules,
) -> Result<Toolpath, GenError> {
    waterjet_profile_on_plate_ruled(loops, chains, part, p, None, rules)
}

/// [`waterjet_profile_on_plate`] under the path rules (#5052, as
/// [`waterjet_profile_ruled`]), with no picks.
pub fn waterjet_profile_on_plate_ruled(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    part: &Region,
    p: &WaterjetParams,
    plate: Option<&Region>,
    rules: &PathRules,
) -> Result<Toolpath, GenError> {
    waterjet_profile_picked_ruled(loops, chains, part, p, (&PathPicks::default(), plate), rules)
}

/// The generator's own entry: the start and exit picks (#3983, as
/// [`waterjet_profile_picked`]) and the path rules (#5052, as
/// [`waterjet_profile_ruled`]) together. Empty picks and default rules
/// give the path of [`waterjet_profile_on_plate`], move for move.
pub fn waterjet_profile_picked_ruled(
    loops: &[Loop],
    chains: &[Vec<Point2>],
    part: &Region,
    p: &WaterjetParams,
    (picks, plate): (&PathPicks, Option<&Region>),
    rules: &PathRules,
) -> Result<Toolpath, GenError> {
    p.door()?;
    rules_door(rules, p.voice, p.control_comp)?;
    if loops.is_empty() && chains.is_empty() {
        return Err(GenError::Empty(format!("{}: no contour to cut", p.voice.who)));
    }
    let contours = nest::contours(loops, chains, part, p.voice)?;
    let order = order::resolve(&contours, &p.leads.order, p.voice)?;
    emit::cut(&contours, &order, part, p, (picks, plate), rules)
}

#[cfg(test)]
mod compat_fixtures;
#[cfg(test)]
mod lead_plan_tests;
#[cfg(test)]
mod nest_part_tests;
#[cfg(test)]
mod picks_tests;
#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;
