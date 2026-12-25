//! The command layer of nclint: each lint action is a command with a typed request and a typed
//! result, so that the app, MCP and the CLI call the same code (the "everything is a command"
//! shape of `crates/app`, without a document or undo: a lint changes nothing). Our own design
//! for the CamCraft fold-in (#6873).

pub mod dto;
mod lint;
pub mod render;

use thiserror::Error;

use crate::read::ReadError;
use crate::rules;

pub use dto::{
    ControlInfo, ControlList, FindingReport, Level, LintReport, ProgramReport, Suggestion,
};
pub use lint::{Lint, ListControls, Program, RenderReport, RuleSource};
pub use render::ReportFormat;

/// One nclint action: a typed request that runs to a typed result or a clean error.
pub trait Command {
    type Output;

    /// The stable name of the command (for logs, MCP and scripts).
    fn name(&self) -> &'static str;

    /// Runs the command. It reads files only through bounded reads, and never panics.
    fn run(&self) -> Result<Self::Output, CommandError>;
}

/// A command was refused; the text names the cause.
#[derive(Debug, Error)]
pub enum CommandError {
    /// The rule set could not be found, read or parsed.
    #[error(transparent)]
    Rules(#[from] rules::Error),
    /// A program file could not be read as text within its limit.
    #[error(transparent)]
    Read(#[from] ReadError),
    /// A lint request named no program.
    #[error("no program to lint")]
    NoProgram,
    /// The report could not be serialized.
    #[error("cannot write the report as JSON: {0}")]
    Serialize(String),
}
