//! #6885: what a machine mount leaves unfit, as MCP `load_machine` reports
//! it - the agent's counterpart of the ribbon's mode-switch prompt. The
//! reading and the words are `crate::machine_modes`, so the two surfaces
//! cannot disagree.
//!
//! Provenance: our own reply shape; no vendor material.

use serde_json::{Value, json};

use crate::machine_modes::SwitchFindings;

/// `null` when nothing is mounted (a cleared machine leaves nothing to
/// judge), else the operations the new machine does not run, the post that
/// does not serve it, and the same lines the prompt shows.
pub(super) fn view(findings: Option<&SwitchFindings>) -> Value {
    let Some(findings) = findings else {
        return Value::Null;
    };
    json!({
        "kind": findings.kind.label(),
        "affected": findings.affected,
        "unfit": findings.unfit,
        "post": findings.post,
        "lines": findings.lines(),
        "fits": findings.fits(),
    })
}
