//! The planned and the posted value of a read-back row as JSON (#5859).
//! Provenance: CamCraft's own read-back report (`camcraft_gcode::readback::Compared`).

use camcraft_gcode::readback::{Compared, PlanValue};
use serde_json::{json, Value};

/// `{quantity, axis, unit, planned, posted}`, or null for a row that compares no such pair.
pub(super) fn to_json(c: Option<&Compared>) -> Value {
    let side = |v: &Option<PlanValue>| match v {
        None => Value::Null,
        Some(PlanValue::Mm(v)) => json!(v),
        Some(PlanValue::Number(n)) => json!(n),
        Some(PlanValue::Word(w)) => json!(w),
    };
    c.map_or(Value::Null, |c| {
        json!({
            "quantity": c.quantity.id(),
            "axis": c.quantity.axis(),
            "unit": c.quantity.unit(),
            "planned": side(&c.planned),
            "posted": side(&c.posted),
        })
    })
}

#[cfg(test)]
#[path = "compared_tests.rs"]
mod tests;
