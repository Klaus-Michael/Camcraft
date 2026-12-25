//! JSON views for [`crate::fixture_clearance`] (#7223).
//!
//! Provenance: our own serialization helpers over `fixture_clearance` types.

use serde_json::{json, Value};

use crate::script::fnum;
use crate::verify::clearance::{HoleClearance, PartClearance};
use crate::verify::FixturePart;

use super::{
    ClearanceNotChecked, ClearanceWarning, FixtureClearanceEntry, OpClearanceReport,
    ProgramClearanceReport, SetupClearanceReport,
};

/// Stable lowercase word for a [`FixturePart`] in clearance reports.
#[must_use]
pub const fn part_word(p: FixturePart) -> &'static str {
    match p {
        FixturePart::Flute => "cutter",
        FixturePart::Shank => "shank",
        FixturePart::Holder => "holder",
        FixturePart::Spindle => "spindle",
        FixturePart::Rapid => "cutter (rapid)",
    }
}

fn part_json(p: Option<PartClearance>) -> Value {
    match p {
        Some(c) => json!({
            "distance_mm": fnum(c.distance_mm),
            "move": c.move_index,
            "hole": c.hole,
            "position": [fnum(c.position[0]), fnum(c.position[1]), fnum(c.position[2])],
        }),
        None => Value::Null,
    }
}

fn hole_json(h: &HoleClearance) -> Value {
    json!({
        "hole": h.hole,
        "xy": [fnum(h.xy[0]), fnum(h.xy[1])],
        "distance_mm": fnum(h.distance_mm),
        "move": h.move_index,
        "part": part_word(h.part),
        "cutter_mm": h.cutter_mm.map(fnum),
        "shank_mm": h.shank_mm.map(fnum),
        "holder_mm": h.holder_mm.map(fnum),
        "spindle_mm": h.spindle_mm.map(fnum),
    })
}

fn entry_json(e: &FixtureClearanceEntry) -> Value {
    let cl = &e.clearance;
    let mut v = json!({
        "fixture": e.fixture,
        "min_distance_mm": fnum(cl.min_distance_mm),
        "min_part": part_word(cl.min_part),
        "move": cl.move_index,
        "hole": cl.hole,
        "position": [fnum(cl.position[0]), fnum(cl.position[1]), fnum(cl.position[2])],
        "cutter": part_json(cl.cutter),
        "shank": part_json(cl.shank),
        "holder": part_json(cl.holder),
        "spindle": part_json(cl.spindle),
        "geometry": if cl.used_mesh { "mesh" } else { "box" },
        "below_threshold": e.below_threshold,
        "collision": e.collision,
        "unjudged_moves": cl.unjudged_moves,
    });
    if !cl.holes.is_empty() {
        v["holes"] = Value::Array(cl.holes.iter().map(hole_json).collect());
    }
    v
}

fn op_json(op: &OpClearanceReport) -> Value {
    json!({
        "key": op.key,
        "name": op.name,
        "tool": op.tool,
        "checked": op.checked,
        "not_checked_reason": op.not_checked_reason,
        "fixtures": op.entries.iter().map(entry_json).collect::<Vec<_>>(),
    })
}

fn warning_json(w: &ClearanceWarning) -> Value {
    json!({
        "setup": w.setup,
        "op": w.op_key,
        "name": w.op_name,
        "fixture": w.fixture,
        "part": part_word(w.part),
        "distance_mm": fnum(w.distance_mm),
        "threshold_mm": fnum(w.threshold_mm),
        "move": w.move_index,
        "hole": w.hole,
        "message": w.message,
    })
}

fn not_checked_json(n: &ClearanceNotChecked) -> Value {
    json!({
        "setup": n.setup,
        "op": n.op_key,
        "reason": n.reason,
    })
}

impl SetupClearanceReport {
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "setup": self.setup,
            "status": self.status.word(),
            "threshold_mm": fnum(self.threshold_mm),
            "fixtures": self.fixtures,
            "operations": self.operations.iter().map(op_json).collect::<Vec<_>>(),
            "warnings": self.warnings.iter().map(warning_json).collect::<Vec<_>>(),
            "not_checked": self.not_checked.iter().map(not_checked_json).collect::<Vec<_>>(),
        })
    }
}

impl ProgramClearanceReport {
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "status": self.status.word(),
            "setups": self.setups.iter().map(SetupClearanceReport::to_json).collect::<Vec<_>>(),
            "warnings": self.warnings.iter().map(warning_json).collect::<Vec<_>>(),
            "not_checked": self.not_checked.iter().map(not_checked_json).collect::<Vec<_>>(),
        })
    }
}
