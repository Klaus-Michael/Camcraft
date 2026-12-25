//! camcraft-nclint: checks posted G-code against control dialect rules (facts from control
//! manuals, kept as JSON data). Fold-in form of the Labs `nc-lint` engine (CamCraftLabs#10).
//! Original design over RS-274 / ISO 6983 and the manuals of the controls; no third-party code.
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).
//!
//! The small stable API: [`RuleSet::load`] (or [`RuleSet::builtin`]) and [`lint`], which return
//! [`Finding`]s with the line, the rule id and the cited fact (document and page). Callers (the
//! app, MCP, the `nclint` CLI) use the typed commands of [`command`].

pub mod advice;
mod builtin;
pub mod check;
mod check_codes;
pub mod command;
pub mod frame;
pub mod heidenhain;
pub mod read;
pub mod rules;
pub mod source;
pub mod state;
pub mod token;
mod trigger;

pub use advice::{Advice, Impact};
pub use check::{Finding, lint};
pub use command::{Command, CommandError};
pub use rules::{Error, RuleSet, Severity};
