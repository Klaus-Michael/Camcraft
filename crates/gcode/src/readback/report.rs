//! The report of one read-back: the status of each rule and the findings, each with its rule id and program line.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); fail-closed reporting per the Prime Directive.

use super::compared::Compared;

/// The rules of the read-back. The order is the order of the report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    /// The program parses.
    Readable,
    /// No rapid runs into the stock off the plan.
    RapidInStock,
    /// Travel that the post wrote itself stays above the clearance or retract floor.
    Clearance,
    /// Every move stays inside the stated stroke.
    TravelLimits,
    /// The program cuts nothing that the plan does not.
    PlanMatch,
    /// The program cuts everything that the plan does.
    Coverage,
    /// The control's path tolerance is tight enough.
    PathTolerance,
}

impl RuleId {
    pub const ALL: [RuleId; 7] = [
        RuleId::Readable,
        RuleId::RapidInStock,
        RuleId::Clearance,
        RuleId::TravelLimits,
        RuleId::PlanMatch,
        RuleId::Coverage,
        RuleId::PathTolerance,
    ];

    /// The stable text id of the rule, as messages, the MCP and the CLI show it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            RuleId::Readable => "readable",
            RuleId::RapidInStock => "rapid-in-stock",
            RuleId::Clearance => "clearance",
            RuleId::TravelLimits => "travel-limits",
            RuleId::PlanMatch => "plan-match",
            RuleId::Coverage => "coverage",
            RuleId::PathTolerance => "path-tolerance",
        }
    }

    /// The rule of a text id, or `None` for a text that names no rule.
    #[must_use]
    pub fn from_id(s: &str) -> Option<RuleId> {
        RuleId::ALL.into_iter().find(|r| r.id() == s)
    }
}

/// The verdict of one rule.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Pass,
    /// The rule has at least one finding.
    Fail,
    /// The rule did not judge this program; the reason says why. Never reads as passed.
    NotChecked(String),
}

/// One rule and its verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub rule: RuleId,
    pub status: Status,
}

/// One fact about the program that breaks a rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: RuleId,
    /// 1-based program line; never 0.
    pub line: usize,
    pub message: String,
    /// The planned and the posted value, when the finding compares such a pair (#5859). It takes no
    /// part in a verdict.
    pub compared: Option<Compared>,
}

impl Finding {
    pub(crate) fn with(self, compared: Option<Compared>) -> Finding {
        Finding { compared, ..self }
    }
}

/// Findings kept in a report; the others are counted in [`Report::more`].
pub const REPORT_CAP: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub checks: Vec<Check>,
    pub findings: Vec<Finding>,
    /// Findings past the cap of [`REPORT_CAP`].
    pub more: usize,
}

impl Report {
    /// No check failed. A report where nothing was judged also passes: see [`Report::unjudged`].
    #[must_use]
    pub fn passed(&self) -> bool {
        !self.checks.iter().any(|c| c.status == Status::Fail)
    }

    /// A failed check blocks the post.
    #[must_use]
    pub fn blocks_post(&self) -> bool {
        !self.passed()
    }

    /// `Some(reason)` when no rule judged this program: every check is not checked for the same cause.
    #[must_use]
    pub fn unjudged(&self) -> Option<&str> {
        let mut reason = None;
        for c in &self.checks {
            match (&c.status, reason) {
                (Status::NotChecked(r), None) => reason = Some(r.as_str()),
                (Status::NotChecked(r), Some(prev)) if prev == r.as_str() => {}
                _ => return None,
            }
        }
        reason
    }

    /// The status of one rule, if the report has it.
    #[must_use]
    pub fn status(&self, rule: RuleId) -> Option<&Status> {
        self.checks.iter().find(|c| c.rule == rule).map(|c| &c.status)
    }

    /// A report where every rule is not checked for one reason.
    pub(crate) fn not_checked(reason: &str) -> Report {
        Report {
            checks: RuleId::ALL.iter().map(|&rule| Check { rule, status: Status::NotChecked(reason.to_string()) }).collect(),
            findings: Vec::new(),
            more: 0,
        }
    }

    /// Sort findings by line, then rule; keep [`REPORT_CAP`] and count the rest.
    pub(crate) fn cap(&mut self) {
        self.findings.sort_by(|a, b| a.line.cmp(&b.line).then(a.rule.cmp(&b.rule)));
        if self.findings.len() > REPORT_CAP {
            self.more = self.more.saturating_add(self.findings.len() - REPORT_CAP);
            self.findings.truncate(REPORT_CAP);
        }
    }
}
