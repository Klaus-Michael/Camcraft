//! The plasma path rules, action points and cached signal spans in the
//! project file (#4583): plain keys, absent when off - the additive law
//! of `plasma_dto`. The MCP params patch reads the same keys.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use serde::{Deserialize, Serialize};

use crate::cl::{Signal, SignalSpan, TorchDwell};
use crate::geo2d::Point2;
use crate::plasma::{ActionPoint, CornerRule, EndRule, LeadInRule};

/// Slow down (and lock the THC) round each corner sharper than `angle`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CornerRuleDto {
    /// Included angle, degrees: corners under it take the rule.
    pub angle: f64,
    /// Feed factor, (0, 1].
    pub feed: f64,
    /// mm before / after the corner.
    pub before: f64,
    pub after: f64,
    #[serde(default)]
    pub thc_lock: bool,
    /// #5053: the dwell at each ruled corner, seconds. Absent = none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dwell: Option<f64>,
}

impl CornerRuleDto {
    pub(super) fn from_rule(r: &CornerRule) -> Self {
        CornerRuleDto { angle: r.angle, feed: r.feed, before: r.before, after: r.after, thc_lock: r.thc_lock, dwell: r.dwell }
    }

    pub(super) fn to_rule(&self) -> CornerRule {
        CornerRule {
            angle: self.angle,
            feed: self.feed,
            before: self.before,
            after: self.after,
            thc_lock: self.thc_lock,
            dwell: self.dwell,
        }
    }
}

/// One cached torch dwell (#5053): the lit move it follows, seconds.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TorchDwellDto {
    pub at: u64,
    pub seconds: f64,
}

impl TorchDwellDto {
    pub(super) fn from_dwell(d: &TorchDwell) -> Self {
        TorchDwellDto { at: d.at as u64, seconds: d.secs }
    }

    /// `None` when the index does not fit: the path reads stale.
    pub(super) fn to_dwell(&self) -> Option<TorchDwell> {
        Some(TorchDwell { at: usize::try_from(self.at).ok()?, secs: self.seconds })
    }
}

/// The last `distance` mm of each cut and its lead-out.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct EndRuleDto {
    pub distance: f64,
    pub feed: f64,
    #[serde(default)]
    pub thc_lock: bool,
}

impl EndRuleDto {
    pub(super) fn from_rule(r: &EndRule) -> Self {
        EndRuleDto { distance: r.distance, feed: r.feed, thc_lock: r.thc_lock }
    }

    pub(super) fn to_rule(&self) -> EndRule {
        EndRule { distance: self.distance, feed: self.feed, thc_lock: self.thc_lock }
    }
}

/// Each lead-in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LeadInRuleDto {
    pub feed: f64,
    #[serde(default)]
    pub thc_lock: bool,
}

impl LeadInRuleDto {
    pub(super) fn from_rule(r: &LeadInRule) -> Self {
        LeadInRuleDto { feed: r.feed, thc_lock: r.thc_lock }
    }

    pub(super) fn to_rule(&self) -> LeadInRule {
        LeadInRule { feed: self.feed, thc_lock: self.thc_lock }
    }
}

/// One manual action point: the cut nearest (x, y), `length` mm on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ActionPointDto {
    pub x: f64,
    pub y: f64,
    pub length: f64,
    #[serde(default = "one")]
    pub feed: f64,
    #[serde(default)]
    pub thc_lock: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<String>,
}

fn one() -> f64 {
    1.0
}

impl ActionPointDto {
    pub(super) fn from_point(a: &ActionPoint) -> Self {
        ActionPointDto { x: a.at.x, y: a.at.y, length: a.length, feed: a.feed, thc_lock: a.thc_lock, signal: a.signal.clone() }
    }

    pub(super) fn to_point(&self) -> ActionPoint {
        ActionPoint {
            at: Point2::new(self.x, self.y),
            length: self.length,
            feed: self.feed,
            thc_lock: self.thc_lock,
            signal: self.signal.clone(),
        }
    }
}

/// One cached signal span: `THC` for the THC lock, else the signal name.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SignalSpanDto {
    pub signal: String,
    pub first: u64,
    pub last: u64,
}

impl SignalSpanDto {
    pub(super) fn from_span(g: &SignalSpan) -> Self {
        let signal = match &g.signal {
            Signal::ThcLock => "THC".to_owned(),
            Signal::Named(n) => n.clone(),
        };
        SignalSpanDto { signal, first: g.first as u64, last: g.last as u64 }
    }

    /// `None` when the stored span cannot be read: the path then reads
    /// stale and re-generates, never half-trusted.
    pub(super) fn to_span(&self) -> Option<SignalSpan> {
        let signal = if self.signal == "THC" {
            Signal::ThcLock
        } else if Signal::name_ok(&self.signal) {
            Signal::Named(self.signal.clone())
        } else {
            return None;
        };
        Some(SignalSpan { first: usize::try_from(self.first).ok()?, last: usize::try_from(self.last).ok()?, signal })
    }
}
