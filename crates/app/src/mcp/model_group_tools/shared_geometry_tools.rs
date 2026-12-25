//! MCP tools for shared geometries, the named pick lists of #5985 (#6122).
//!
//! Provenance: our own tool surface over the app's undoable shared
//! geometry commands. Each refusal a command makes is passed on as its
//! own text; the tools add no second word for it.

use serde_json::{Map, Value, json};

use super::super::pick::{pick_list_schema, pick_on, picks_view, req_pick_target};
use super::super::tools::{Tool, opt_str, req_str};
use crate::commands::{CreateGeometry, DeleteGeometry, RenameGeometry};
use crate::operation::GeoSel;
use crate::schema::GeometryDef;
use crate::script::Env;
use crate::shared_geometry;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "create_shared_geometry",
        description: "Create a shared geometry: a named pick list that operations will be able to share. Picks are list_features ids on part models or DXF profiles; exact repeats are dropped. The geometry gets a stable GeometryN key; an absent label names it by that key. Refused by name, with no change: no pick, a pick that does not resolve, a label that is blank, too long or already a key or geometry label. One undo step.",
        schema: s_create,
        run: create_shared_geometry,
    },
    Tool {
        name: "rename_shared_geometry",
        description: "Rename a shared geometry by its stable key or display label. The GeometryN key and the picks stay. Refused by name, with no change: an unknown name, a name that is not a geometry, an unchanged or taken label. One undo step.",
        schema: s_rename,
        run: rename_shared_geometry,
    },
    Tool {
        name: "delete_shared_geometry",
        description: "Delete a shared geometry by its stable key or display label. No model is touched. Refused by name: an unknown name, a name that is not a geometry. One undo step; undo restores its picks.",
        schema: s_name,
        run: delete_shared_geometry,
    },
    Tool {
        name: "list_shared_geometries",
        description: "Read-only list of the document's shared geometries in stored order: each with its stable key, its display label (\"name\", as the model group rows), its order and its picks (model, id, name).",
        schema: s_empty,
        run: list_shared_geometries,
    },
];

/// The key of the geometry whose label is `name`; any other name is
/// passed on unchanged, so the command refuses it by its own words.
fn key_of(env: &Env, name: &str) -> String {
    shared_geometry::geometries(env.session.world())
        .into_iter()
        .find(|(key, def)| key != name && def.label == name)
        .map_or_else(|| name.to_owned(), |(key, _)| key)
}

/// The `picks` argument: an array of `{model, id}`. An empty array goes
/// to the command, which refuses it by its own words.
fn picks(env: &Env, args: &Map<String, Value>) -> Result<Vec<GeoSel>, String> {
    match args.get("picks") {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| pick_on(env, item, req_pick_target))
            .collect(),
        None | Some(Value::Null) => Err("\"picks\" is required".into()),
        Some(other) => Err(format!("\"picks\" must be an array of picks, got {other}")),
    }
}

fn row(env: &Env, key: &str, def: &GeometryDef) -> Value {
    json!({
        "key": key,
        "name": def.label,
        "order": def.order,
        "picks": picks_view(env.session.world(), &def.items),
    })
}

fn view(env: &Env, key: &str) -> Result<Value, String> {
    let def = shared_geometry::geometry(env.session.world(), key)
        .ok_or_else(|| format!("'{key}' is not a geometry"))?;
    Ok(row(env, key, &def))
}

fn create_shared_geometry(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let items = picks(env, args)?;
    let label = opt_str(args, "label")?;
    let command = CreateGeometry::new(env.session.world(), label, &items).map_err(|e| e.to_string())?;
    let key = command.name().to_owned();
    env.session.execute(command);
    view(env, &key)
}

fn rename_shared_geometry(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = key_of(env, req_str(args, "name")?);
    let command = RenameGeometry::new(env.session.world(), &key, req_str(args, "label")?)
        .map_err(|e| e.to_string())?;
    env.session.execute(command);
    view(env, &key)
}

fn delete_shared_geometry(env: &mut Env, args: &Map<String, Value>) -> Result<Value, String> {
    let key = key_of(env, req_str(args, "name")?);
    let command = DeleteGeometry::new(env.session.world(), &key).map_err(|e| e.to_string())?;
    env.session.execute(command);
    Ok(json!({ "deleted": key }))
}

fn list_shared_geometries(env: &mut Env, _args: &Map<String, Value>) -> Result<Value, String> {
    let rows: Vec<Value> = shared_geometry::geometries(env.session.world())
        .iter()
        .map(|(key, def)| row(env, key, def))
        .collect();
    Ok(json!({ "geometries": rows }))
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false
    })
}

fn s_create() -> Value {
    object(
        json!({
            "label": { "type": "string", "description": "Optional 1-120 character display label (shown as \"name\"); absent uses the generated GeometryN key." },
            "picks": pick_list_schema("The picked features, in order: at least one.")
        }),
        &["picks"],
    )
}

fn s_rename() -> Value {
    object(
        json!({
            "name": { "type": "string", "description": "The geometry stable key or display label." },
            "label": { "type": "string", "description": "The new 1-120 character display label." }
        }),
        &["name", "label"],
    )
}

fn s_name() -> Value {
    object(
        json!({
            "name": { "type": "string", "description": "The geometry stable key or display label." }
        }),
        &["name"],
    )
}

fn s_empty() -> Value {
    object(json!({}), &[])
}
