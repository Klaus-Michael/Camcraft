//! The gate object's `ok` and `problems`, with the ops each problem names
//! (#4812). Provenance: our own design (the program gouge's reached-by op
//! list, carried to the script and MCP replies); no vendor material.

use crate::model;
use crate::posting::GateReport;
use crate::script::Env;
use serde_json::{json, Value};

/// `{ok, problem_kinds, problems}` of the gate (#5859: the kind name of
/// each problem, in order), and `problem_ops` when a problem names
/// ops: one list of operation labels for each problem, in the same order,
/// empty for a problem that names none. The labels are the ones every
/// other finding gives in `op`; the problem text names op keys, so the two
/// differ after an operation is renamed.
pub(super) fn gate_json(env: &Env, r: &GateReport) -> Value {
    let mut g = json!({ "ok": r.problems.is_empty(), "problem_kinds": r.kind_names(), "problems": r.problems });
    if r.problem_ops.is_empty() {
        return g;
    }
    let mut out: Vec<Vec<String>> = vec![Vec::new(); r.problems.len()];
    for (i, keys) in &r.problem_ops {
        if let Some(slot) = out.get_mut(*i) {
            *slot = keys
                .iter()
                .map(|k| model::find_by_name(env.session.world(), k).map_or_else(|| k.clone(), |e| model::operation_label(env.session.world(), k, &e)))
                .collect();
        }
    }
    g["problem_ops"] = json!(out);
    g
}
