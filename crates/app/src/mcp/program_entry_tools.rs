//! MCP tools for Pause / Optional stop / Go home entries between operations (#155, #5802).
//! Runs `AddProgramEntry` and `EditProgramEntry` through session `History` so each call
//! is one undo step.
//! Provenance: our own tool surface over `commands::program_entry`.

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{opt_str, req_str, Tool};
use crate::commands::{AddProgramEntry, Command, CreateOperation, EditOperationParams, EditProgramEntry};
use crate::operation::{AfterOperation, OpParams};
use crate::program_entry;
use crate::project;
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "add_program_entry",
        description: "Insert a Pause (M0, \"program-stop\"), Optional stop (M1, \"optional-stop\") or Go home (\"go-home\") entry after an operation/entry or at the end of the active setup's list. One undo step.",
        schema: s_add_program_entry,
        run: add_program_entry,
    },
    Tool {
        name: "edit_program_entry",
        description: "Change a program entry's action (\"optional-stop\", \"program-stop\", \"go-home\") or whether it is suppressed. One undo step.",
        schema: s_edit_program_entry,
        run: edit_program_entry,
    },
];

pub(super) fn parse_after(word: &str) -> Result<AfterOperation, String> {
    match word {
        "none" => Ok(AfterOperation::None),
        "optional-stop" => Ok(AfterOperation::OptionalStop),
        "program-stop" => Ok(AfterOperation::ProgramStop),
        "go-home" => Ok(AfterOperation::GoHome),
        other => Err(format!(
            "\"after\" / \"action\" must be \"none\", \"optional-stop\", \"program-stop\" or \"go-home\", got {other:?}"
        )),
    }
}

/// Run `first`, then set `key`'s after action, as one undo step (#5802).
/// A failed after-action rolls the group back (#6879), so the caller sees
/// no change and both stacks stay as they were.
pub(super) fn execute_with_after(
    env: &mut Env,
    first: impl Command + 'static,
    key: &str,
    act: AfterOperation,
    label: String,
) -> Result<(), String> {
    env.session.history_mut().begin_group(label);
    env.session.execute(first);
    match EditOperationParams::with_after(env.session.world(), key, act) {
        Ok(acmd) => {
            env.session.execute(acmd);
            env.session.history_mut().commit_group();
            Ok(())
        }
        Err(e) => {
            env.session.rollback_group();
            Err(cmd_err(e))
        }
    }
}

/// Apply an operation's params edit and/or after action, as one undo step (#5802).
pub(super) fn apply_edit(
    env: &mut Env,
    params: Option<EditOperationParams>,
    key: &str,
    after: Option<AfterOperation>,
) -> Result<(), String> {
    match (params, after) {
        (Some(p), Some(act)) => execute_with_after(env, p, key, act, format!("Edit {key}")),
        (Some(p), None) => {
            env.session.execute(p);
            Ok(())
        }
        (None, Some(act)) => {
            let acmd = EditOperationParams::with_after(env.session.world(), key, act).map_err(cmd_err)?;
            env.session.execute(acmd);
            Ok(())
        }
        (None, None) => Ok(()),
    }
}

fn s_add_program_entry() -> Value {
    obj(
        json!({
            "action": {
                "type": "string",
                "enum": ["optional-stop", "program-stop", "go-home"],
                "description": "\"program-stop\" (Pause M0), \"optional-stop\" (M1), or \"go-home\"."
            },
            "after": {
                "type": "string",
                "description": "Operation or entry key to insert right after; omitted appends to the active setup's list."
            }
        }),
        &["action"],
    )
}

fn s_edit_program_entry() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "Entry key (from add_program_entry or get_job.program_entries)." },
            "action": {
                "type": "string",
                "enum": ["optional-stop", "program-stop", "go-home"],
                "description": "New entry action."
            },
            "suppressed": { "type": "boolean", "description": "true leaves the entry out of the posted program." }
        }),
        &["name"],
    )
}

fn entry_json(env: &Env, key: &str) -> Value {
    let w = env.session.world();
    let e = crate::model::find_by_name(w, key);
    let entry = e.as_ref().and_then(|ent| program_entry::entry_of(w, ent));
    let order = e.as_ref().and_then(|ent| crate::model::operation_meta_of(w, ent).order);
    json!({
        "entry": key,
        "action": entry.as_ref().map(|x| x.action),
        "setup": entry.as_ref().and_then(|x| x.setup.clone()),
        "suppressed": entry.as_ref().is_some_and(|x| x.suppressed),
        "order": order,
    })
}

fn add_program_entry(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let action = parse_after(req_str(a, "action")?)?;
    let after = opt_str(a, "after")?;
    let cmd = AddProgramEntry::new(env.session.world(), action, after).map_err(cmd_err)?;
    let key = cmd.name().to_owned();
    env.session.execute(cmd);
    Ok(entry_json(env, &key))
}

fn edit_program_entry(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = req_str(a, "name")?;
    let action = opt_str(a, "action")?.map(parse_after).transpose()?;
    let suppressed = match a.get("suppressed") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(*b),
        Some(other) => return Err(format!("\"suppressed\" must be true or false, got {other}")),
    };
    if action.is_none() && suppressed.is_none() {
        return Err("give \"action\" and/or \"suppressed\"".into());
    }
    // Build the action command before the group: a construction refusal leaves
    // the document untouched. Build the suppressed command after the action
    // runs, because it captures the entry state. When both are given they fold
    // into one undo step, matching the tool description (#5802).
    let action_cmd = action
        .map(|act| EditProgramEntry::with_action(env.session.world(), key, act).map_err(cmd_err))
        .transpose()?;
    let grouped = action_cmd.is_some() && suppressed.is_some();
    if grouped {
        env.session.history_mut().begin_group(format!("Edit entry {key}"));
    }
    if let Some(cmd) = action_cmd {
        env.session.execute(cmd);
    }
    if let Some(sup) = suppressed {
        match EditProgramEntry::with_suppressed(env.session.world(), key, sup) {
            Ok(cmd) => env.session.execute(cmd),
            Err(e) => {
                if grouped {
                    env.session.rollback_group();
                }
                return Err(cmd_err(e));
            }
        }
    }
    if grouped {
        env.session.history_mut().commit_group();
    }
    Ok(entry_json(env, key))
}

/// Execute `CreateOperation`, grouping a non-`None` `after` action into the
/// same undo step (#5802).
pub(super) fn apply_add(
    env: &mut Env,
    cmd: CreateOperation,
    name: &str,
    after: Option<AfterOperation>,
) -> Result<(), String> {
    match after {
        Some(act) if act != AfterOperation::None => execute_with_after(env, cmd, name, act, format!("Add {name}")),
        _ => {
            env.session.execute(cmd);
            Ok(())
        }
    }
}

/// Build the `EditOperationParams` command for `edit_operation` through
/// the command's own patch door (#6883), adding the `#3476` wrapped-kind
/// suggestion on error (#5802).
pub(super) fn build_edit_patch(
    env: &Env,
    current: &OpParams,
    name: &str,
    key: &str,
    patch: &Value,
) -> Result<EditOperationParams, String> {
    EditOperationParams::with_params_patch(env.session.world(), key, patch).map_err(|error| {
        let error = cmd_err(error);
        let tagged = project::params_to_json(current);
        let Some(fields) = tagged
            .as_object()
            .and_then(|t| t.keys().next())
            .and_then(|kind| patch.as_object().filter(|p| p.len() == 1)?.get(kind))
            .filter(|fields| fields.is_object())
        else {
            return error;
        };
        if EditOperationParams::with_params_patch(env.session.world(), key, fields).is_err() {
            return error;
        }
        let call = json!({ "name": name, "params": fields });
        format!("{error}. Use flat parameter fields without the kind wrapper. Corrected call: edit_operation {call}")
    })
}
