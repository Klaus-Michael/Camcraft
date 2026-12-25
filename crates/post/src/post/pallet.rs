//! The pallet-change manifest law (#5556): a named pallet (`PARAM Pallet`)
//! posted through a script that does not declare `palletChange = true`
//! would cut the next section on the loaded pallet, so the engine warns
//! by name. Follows the `manual_load.rs` pattern using `Script::eval_src`
//! so `js.rs` stays unchanged.
//!
//! Provenance: this engine's manifest-flag pattern (`manualLoadTools`,
//! `afterModes`) and issue #5556. No vendor material.

use super::js::{is_true, Script};
use super::PostError;
use serde_json::Value;
use std::collections::BTreeMap;

/// A stated pallet name (#5556). Blank and null are unstated. `0` counts.
pub(super) fn stated_pallet(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        other => Some(other.to_string()),
    }
}

/// True when the script declares `palletChange = true`.
pub(super) fn voiced(s: &mut Script) -> Result<bool, PostError> {
    Ok(is_true(&s.eval_src("typeof palletChange !== 'undefined' && palletChange === true")?))
}

/// Return the warning text when `value` names a pallet and `s` does not
/// declare `palletChange = true`.
pub(super) fn check(
    s: &mut Script,
    base: &BTreeMap<String, Value>,
    value: &Value,
) -> Result<Option<String>, PostError> {
    let Some(pallet) = stated_pallet(value) else {
        return Ok(None);
    };
    if voiced(s)? {
        return Ok(None);
    }
    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
    let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
    Ok(Some(format!(
        "{who}names pallet {pallet}, but this post script does not declare palletChange (it does not read PARAM Pallet) - use a post that reads it"
    )))
}
