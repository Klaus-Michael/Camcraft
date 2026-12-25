//! The MCP tool of the gap between two fixtures (#8329): the same undoable
//! `ConfirmFixtureGap` that the Issues card runs.
//!
//! Provenance: our own tool surface over our own command.

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, req_str};
use crate::commands::ConfirmFixtureGap;
use crate::script::{Env, fnum};

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "confirm_fixture_gap",
    description: "Confirm that the gap under a fixture is right. Verify holds the post (gate kind fixture_stack) when a fixture under the part, or one that such a fixture stands on, is modelled over another fixture with a gap: on the machine it stands on the lower one, which is then higher than the checks read. Correct the heights when the model is wrong. Use this tool only when a person states that the gap is there on the machine. It stands for this setup and each lower fixture and distance that the finding names: another gap holds the post again. One undoable step; refused by name when the fixture has no gap that waits.",
    schema: s_confirm,
    run: confirm_fixture_gap,
}];

fn s_confirm() -> Value {
    obj(json!({ "name": { "type": "string", "description": "The upper fixture, which the finding names first." } }), &["name"])
}

fn confirm_fixture_gap(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let cmd = ConfirmFixtureGap::new(env.session.world(), name).map_err(cmd_err)?;
    let word = cmd.word().clone();
    let also: Vec<Value> = word.also.iter().map(|(over, gap)| json!({ "over": over, "gap": fnum(*gap) })).collect();
    env.session.execute(cmd);
    Ok(json!({ "fixture": name, "setup": word.setup, "over": word.over, "gap": word.gap.map(fnum), "also": also, "not_read": word.unread }))
}
