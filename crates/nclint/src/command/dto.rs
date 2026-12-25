//! The typed results of the nclint commands: plain data that the app, MCP and the CLI can show
//! or serialize (JSON field names are stable). Our own design for the CamCraft fold-in (#6873).

use serde::Serialize;

use crate::advice::Impact;
use crate::check::Finding;
use crate::rules::Severity;

/// One control that has a built-in rule set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlInfo {
    /// The control id that `--control` takes (for example `fanuc-0if-mc`).
    pub id: String,
    pub title: String,
    /// The number of rules in the set.
    pub rules: usize,
}

/// The result of [`super::ListControls`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ControlList {
    pub controls: Vec<ControlInfo>,
}

/// How serious a finding is: an `error` fails the lint run, a `warning` does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warning => "warning",
        }
    }
}

impl From<Severity> for Level {
    fn from(s: Severity) -> Self {
        match s {
            Severity::Error => Level::Error,
            Severity::Warning => Level::Warning,
        }
    }
}

/// A suggested fix of a finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub fix: String,
    pub trade_off: String,
    /// `false` when the tool cannot be sure that the fix suits the job.
    pub sure: bool,
}

/// One finding, as plain data.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FindingReport {
    /// 1-based line of the program.
    pub line: usize,
    pub rule: String,
    pub level: Level,
    pub message: String,
    /// The citation `<document> <edition> p.<printed_page or page>`.
    pub citation: String,
    /// The manual document of the rule's fact, and its PDF page.
    pub doc: String,
    pub page: u32,
    /// The rule's fact, in our own words.
    pub fact: String,
    /// The block as written.
    pub block: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub impact: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggest: Vec<Suggestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_safe_suggestion: Option<String>,
}

fn impact_name(i: Impact) -> &'static str {
    match i {
        Impact::Unsafe => "unsafe",
        Impact::WillFail => "will_fail",
        Impact::Costly => "costly",
        Impact::Note => "note",
    }
}

impl From<Finding> for FindingReport {
    fn from(f: Finding) -> Self {
        let (measured, limit) = match f.measured {
            Some((m, l)) => (Some(m), Some(l)),
            None => (None, None),
        };
        FindingReport {
            line: f.line,
            rule: f.rule,
            level: f.severity.into(),
            message: f.message,
            citation: f.source,
            doc: f.doc,
            page: f.page,
            fact: f.fact,
            block: f.block,
            measured,
            limit,
            impact: f.advice.impact.map(impact_name),
            why: f.advice.why,
            suggest: f
                .advice
                .suggest
                .into_iter()
                .map(|s| Suggestion {
                    fix: s.fix,
                    trade_off: s.trade_off,
                    sure: s.sure,
                })
                .collect(),
            no_safe_suggestion: f.advice.no_safe_suggestion,
        }
    }
}

/// The findings of one program.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProgramReport {
    /// The name of the program as the request gave it (a path or a label).
    pub name: String,
    pub errors: usize,
    pub warnings: usize,
    pub findings: Vec<FindingReport>,
}

impl ProgramReport {
    pub fn new(name: String, findings: Vec<FindingReport>) -> Self {
        let errors = findings.iter().filter(|f| f.level == Level::Error).count();
        ProgramReport {
            name,
            errors,
            warnings: findings.len() - errors,
            findings,
        }
    }
}

/// The result of [`super::Lint`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LintReport {
    /// The control id of the rule set.
    pub control: String,
    pub title: String,
    pub programs: Vec<ProgramReport>,
    pub errors: usize,
    pub warnings: usize,
}

impl LintReport {
    pub fn new(control: String, title: String, programs: Vec<ProgramReport>) -> Self {
        let errors = programs.iter().map(|p| p.errors).sum();
        let warnings = programs.iter().map(|p| p.warnings).sum();
        LintReport {
            control,
            title,
            programs,
            errors,
            warnings,
        }
    }

    /// `true` when a finding has the level `error` (the lint run fails).
    pub fn failed(&self) -> bool {
        self.errors > 0
    }
}
