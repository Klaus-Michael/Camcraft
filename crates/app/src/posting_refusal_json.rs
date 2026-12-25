//! #5859 I4: the findings of a refused post in the shape of the verify
//! tool's findings, for the MCP, script and CLI answers.
//! Provenance: our own answer contract.

use super::gate_kind::{gate_finding_of, GateProblemKind};
use super::Refusal;
use crate::model;
use crate::post::{engine::PostOutput, PostWarning};
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

impl Refusal {
    /// Each finding as verify gives it: `op`, `move`, `kind`, `message` and
    /// `blocks_post`, with `gate_kind` (and `ops`) for a gate problem. Empty
    /// when the refusal has only its words.
    #[must_use]
    pub fn to_json(&self, world: &World) -> Vec<Value> {
        let gate = self.gate.iter().map(|p| {
            let labels: Vec<String> = p.ops.iter().map(|key| label(world, key)).collect();
            gate_finding_of(p.kind.map(GateProblemKind::name), &p.text, &labels)
        });
        gate.chain(self.findings.iter().chain(&self.beside).map(|w| warning_json(world, w))).collect()
    }
}

/// An engine warning as a verify finding. `op` is the operation's label, as
/// verify gives it; the text keeps the key that the refusal names.
pub(crate) fn warning_json(world: &World, w: &PostWarning) -> Value {
    let mut f = w.to_json();
    if let Some(info) = &w.info {
        f["op"] = json!(label(world, &info.op));
    }
    f
}

/// The engine's findings with each text as its refusal shows it: a script's
/// `message()` is marked, cleaned and bounded (#8341), as in the reason.
pub(crate) fn shown_findings(out: &PostOutput) -> Vec<PostWarning> {
    let shown = |(i, w): (usize, &PostWarning)| PostWarning { text: out.format_warning(i), info: w.info.clone() };
    out.findings.iter().enumerate().map(shown).collect()
}

fn label(world: &World, key: &str) -> String {
    model::find_by_name(world, key).map_or_else(|| key.to_owned(), |e| model::operation_label(world, key, &e))
}
