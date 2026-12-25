//! The waterjet profile operation's stored parameters (#1883): what the
//! op keeps, as heights and plain numbers - resolved into the motion
//! crate's `waterjet::WaterjetParams` at generation.
//!
//! Provenance: our own parameter set over general abrasive-waterjet
//! practice (kerf side, leads with the pierce in the scrap, tabs as
//! uncut gaps, pierce and abrasive dwell) and RS-274 / ISO 6983 for
//! G41/G42 and linear-only controls. No torch height or THC field.

use super::height::Height;
use crate::geo2d::Point2;
use crate::path_picks::PathPicks;
use crate::sheet::rules::PathRules;
use crate::waterjet::{AutoTabs, JetTabs, LeadPlan, TabOverride};
use camcraft_motion::sheet::Voice;

/// Which side of an open run's travel the kerf stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JetSide {
    #[default]
    Center,
    Left,
    Right,
}

/// The shape of the leads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JetLead {
    #[default]
    Arc,
    Straight,
}

/// One contour's own automatic tabs (#4585): the closed contour nearest
/// `near` (world X, Y) takes `auto` in place of the operation's; `None`
/// turns the automatic tabs off for that contour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabOverrideOp {
    pub near: [f64; 2],
    pub auto: Option<AutoTabs>,
}

/// Tabs left as uncut gaps: the width (mm), `count` manual tabs with one
/// position each (world X, Y, near a closed contour), the automatic tabs
/// of each outer contour by count or by spacing (#4585), and the
/// contours that take their own. `suppress` (#5169) leaves out the
/// automatic tab nearest each world X, Y. `start_offset` (#5318) moves
/// the first automatic tab of each contour that many mm along its cut
/// (0: where it always lay). The plasma, laser and waterjet profiles
/// keep the same record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JetTabsOp {
    pub count: u32,
    pub width: f64,
    pub at: Vec<[f64; 2]>,
    pub auto: Option<AutoTabs>,
    pub overrides: Vec<TabOverrideOp>,
    pub suppress: Vec<[f64; 2]>,
    pub start_offset: f64,
}

impl JetTabsOp {
    /// The generator's tabs from the op's.
    #[must_use]
    pub fn to_sheet(&self) -> JetTabs {
        JetTabs {
            count: self.count,
            width: self.width,
            at: self.at.iter().map(|p| Point2::new(p[0], p[1])).collect(),
            auto: self.auto,
            overrides: self.overrides.iter().map(|o| TabOverride { near: Point2::new(o.near[0], o.near[1]), auto: o.auto }).collect(),
            suppress: self.suppress.iter().map(|p| Point2::new(p[0], p[1])).collect(),
            start_offset: self.start_offset,
        }
    }

    /// The by-name refusal of the tabs' numbers, the same words the
    /// generator's door gives in `voice`. `None` when they are sane.
    #[must_use]
    pub fn refusal(&self, voice: Voice) -> Option<String> {
        self.to_sheet().door(voice).err().map(|e| e.to_string())
    }

    /// Does a tab, an override or a suppression state a world X, Y of the
    /// source contour?
    #[must_use]
    pub fn carries_xy(&self) -> bool {
        !self.at.is_empty() || !self.overrides.is_empty() || !self.suppress.is_empty()
    }

    /// Structural sanity (no world): the generator's door, yes / no.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.refusal(Voice::WATERJET).is_none()
    }
}

/// The waterjet profile's parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterjetOp {
    /// The jet-off travel plane.
    pub clearance_z: Height,
    /// The sheet's top: the plane the cut rides.
    pub top_z: Height,
    /// The sheet's bottom: nothing steps down to it - a waterjet cut goes
    /// through in one pass.
    pub bottom_z: Height,
    /// The kerf width override, mm; `None` reads the nozzle tool's
    /// diameter (its kerf width).
    pub kerf: Option<f64>,
    /// Post G41/G42 for the control to offset, instead of the computer's
    /// offset path.
    pub control_comp: bool,
    /// Outer contours counter-clockwise and holes clockwise.
    pub reversed: bool,
    pub lead: JetLead,
    /// Lead-in / lead-out length, mm; 0 = none.
    pub lead_in: f64,
    pub lead_out: f64,
    /// The kerf side of open runs.
    pub open_side: JetSide,
    /// `None` = no tabs.
    pub tabs: Option<JetTabsOp>,
    /// Cut feed, mm/min (the stated cut data).
    pub feed: f64,
    /// The pierce dwell and the abrasive's delay before it, s.
    pub pierce_time: f64,
    pub abrasive_delay: f64,
    /// Take the kerf, the feed and the two dwells from the nozzle's
    /// recipe for the stock material and the sheet thickness (#3047).
    pub use_recipe: bool,
    /// Arcs sent as chords within this tolerance, mm; `None` keeps them.
    pub linearize: Option<f64>,
    /// The operation's start and exit picks (#3339).
    pub picks: PathPicks,
    /// Corner loops at the sharp outside corners, and the overcut past
    /// the start of each closed contour, mm (#4584).
    pub finish: crate::sheet::ContourFinish,
    /// The lead styles, the corner and edge starts, the lead overrides
    /// of single contours and the manual cut sequence (#5107). The
    /// default is the cut of each earlier file.
    pub leads: LeadPlan,
    /// The path rules and action points (#5052): feed factors only - a
    /// THC lock or a named signal is refused by name. Default none.
    pub rules: PathRules,
}

/// The by-name refusal of a sheet lead plan's numbers (#5107), the same
/// words the generator's door gives in `voice`: under G41/G42 a lead
/// override shorter than the kerf radius is refused, the kerf being the
/// op's override or else the mounted tool's diameter. `None` when sane.
#[must_use]
pub fn leads_refusal(leads: &LeadPlan, control_comp: bool, kerf: Option<f64>, voice: Voice) -> Option<String> {
    let straight_min = control_comp.then_some(kerf).flatten().map(|k| k * 0.5);
    leads.door(voice, straight_min).err().map(|e| e.to_string())
}

/// The by-name refusal of a sheet op's path rules (#5052), the words
/// of the generator's door in `voice`. `None` when they are sane.
#[must_use]
pub fn sheet_rules_refusal(rules: &PathRules, voice: Voice, control_comp: bool) -> Option<String> {
    crate::waterjet::rules_door(rules, voice, control_comp).err().map(|e| e.to_string())
}

impl WaterjetOp {
    /// The command door's refusal by name: an exit pick under G41/G42
    /// (#3983), the tabs, the finish, the lead plan's numbers in the
    /// generator's words (#5107), then the path rules (#5052). `None`
    /// when all are sane.
    #[must_use]
    pub fn refusal(&self) -> Option<String> {
        self.pick_refusal()
            .or_else(|| self.tabs.as_ref().and_then(|t| t.refusal(Voice::WATERJET)))
            .or_else(|| self.finish.refusal_under(self.control_comp).map(|why| format!("Waterjet Profile: {why}")))
            .or_else(|| self.leads_refusal_with(None))
            .or_else(|| sheet_rules_refusal(&self.rules, Voice::WATERJET, self.control_comp))
    }

    /// The by-name refusal of a pick that the jet cut does not take
    /// beside another setting (#3983, as the plasma's #3334): an exit pick
    /// under control compensation. The generator refuses the same pair;
    /// this is the command door's early word. `None` when the picks are
    /// taken.
    #[must_use]
    pub fn pick_refusal(&self) -> Option<String> {
        let exit = self.picks.first(crate::path_picks::PickRole::Exit)?;
        self.control_comp.then(|| {
            format!(
                "Waterjet Profile: exit point ({:.3}, {:.3}): {}",
                exit.xy.x,
                exit.xy.y,
                camcraft_motion::sheet::picks::EXIT_WITH_CONTROL_COMP
            )
        })
    }

    /// [`leads_refusal`] in the waterjet's voice, with the mounted
    /// nozzle's diameter when the op states no kerf.
    #[must_use]
    pub fn leads_refusal_with(&self, nozzle_diameter: Option<f64>) -> Option<String> {
        leads_refusal(&self.leads, self.control_comp, self.kerf.or(nozzle_diameter), Voice::WATERJET)
    }

    /// Structural sanity (no world): every number finite and in range.
    /// The motion crate's door repeats the refusals by name at
    /// generation; this is the command door's yes / no.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        let nneg = |v: f64| v.is_finite() && v >= 0.0;
        let pos = |v: f64| v.is_finite() && v > 0.0;
        self.clearance_z.is_sane()
            && self.top_z.is_sane()
            && self.bottom_z.is_sane()
            && self.kerf.is_none_or(pos)
            && nneg(self.lead_in)
            && nneg(self.lead_out)
            && pos(self.feed)
            && nneg(self.pierce_time)
            && nneg(self.abrasive_delay)
            && self.linearize.is_none_or(pos)
            && self.tabs.as_ref().is_none_or(JetTabsOp::is_sane)
            && self.picks.refusal().is_none()
            && self.finish.refusal().is_none()
            && sheet_rules_refusal(&self.rules, Voice::WATERJET, self.control_comp).is_none()
            && self.leads_refusal_with(None).is_none()
    }
}
