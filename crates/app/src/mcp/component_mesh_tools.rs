//! #3643: the MCP tool that sets a document tool component's body from a
//! mesh file (STEP, STL or OBJ). It runs the undoable command the GUI
//! uses (`SetComponentMesh`): one History step, and every tool built from
//! the component is derived again in that step.
//!
//! Provenance: our own tool surface over this repo's component commands
//! (#3644) and mesh body reader (#3643).

use std::path::Path;

use serde_json::{Map, Value, json};

use super::component_tools::document_row;
use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, opt_str, req_str};
use crate::commands::{ComponentMeshFile, MeshJudge, SetComponentMesh};
use crate::script::Env;
use camcraft_tools::frame::Frame;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_tool_component_mesh",
    description: "Set the body of a document tool component from a mesh file (STEP, STL or OBJ, by its extension). The file is placed by its mounting frame (MCS, or MCS_INSERT on an insert): a STEP states its own ISO 13399 coordinate systems; for an STL or OBJ give frames (the MCS and each port CSW..., and CIP if any, in the file's coordinates). judge spindle (default) makes a revolved body that is never smaller than the facets; judge lathe keeps the facets as the lathe body. The row keeps the file name and the stored frames as its mesh record. Every tool built from the component is derived again in the same undo step. One undo step. Refused by name: an unknown id, an unreadable, empty, corrupt, degenerate or over-budget file, a missing or doubled mounting frame, a frame with no name or a name given twice, a port that is not below the mounting frame, and a body that a tool built from the component cannot take (the tool is named; nothing changes).",
    schema: s_mesh,
    run: set_tool_component_mesh,
}];

fn s_mesh() -> Value {
    let v3 = json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 });
    obj(
        json!({
            "id": { "type": "string", "description": "The document component's id." },
            "path": { "type": "string", "description": "The mesh file: .step/.stp, .stl or .obj." },
            "judge": { "type": "string", "enum": ["spindle", "lathe"], "description": "spindle (a revolved holder body, default) or lathe (the facets as the lathe body)." },
            "frames": {
                "type": "array",
                "description": "The stored frames of an STL or OBJ, in the file's coordinates: [{name, origin, z, x}]. In place of a STEP's own frames when given.",
                "items": { "type": "object", "properties": { "name": { "type": "string" }, "origin": v3, "z": v3, "x": v3 }, "required": ["name", "origin", "z", "x"] },
            },
        }),
        &["id", "path"],
    )
}

fn vec3(f: &Value, key: &str, name: &str) -> Result<[f64; 3], String> {
    let bad = || format!("frame '{name}': \"{key}\" must be three numbers");
    let a = f.get(key).and_then(Value::as_array).ok_or_else(bad)?;
    match a.as_slice() {
        [x, y, z] => Ok([x.as_f64().ok_or_else(bad)?, y.as_f64().ok_or_else(bad)?, z.as_f64().ok_or_else(bad)?]),
        _ => Err(bad()),
    }
}

fn frames(a: &Map<String, Value>) -> Result<Vec<(String, Frame)>, String> {
    let list = match a.get("frames") {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(list)) => list,
        Some(_) => return Err("\"frames\" must be an array of {name, origin, z, x}".to_owned()),
    };
    list.iter()
        .map(|f| {
            let name = f.get("name").and_then(Value::as_str).ok_or("each frame needs a \"name\" string")?;
            let frame = Frame::new(vec3(f, "origin", name)?, vec3(f, "z", name)?, vec3(f, "x", name)?)
                .map_err(|e| format!("frame '{name}': {e}"))?;
            Ok((name.to_owned(), frame))
        })
        .collect()
}

fn set_tool_component_mesh(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let id = req_str(a, "id")?.trim();
    let judge = match opt_str(a, "judge")? {
        None | Some("spindle") => MeshJudge::Spindle,
        Some("lathe") => MeshJudge::Lathe,
        Some(w) => return Err(format!("unknown judge '{w}' - one of spindle, lathe")),
    };
    let frames = frames(a)?;
    let file = ComponentMeshFile::read(Path::new(req_str(a, "path")?))?;
    let cmd = SetComponentMesh::new(env.session.world(), id, &file, frames, judge).map_err(cmd_err)?;
    let updated = cmd.updated_tools();
    env.session.execute(cmd);
    Ok(json!({ "component": document_row(env, a, id), "updated_tools": updated }))
}
