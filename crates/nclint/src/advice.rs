//! Guidance of a rule for the user (why it matters, fixes). Original design (CamCraftLabs#34, #10);
//! the guidance text is in our own words. Folded in from CamCraftLabs crates/camcraft-nclint
//! (#6873).

use serde::Deserialize;

/// How serious a finding is for the user, most serious first. The same scale as the shared
/// finding form of CamCraftLabs#34, kept here so that the crate needs no Labs crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Impact {
    /// Can hurt a person or the machine (crash, gouge into the fixture, wrong tool).
    Unsafe,
    /// The program or part will fail: an alarm, a stop, a scrapped part.
    WillFail,
    /// Works, but costs time, tool life or surface quality.
    Costly,
    /// Worth knowing; no action is needed.
    Note,
}

/// One suggested fix, as written in a rule file.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct SuggestSpec {
    pub fix: String,
    pub trade_off: String,
    /// `false` when the tool cannot be sure the fix suits the job.
    #[serde(default = "yes")]
    pub sure: bool,
}

fn yes() -> bool {
    true
}

/// The user-facing part of a rule. All parts are optional when a rule file is read; the shipped
/// rule files must have them all (a test checks it), and [`Advice::is_complete`] says whether
/// a rule has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Advice {
    /// Impact on the shared scale (the rule's own `severity` stays the gate: an `error` fails
    /// the lint run).
    pub impact: Option<Impact>,
    pub why: Option<String>,
    pub suggest: Vec<SuggestSpec>,
    /// Why no safe fix can be offered, for a rule that has no `suggest`.
    pub no_safe_suggestion: Option<String>,
}

impl Advice {
    /// Impact, why, and either a fix or the reason for none.
    pub fn is_complete(&self) -> bool {
        self.impact.is_some()
            && self.why.as_deref().is_some_and(|w| !w.trim().is_empty())
            && (!self.suggest.is_empty() != self.no_safe_suggestion.is_some())
    }
}
