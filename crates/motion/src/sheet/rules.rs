//! Sheet path rules and action points (#4583): the declarative set of
//! rules that slow the cut and lock the torch height control (THC) at
//! sharp corners, small holes, the lead-in and the approach to the cut
//! end, and the manual action points that hold a feed factor or a named
//! signal over a stretch of one contour. [`super::rules_apply`] lays them
//! onto a contour's lit pieces.
//!
//! Provenance (public sources, behaviour only, our own words and code):
//! - LinuxCNC Plasma Primer: the THC must not chase the arc voltage
//!   where the torch slows - tight corners, small holes, and the end of
//!   a cut that runs into its own open kerf - so it is locked there;
//! - SheetCam TNG plasma manual: path rules (small circles, corners,
//!   before the cut end, on the lead-in) and action points placed along
//!   a contour.

use crate::cl::Signal;
use crate::geo2d::Point2;
use crate::machining2d::GenError;

use super::Voice;

/// Slow down and lock the THC around each corner of the part contour
/// whose included angle is under `angle` degrees: from `before` mm ahead
/// of the corner to `after` mm past it, at `feed` x the cut feed. With
/// `dwell` (#5053), the torch also stands still at the corner for that
/// many seconds (`None` = no dwell, the default).
#[derive(Clone, PartialEq)]
pub struct CornerRule {
    pub angle: f64,
    pub feed: f64,
    pub before: f64,
    pub after: f64,
    pub thc_lock: bool,
    pub dwell: Option<f64>,
}

/// The derived form, with `dwell` only when set: the op stamp hashes
/// this text, so a rule with no dwell keeps the stamp it had before
/// #5053 and its cached cut stays current.
impl std::fmt::Debug for CornerRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("CornerRule");
        d.field("angle", &self.angle)
            .field("feed", &self.feed)
            .field("before", &self.before)
            .field("after", &self.after)
            .field("thc_lock", &self.thc_lock);
        if let Some(w) = &self.dwell {
            d.field("dwell", w);
        }
        d.finish()
    }
}

/// The last `distance` mm of a contour's cut, and its lead-out.
#[derive(Clone, Debug, PartialEq)]
pub struct EndRule {
    pub distance: f64,
    pub feed: f64,
    pub thc_lock: bool,
}

/// The lead-in, from the pierce to the contour.
#[derive(Clone, Debug, PartialEq)]
pub struct LeadInRule {
    pub feed: f64,
    pub thc_lock: bool,
}

/// One manual action point: the stretch of the cut nearest `at` that
/// runs `length` mm on from there, at `feed` x the cut feed, with the
/// THC locked and / or a named signal held on.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionPoint {
    pub at: Point2,
    pub length: f64,
    pub feed: f64,
    pub thc_lock: bool,
    pub signal: Option<String>,
}

/// The rule set of one sheet cut. The default is no rule at all: the
/// cut is laid down exactly as without this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathRules {
    /// Lock the THC over the whole cut of each small hole (the small-hole
    /// rule's own feed factor stays the operation's).
    pub small_hole_thc_lock: bool,
    pub corner: Option<CornerRule>,
    pub cut_end: Option<EndRule>,
    pub lead_in: Option<LeadInRule>,
    pub actions: Vec<ActionPoint>,
}

fn factor_ok(f: f64) -> bool {
    f.is_finite() && f > 0.0 && f <= 1.0
}

fn len_ok(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}

impl PathRules {
    /// No rule and no action point: the cut is untouched.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.small_hole_thc_lock && self.corner.is_none() && self.cut_end.is_none() && self.lead_in.is_none() && self.actions.is_empty()
    }

    /// Does any rule or point slow the feed?
    #[must_use]
    pub fn slows(&self) -> bool {
        self.corner.as_ref().is_some_and(|c| c.feed < 1.0)
            || self.cut_end.as_ref().is_some_and(|c| c.feed < 1.0)
            || self.lead_in.as_ref().is_some_and(|c| c.feed < 1.0)
            || self.actions.iter().any(|a| a.feed < 1.0)
    }

    /// The door: every refusal of the numbers by name, before any
    /// geometry is read.
    pub fn door(&self, v: Voice) -> Result<(), GenError> {
        let bad = |w: String| Err(v.invalid(format!("path rules: {w}")));
        let factor = |name: &str, f: f64| {
            if factor_ok(f) { Ok(()) } else { bad(format!("the {name} feed factor must lie in (0, 1] (it is {f})")) }
        };
        if let Some(c) = &self.corner {
            factor("corner", c.feed)?;
            if !(c.angle.is_finite() && c.angle > 0.0 && c.angle < 180.0) {
                return bad(format!("the corner angle must lie between 0 and 180 degrees (it is {})", c.angle));
            }
            if !(len_ok(c.before) && len_ok(c.after)) || c.before + c.after <= 0.0 {
                return bad(format!(
                    "the corner rule needs a distance before or after the corner, each zero or more (they are {} and {})",
                    c.before, c.after
                ));
            }
            if let Some(w) = c.dwell.filter(|w| !crate::cl::mark_dwell_ok(*w)) {
                return bad(format!(
                    "the corner dwell must lie from 0.001 to {} s (it is {w}) - clear it for no dwell",
                    crate::cl::MAX_MARK_DWELL
                ));
            }
        }
        if let Some(e) = &self.cut_end {
            factor("cut end", e.feed)?;
            if !(e.distance.is_finite() && e.distance > 0.0) {
                return bad(format!("the cut end distance must be a positive number (it is {})", e.distance));
            }
        }
        if let Some(l) = &self.lead_in {
            factor("lead-in", l.feed)?;
        }
        for (i, a) in self.actions.iter().enumerate() {
            let n = i + 1;
            factor(&format!("action point A{n}"), a.feed)?;
            if !(a.at.x.is_finite() && a.at.y.is_finite()) {
                return bad(format!("action point A{n} has no finite position"));
            }
            if !(a.length.is_finite() && a.length > 0.0) {
                return bad(format!("action point A{n} needs a positive length (it is {})", a.length));
            }
            if let Some(s) = a.signal.as_ref().filter(|s| !Signal::name_ok(s)) {
                return bad(format!(
                    "action point A{n}: the signal name {s:?} must be 1-{} of A-Z, 0-9 and _ (a letter first, not THC)",
                    crate::cl::SIGNAL_NAME_MAX
                ));
            }
            if a.feed >= 1.0 && !a.thc_lock && a.signal.is_none() {
                return bad(format!("action point A{n} does nothing - give it a feed factor under 1, a THC lock or a signal"));
            }
        }
        Ok(())
    }
}
