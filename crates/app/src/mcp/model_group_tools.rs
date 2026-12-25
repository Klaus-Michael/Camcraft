//! MCP tools for persistent Browser model groups (#4596).
//!
//! Provenance: our own tool surface over the app's undoable group
//! commands. A group is organisation only and never a CAM source.

use serde_json::{Map, Value, json};

use super::tools::{Tool, opt_str, req_str};
use crate::commands::{CreateModelGroup, DeleteModelGroup, RenameModelGroup, SetModelGroupMembers};
use crate::model;
use crate::model_group;
use crate::script::Env;

// #6122: shared geometries, the Browser's other named section.
mod shared_geometry_tools;

/// The model group rows, then the shared geometry rows (#6122).
pub(super) fn all() -> impl Iterator<Item = &'static Tool> {
    TOOLS.iter().chain(shared_geometry_tools::TOOLS)
}

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "create_model_group",
        description: "Create a persistent Browser model group with an optional display label and ordered member models. A model belongs to one group; members move out of any previous group. The group gets a stable ModelGroupN key. One undo step.",
        schema: s_create,
        run: create_model_group,
    },
    Tool {
        name: "rename_model_group",
        description: "Rename a persistent model group by its stable key or display label. The ModelGroupN key and member order stay unchanged. One undo step.",
        schema: s_rename,
        run: rename_model_group,
    },
    Tool {
        name: "set_model_group_members",
        description: "Replace one model group's complete ordered member list. Models moved here leave every previous group. Empty keeps the group with no members. One undo step.",
        schema: s_members,
        run: set_model_group_members,
    },
    Tool {
        name: "delete_model_group",
        description: "Delete a persistent Browser model group while keeping every member model. The models become ungrouped. One undo step.",
        schema: s_name,
        run: delete_model_group,
    },
    Tool {
        name: "move_model_to_group",
        description: "Move one ordinary model to the end of a model group, removing it from its previous group in the same command. One undo step.",
        schema: s_move,
        run: move_model_to_group,
    },
    Tool {
        name: "remove_model_from_group",
        description: "Remove one model from its current group while keeping the model and all other member order. One undo step.",
        schema: s_model,
        run: remove_model_from_group,
    },
];

pub(super) fn find_group(env: &Env, name: &str) -> Result<String, String> {
    model_group::groups(env.session.world())
        .into_iter()
        .find(|(key, def)| key == name || def.label == name)
        .map(|(key, _)| key)
        .ok_or_else(|| format!("no model group named '{name}'"))
}

fn member_names(env: &Env, args: &Map<String, Value>) -> Result<Vec<String>, String> {
    match args.get("members") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(values)) => values
            .iter()
            .map(|value| {
                let name = value
                    .as_str()
                    .ok_or_else(|| "\"members\" must be model names".to_owned())?;
                super::pick::req_model(env, name)?;
                Ok(name.to_owned())
            })
            .collect(),
        Some(_) => Err("\"members\" must be an array of model names".into()),
    }
}

fn group_view(env: &Env, key: &str) -> Result<Value, String> {
    let entity = model::find_by_name(env.session.world(), key)
        .ok_or_else(|| format!("no model group named '{key}'"))?;
    let def = model_group::definition_of(env.session.world(), &entity)
        .ok_or_else(|| format!("no model group named '{key}'"))?;
    Ok(json!({ "key": key, "name": def.label, "members": def.members }))
}

/// The stable top-level `get_job` rows, in stored group order.
pub(super) fn groups_view(env: &Env) -> Vec<Value> {
    model_group::groups(env.session.world())
        .into_iter()
        .map(|(key, def)| json!({ "key": key, "name": def.label, "members": def.members }))
        .collect()
}

fn create_model_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let members = member_names(env, args)?;
    let label = opt_str(args, "label")?;
    let command = CreateModelGroup::new(env.session.world(), label, &members).map_err(|e| e.to_string())?;
    let key = command.name().to_owned();
    env.session.execute(command);
    group_view(env, &key)
}

fn rename_model_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = find_group(env, req_str(args, "name")?)?;
    let command = RenameModelGroup::new(env.session.world(), &key, req_str(args, "label")?)
        .map_err(|e| e.to_string())?;
    env.session.execute(command);
    group_view(env, &key)
}

fn set_model_group_members(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = find_group(env, req_str(args, "name")?)?;
    if !args.get("members").is_some_and(Value::is_array) {
        return Err("\"members\" is required: an array of model names".into());
    }
    let members = member_names(env, args)?;
    let command =
        SetModelGroupMembers::new(env.session.world(), &key, &members).map_err(|e| e.to_string())?;
    env.session.execute(command);
    group_view(env, &key)
}

fn delete_model_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = find_group(env, req_str(args, "name")?)?;
    let members = group_view(env, &key)?["members"].clone();
    let command = DeleteModelGroup::new(env.session.world(), &key).map_err(|e| e.to_string())?;
    env.session.execute(command);
    Ok(json!({ "deleted": key, "ungrouped": members }))
}

fn move_model_to_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let model_name = req_str(args, "model")?;
    super::pick::req_model(env, model_name)?;
    let key = find_group(env, req_str(args, "group")?)?;
    let mut members = model_group::group_members(env.session.world(), &key)
        .ok_or_else(|| format!("no model group named '{key}'"))?;
    if members.iter().any(|member| member == model_name) {
        return Err(format!(
            "model '{model_name}' is already in model group '{key}'"
        ));
    }
    members.push(model_name.to_owned());
    let command =
        SetModelGroupMembers::new(env.session.world(), &key, &members).map_err(|e| e.to_string())?;
    env.session.execute(command);
    group_view(env, &key)
}

fn remove_model_from_group(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let model_name = req_str(args, "model")?;
    super::pick::req_model(env, model_name)?;
    let (key, def) = model_group::group_of_model(env.session.world(), model_name)
        .ok_or_else(|| format!("model '{model_name}' is not in a model group"))?;
    let members: Vec<String> = def
        .members
        .into_iter()
        .filter(|member| member != model_name)
        .collect();
    let command =
        SetModelGroupMembers::new(env.session.world(), &key, &members).map_err(|e| e.to_string())?;
    env.session.execute(command);
    group_view(env, &key)
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

fn member_schema() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Ordinary part model names, in Browser order."
    })
}

fn s_create() -> Value {
    object(
        json!({
            "label": { "type": "string", "description": "Optional display label; absent uses the generated ModelGroupN key." },
            "members": member_schema()
        }),
        &[],
    )
}

fn s_rename() -> Value {
    object(
        json!({
            "name": { "type": "string", "description": "The group stable key or display label." },
            "label": { "type": "string", "description": "The new 1-120 character display label." }
        }),
        &["name", "label"],
    )
}

fn s_members() -> Value {
    object(
        json!({
            "name": { "type": "string", "description": "The group stable key or display label." },
            "members": member_schema()
        }),
        &["name", "members"],
    )
}

fn s_name() -> Value {
    object(
        json!({
            "name": { "type": "string", "description": "The group stable key or display label." }
        }),
        &["name"],
    )
}

fn s_move() -> Value {
    object(
        json!({
            "model": { "type": "string", "description": "The ordinary model to move." },
            "group": { "type": "string", "description": "The target group stable key or display label." }
        }),
        &["model", "group"],
    )
}

fn s_model() -> Value {
    object(
        json!({
            "model": { "type": "string", "description": "The grouped ordinary model to remove." }
        }),
        &["model"],
    )
}
