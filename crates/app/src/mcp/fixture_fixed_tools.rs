//! `set_fixture_fixed`: say whether a fixture stands still while a rotary
//! turns the work (a table block, a tailstock base) or turns with it (a
//! chuck, the default) - through `SetFixtureFixed`, the command the
//! Fixtures page's "fixed" switch runs. One undo step. The index-swing
//! gate judges a fixed fixture in the machine frame, so it is not swept
//! about the rotary line with the work.
//!
//! Provenance: our own JSON surface over CamCraft's fixture command; no
//! vendor material consulted.

use super::setup_tools::cmd_err;
use super::tools::{req_str, Tool};
use crate::commands::SetFixtureFixed;
use crate::fixture;
use crate::model;
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_fixture_fixed",
    description: "Say whether a fixture stands still while a rotary turns the work: \"fixed\": true for steel on the table beside the rotary (a tool-setting block, a tailstock base), false (the default of every fixture) for steel that turns with the part (a chuck). The index-swing check sweeps a turning fixture about the rotary line and judges a fixed one where it stands; a fixed fixture the swinging work would hit is still refused at the post, by name. get_job and get_fixture_findings show \"fixed\" on each fixture. One undo step; asking for the state it already has changes nothing, adds no undo step and answers \"changed\": false. Refused by name: an unknown model, a model that is not a fixture, the machine table, a missing or non-boolean \"fixed\".",
    schema: s_set_fixture_fixed,
    run: set_fixture_fixed,
}];

fn set_fixture_fixed(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let fixed = match a.get("fixed") {
        Some(Value::Bool(b)) => *b,
        None | Some(Value::Null) => return Err("\"fixed\" is required: true or false".into()),
        Some(other) => return Err(format!("\"fixed\" must be true or false, got {other}")),
    };
    // The command's own refusals first (unknown, not a fixture, the table).
    let cmd = SetFixtureFixed::new(env.session.world(), name, fixed).map_err(cmd_err)?;
    let now = model::find_by_name(env.session.world(), name)
        .and_then(|e| fixture::def_of(env.session.world(), &e))
        .is_some_and(|d| d.fixed);
    // The state it already has: no command, so no empty undo step.
    if now == fixed {
        return Ok(json!({ "fixture": name, "fixed": fixed, "changed": false }));
    }
    env.session.execute(cmd);
    Ok(json!({ "fixture": name, "fixed": fixed, "changed": true }))
}

fn s_set_fixture_fixed() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "A fixture's name." },
            "fixed": { "type": "boolean", "description": "true: the fixture stands still while the rotary turns the work; false: it turns with the work." }
        },
        "required": ["name", "fixed"],
        "additionalProperties": false
    })
}
