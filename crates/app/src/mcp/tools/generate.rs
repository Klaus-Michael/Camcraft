//! The MCP `generate` tool (#6837): one operation, the operations that are not current, or the whole program through the app's RegenerateProgram (#6827); our own tool over our own commands.

use serde_json::{json, Map, Value};

use crate::commands::RegenerateProgram;
use crate::model;
use crate::script::{api, Env};

pub(in crate::mcp) fn schema() -> Value {
    super::obj(
        json!({
            "name": { "type": "string", "description": "Operation name; omit for every operation that is not current." },
            "all": { "type": "boolean", "description": "Regenerate every operation of the program, current or not, as one undo step. Not with name." }
        }),
        &[],
    )
}

pub(in crate::mcp) fn generate(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = super::opt_str(a, "name")?;
    if wants_all(a)? {
        if name.is_some() {
            return Err("give name or all, not both".to_owned());
        }
        let command = RegenerateProgram::new(env.session.world());
        let mut out = program_outcome(env, command)?;
        // #6374 S4: a note on an operation whose holes hold a modeled thread.
        if let Some(ops) = out.get_mut("generated") {
            crate::mcp::op_thread_notes::annotate(env, ops);
        }
        return Ok(out);
    }
    let args = name.map(|n| vec![json!(n)]).unwrap_or_default();
    let mut ops = api::v_generate(env, args)?;
    // #6374 S4: a note on an operation whose holes hold a modeled thread.
    crate::mcp::op_thread_notes::annotate(env, &mut ops);
    Ok(json!({ "generated": ops }))
}

/// `all: true` asks for the whole program; `false` or no `all` is the
/// generate of before #6837.
pub(in crate::mcp) fn wants_all(a: &Map<String, Value>) -> Result<bool, String> {
    match a.get("all") {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(other) => Err(format!("\"all\" must be true or false, got {other}")),
    }
}

/// Land a whole-program regeneration as one undo step and answer it the
/// way every generate answers (#6127): the operations it regenerated, or
/// an error with one line per refusal, then `generated: A, B`. The
/// synchronous tool and the background lane both answer through here.
pub(in crate::mcp) fn program_outcome(env: &mut Env, command: RegenerateProgram) -> Result<Value, String> {
    let names: Vec<String> = command.regenerated_names().map(str::to_owned).collect();
    let refused: Vec<String> = command.refusals().iter().map(|(name, why)| format!("{name} - {why}")).collect();
    if !command.is_empty() {
        env.session.execute(command);
    }
    if let Some(text) = api::outcome_text(&refused, &names) {
        return Err(text);
    }
    let ops: Vec<Value> = names
        .iter()
        .filter_map(|name| model::find_by_name(env.session.world(), name).map(|e| api::op_view(env, name, &e, false)))
        .collect();
    Ok(json!({ "generated": ops }))
}
