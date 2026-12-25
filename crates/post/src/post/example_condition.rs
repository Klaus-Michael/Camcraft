//! The notice for a wire EDM section that selects an EXAMPLE condition
//! row of the machine file (#3596): a diagnostic that does not block the
//! post, for the app to show next to the posted program.
//!
//! Provenance: original. The EXAMPLE rule is the one the Sodick wire posts
//! already apply to the row's `notes` (#3214, `assets/posts/sodick-wire.cps`
//! `conditionNotes`); the row is found by its exact id, as the app picks it
//! (#4662). Each post `message()` and `WARN` blocks the post, so this rule
//! lives here, outside the script, and fills `PostOutput::notices`.

use super::cnc::Record;
use serde_json::Value;

/// One notice for each operation and EXAMPLE condition row it selects, in
/// stream order. A row whose notes do not start with `EXAMPLE` (case and
/// leading blanks ignored), an id the table does not hold, and a machine
/// with no condition table give none.
pub fn notices(records: &[Record], mch: &Value) -> Vec<String> {
    let rows = mch.pointer("/edm/conditions").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if rows.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    let mut op = String::new();
    let mut pending: Vec<String> = Vec::new();
    let mut flush = |op: &str, pending: &mut Vec<String>| {
        for id in pending.drain(..) {
            let who = if op.is_empty() { String::new() } else { format!("operation {op}: ") };
            let text = format!(
                "{who}uses EXAMPLE condition {id} of the machine file - its values are not your control's; replace the row with your control's condition before you cut"
            );
            if !out.contains(&text) {
                out.push(text);
            }
        }
    };
    for r in records {
        match r {
            Record::Param { name, value } if name == "OperationName" => {
                op = value.as_str().unwrap_or_default().to_owned();
            }
            Record::Param { name, value } if name == "EdmCondition" => {
                if let Some(id) = value.as_str().filter(|id| is_example(rows, id)) {
                    pending.push(id.trim().to_owned());
                }
            }
            // The rough's condition rides before its section opens, the
            // skims' inside it: the section's end names their operation.
            Record::Section { begin: false } => flush(&op, &mut pending),
            _ => {}
        }
    }
    flush(&op, &mut pending);
    out
}

/// Whether the row with this id says, at the start of its notes, that it
/// is an example.
fn is_example(rows: &[Value], id: &str) -> bool {
    let key = |s: &str| s.split_whitespace().collect::<String>().to_uppercase();
    rows.iter()
        .find(|row| row.get("id").and_then(Value::as_str).is_some_and(|r| key(r) == key(id)))
        .and_then(|row| row.get("notes").and_then(Value::as_str))
        .is_some_and(|notes| notes.trim_start().get(..7).is_some_and(|w| w.eq_ignore_ascii_case("EXAMPLE")))
}

#[cfg(test)]
#[path = "example_condition_tests.rs"]
mod tests;
