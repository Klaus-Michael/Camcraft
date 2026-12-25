//! #7999: the CL text keeps one record on each line. A stream in which a
//! `TOOL` name, a `PARAM` name or string value, or a `WARN` text holds a
//! control character is refused before it is written.
//! Provenance: our own record stream (docs/CNC-INTERMEDIATE.md), written here.

use super::cnc::{self, CncError, Record};
use serde_json::Value;

/// The stream as CL text, or the refusal of `check`.
pub fn text(records: &[Record]) -> Result<String, CncError> {
    check(records)?;
    Ok(cnc::serialize(records))
}

/// Refuses the first record whose text field holds a control character.
pub fn check(records: &[Record]) -> Result<(), CncError> {
    for (index, record) in records.iter().enumerate() {
        match record {
            Record::Tool { number, name } => {
                one_line(index + 1, &format!("the TOOL {number} name"), name)?;
            }
            Record::Param { name, value } => {
                one_line(index + 1, "a PARAM name", name)?;
                if let Value::String(t) = value {
                    one_line(index + 1, &format!("the PARAM {name} value"), t)?;
                }
            }
            Record::Warn { text, .. } => one_line(index + 1, "the WARN text", text)?,
            _ => {}
        }
    }
    Ok(())
}

fn one_line(record: usize, field: &str, value: &str) -> Result<(), CncError> {
    if value.chars().any(char::is_control) {
        let why = format!(
            "{field} {value:?} holds a control character. A record of the CL text is one line of printable text, so a line break can make more records. Remove the control character from the name or text."
        );
        return Err(CncError::Text { record, why });
    }
    Ok(())
}
