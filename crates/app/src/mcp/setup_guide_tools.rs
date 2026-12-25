//! The MCP tool for the New setup guide's Finish (#4608): one call runs
//! `SetupGuideDraft::finish`, the same preparation and validation the
//! guide's Finish button uses, so the live document is checked before
//! anything is written, a refusal leaves the document and the history
//! alone, and a finished guide is one undo step.
//!
//! Provenance: our own tool surface over this repo's guided setup command (#4568).

use super::setup_tools::{cmd_err, obj, opt_nums, point};
use super::tools::{opt_str, Tool};
use crate::commands::setup::guide::{SetupGuideBlock, SetupGuideDraft};
use crate::machine::library::MachineSource;
use crate::schema::{Location, PostRef};
use crate::script::Env;
use crate::setup;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "finish_setup_guide",
    description: "Create a setup as the New setup guide's Finish does, as one undo step: optional name, an optional machine for this setup only (builtin or path), an optional registry post for this setup only (post), optional block stock (size, position) and an optional work origin. The whole guide is checked against the live document first; a refusal changes neither the document nor the undo history. On a document without setups, the first setup adopts the existing stock and work origin: when that changes the machine, post, stock or origin of operations without a setup, it is refused until confirm_unassigned_operations is true. Sizes and positions in mm.",
    schema: s_finish_setup_guide,
    run: finish_setup_guide,
}];

fn machine_source(a: &Map<String, Value>) -> Result<Option<MachineSource>, String> {
    match (opt_str(a, "builtin")?, opt_str(a, "path")?) {
        (None, None) => Ok(None),
        (Some(_), Some(_)) => Err("give at most one of \"builtin\" or \"path\"".into()),
        (Some(b), None) => crate::posting::MACHINES
            .iter()
            .find(|(n, _)| *n == b)
            .map(|(n, _)| Some(MachineSource::Builtin(n)))
            .ok_or_else(|| format!("no built-in machine named '{b}'")),
        (None, Some(p)) => Ok(Some(MachineSource::File(std::path::PathBuf::from(p)))),
    }
}

fn block(a: &Map<String, Value>) -> Result<Option<SetupGuideBlock>, String> {
    let stock = match a.get("stock") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Object(s)) => s,
        Some(other) => return Err(format!("\"stock\" must be an object {{size, position?}}, got {other}")),
    };
    if let Some(k) = stock.keys().find(|k| !["size", "position"].contains(&k.as_str())) {
        return Err(format!("\"stock\" has no field \"{k}\" - give size and an optional position"));
    }
    let size = opt_nums::<3>(stock, "size")?.ok_or("\"stock.size\" is required: [x, y, z] in mm")?;
    let pos = opt_nums::<3>(stock, "position")?.unwrap_or([0.0; 3]);
    Ok(Some(SetupGuideBlock {
        size,
        location: Location { pos: point(pos), ..Default::default() },
    }))
}

fn post_ref(a: &Map<String, Value>) -> Result<Option<PostRef>, String> {
    match opt_str(a, "post")? {
        None => Ok(None),
        Some(s) if s.trim().is_empty() => {
            Err("\"post\" must not be empty (omit \"post\" to follow the document's post)".into())
        }
        Some(s) => Ok(Some(PostRef::Named(s.trim().to_owned()))),
    }
}

fn finish_setup_guide(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let confirm = match a.get("confirm_unassigned_operations") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("\"confirm_unassigned_operations\" must be true or false, got {other}")),
    };
    let draft = SetupGuideDraft {
        name: opt_str(a, "name")?.map(str::to_owned),
        machine: machine_source(a)?,
        post: post_ref(a)?,
        block: block(a)?,
        origin: opt_nums::<3>(a, "origin")?.map(point),
        confirm_unassigned_operations: confirm,
    };
    let (world, history) = env.session.parts();
    let name = draft.finish(world, history).map_err(cmd_err)?;
    Ok(json!({ "setup": name, "active": setup::active(env.session.world()), "setups": setup::names(env.session.world()) }))
}

fn s_finish_setup_guide() -> Value {
    let xyz = |what: &str| json!({ "type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": what });
    obj(
        json!({
            "name": { "type": "string", "description": "Setup name; defaults to the next free SetupN." },
            "builtin": { "type": "string", "description": "A built-in machine for this setup only; omitted (with path) follows the document's machine." },
            "path": { "type": "string", "description": "A .mch machine file for this setup only." },
            "post": { "type": "string", "description": "A built-in post name for this setup only (see list_posts); omitted follows the document's post." },
            "stock": {
                "type": "object",
                "description": "Block stock for the setup. Omitted: the first setup keeps the existing stock; a later setup starts without stock.",
                "properties": {
                    "size": xyz("Block size [x, y, z] in mm."),
                    "position": xyz("Block placement [x, y, z] in mm; defaults to [0, 0, 0]."),
                },
                "required": ["size"],
                "additionalProperties": false,
            },
            "origin": xyz("Work origin [x, y, z] in mm; the orientation is kept. Omitted leaves the origin alone."),
            "confirm_unassigned_operations": { "type": "boolean", "description": "Confirm that changes to the first setup also apply to operations without a setup. Defaults to false." },
        }),
        &[],
    )
}
