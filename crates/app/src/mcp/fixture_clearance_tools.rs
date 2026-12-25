//! MCP fixture clearance tools (#7223): report minimum signed distances
//! from each tool and holder to fixtures per operation and per drill hole,
//! and configure the document/setup clearance warning threshold.
//!
//! Provenance: our own tool surface over `crate::fixture_clearance`.

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{opt_str, Tool};
use crate::fixture_clearance::{self, SetFixtureClearanceThreshold, DEFAULT_THRESHOLD_MM};
use crate::script::{fnum, Env};
use crate::setup;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "get_fixture_clearance",
        description: "Compute the minimum signed distance (mm; positive = clearance, negative = collision) from cutter, shank, holder, and spindle housing to every fixture (vise jaws, parallels, clamps, table) per operation and per drill hole, using the exact collision geometry. Clearances below the configured threshold (default 0.5 mm) are listed as warnings; unchecked or ungenerated operations and setups without fixtures are marked not_checked, never pass. Pass setup to scope to one declared setup, and optional threshold_mm to override the warning threshold for this call.",
        schema: s_get_fixture_clearance,
        run: get_fixture_clearance,
    },
    Tool {
        name: "set_fixture_clearance_threshold",
        description: "Set the minimum fixture clearance warning threshold (mm; default 0.5 mm) for the document or one declared setup. Pass threshold_mm as null to reset to default (or follow the document for a setup).",
        schema: s_set_threshold,
        run: set_fixture_clearance_threshold,
    },
];

fn opt_threshold(a: &Map<String, Value>) -> Result<Option<f64>, String> {
    match a.get("threshold_mm") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v.as_f64().ok_or("\"threshold_mm\" must be a number in mm (or null)")?;
            fixture_clearance::validate_threshold(n).map(Some)
        }
    }
}

fn get_fixture_clearance(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup_name = opt_str(a, "setup")?;
    if let Some(s) = setup_name
        && !setup::exists(env.session.world(), s)
    {
        return Err(format!("no setup named '{s}' in this document"));
    }
    let threshold = opt_threshold(a)?;
    match setup_name {
        Some(s) => {
            let rep = match threshold {
                Some(mm) => fixture_clearance::for_setup_with_threshold(env.session.world(), Some(s), mm),
                None => fixture_clearance::for_setup(env.session.world(), Some(s)),
            };
            Ok(rep.to_json())
        }
        None => Ok(fixture_clearance::program_with_threshold(env.session.world(), threshold).to_json()),
    }
}

fn set_fixture_clearance_threshold(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup_name = opt_str(a, "setup")?;
    if !a.contains_key("threshold_mm") {
        return Err("\"threshold_mm\" is required (number in mm, or null to reset)".into());
    }
    let mm = opt_threshold(a)?;
    let cmd = SetFixtureClearanceThreshold::new(env.session.world(), setup_name, mm).map_err(cmd_err)?;
    env.session.execute(cmd);
    let effective = fixture_clearance::threshold_of(env.session.world(), setup_name);
    Ok(json!({
        "setup": setup_name,
        "threshold_mm": fnum(effective),
        "default_mm": fnum(DEFAULT_THRESHOLD_MM),
    }))
}

fn s_get_fixture_clearance() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "Optional declared setup name; omitted reports all setups in program order." },
            "threshold_mm": { "type": "number", "description": "Optional clearance warning threshold override in mm (default: configured threshold, 0.5 mm)." }
        }),
        &[],
    )
}

fn s_set_threshold() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "Optional declared setup name; omitted sets the document-wide default." },
            "threshold_mm": { "type": ["number", "null"], "description": "Warning threshold in mm (0..=1000), or null to reset to default / follow document." }
        }),
        &["threshold_mm"],
    )
}
