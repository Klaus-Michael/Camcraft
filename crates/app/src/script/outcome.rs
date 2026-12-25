//! What a finished job script gives back: its value, its log lines and
//! its refusals. Moved out of `script/mod.rs` to keep that file from
//! growing (#5859). Provenance: our own batch lane contract.

use super::Env;
use serde_json::Value;
use std::cell::RefCell;
use std::rc::Rc;

/// A run's finished report: whether it stood up, what the script
/// printed, and what the last expression's value was (the REPL shape,
/// on purpose - a trailing `cam.report()` is the log of a job).
#[derive(Debug)]
pub struct ScriptOutcome {
    pub ok: bool,
    /// `null` where the script's last expression had no JSON shape.
    pub result: Value,
    pub logs: Vec<String>,
    /// Refusal text in engine order: a boot or eval error first, then
    /// what the verbs refused. A script that caught its errors still
    /// posts those lines here even if it ended well - the record is
    /// the host's, not the script's.
    pub errors: Vec<String>,
    /// #5859: `{reason, findings}` when a refused post ended the run: the
    /// line of `errors` and its findings, as the MCP tool error carries them.
    pub refusal: Option<Value>,
}

impl Env {
    /// #5859: keep the findings of a refused post for the answer of this
    /// call, and give its text, which the caller refuses with as before.
    pub(crate) fn refuse(&mut self, refused: crate::posting::Refusal) -> String {
        self.refused = refused.to_json(self.session.world());
        refused.reason
    }
}

pub(super) fn outcome(env: &Rc<RefCell<Env>>, result: Value, eval: Result<(), String>) -> ScriptOutcome {
    let mut e = env.borrow_mut();
    let mut refusal = None;
    if let Err(text) = eval {
        // An uncaught refusal already rode the errors list from the
        // dispatcher; the engine re-presenting it (decorated with the
        // Error: prefix and a place) is one event, not two.
        match e.errors.last() {
            Some(last) if text.contains(last) => refusal = crate::mcp::refusal_json(last, &e.refused),
            _ => e.errors.insert(0, text),
        }
    }
    let errors = std::mem::take(&mut e.errors);
    let ok = errors.is_empty();
    let logs = std::mem::take(&mut e.logs);
    drop(e);
    ScriptOutcome { ok, result, logs, errors, refusal }
}
