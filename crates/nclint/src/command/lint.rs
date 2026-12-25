//! The lint commands: list the built-in controls, lint programs against a rule set, and render
//! a report. Typed request in, typed result out. Our own design for the CamCraft fold-in (#6873).

use std::path::PathBuf;

use super::dto::{ControlInfo, ControlList, FindingReport, LintReport, ProgramReport};
use super::render::{ReportFormat, render};
use super::{Command, CommandError};
use crate::check::lint;
use crate::read::{MAX_PROGRAM_BYTES, read_text};
use crate::rules::RuleSet;

/// Where the rules of a lint run come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleSource {
    /// A rule set that ships with the crate, by control id ([`ListControls`] lists them).
    Builtin(String),
    /// A rule file on disk.
    File(PathBuf),
}

/// One program to lint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Program {
    /// A file on disk, read as UTF-8 text of at most [`MAX_PROGRAM_BYTES`].
    File(PathBuf),
    /// Program text that the caller holds already (for example a fresh post), with a name for
    /// the report.
    Text { name: String, text: String },
}

/// Lists the controls that have a built-in rule set, sorted by id.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListControls;

impl Command for ListControls {
    type Output = ControlList;

    fn name(&self) -> &'static str {
        "list_controls"
    }

    fn run(&self) -> Result<ControlList, CommandError> {
        let mut controls = Vec::new();
        for id in RuleSet::builtin_controls() {
            let set = RuleSet::builtin(id)?;
            controls.push(ControlInfo {
                id: id.to_string(),
                title: set.title,
                rules: set.rules.len(),
            });
        }
        controls.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(ControlList { controls })
    }
}

/// Lints one or more programs against one rule set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lint {
    pub rules: RuleSource,
    pub programs: Vec<Program>,
}

impl Command for Lint {
    type Output = LintReport;

    fn name(&self) -> &'static str {
        "lint"
    }

    /// Refuses the whole request (no partial report) when the rule set cannot be loaded or a
    /// program cannot be read: a report that leaves out a program would read as clean.
    fn run(&self) -> Result<LintReport, CommandError> {
        if self.programs.is_empty() {
            return Err(CommandError::NoProgram);
        }
        let set = match &self.rules {
            RuleSource::Builtin(id) => RuleSet::builtin(id)?,
            RuleSource::File(path) => RuleSet::load(path)?,
        };
        let mut programs = Vec::with_capacity(self.programs.len());
        for program in &self.programs {
            let (name, findings) = match program {
                Program::File(path) => {
                    let text = read_text(path, MAX_PROGRAM_BYTES)?;
                    (path.display().to_string(), lint(&text, &set))
                }
                Program::Text { name, text } => (name.clone(), lint(text, &set)),
            };
            let findings = findings.into_iter().map(FindingReport::from).collect();
            programs.push(ProgramReport::new(name, findings));
        }
        Ok(LintReport::new(set.control, set.title, programs))
    }
}

/// Renders a lint report as text in one of the [`ReportFormat`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderReport {
    pub report: LintReport,
    pub format: ReportFormat,
}

impl Command for RenderReport {
    type Output = String;

    fn name(&self) -> &'static str {
        "render_report"
    }

    fn run(&self) -> Result<String, CommandError> {
        render(&self.report, self.format)
    }
}
