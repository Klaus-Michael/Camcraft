//! The MCP model-alignment tool (#4565): `align_model_to_z_plane` turns
//! one model so a picked flat face looks down (or up) along the setup's
//! Z axis and, by default, sets the face on setup Z = 0 - through the
//! same undoable `AlignModelToZPlane` the Model page's "Align to Z plane"
//! queues. The tool holds no geometry: the command solves. Every refusal
//! is the command's own text, returned as a tool error.
//!
//! Provenance: our own tool surface over this repo's
//! `AlignModelToZPlane` command; no vendor material consulted.

use super::pick::picks_of;
use super::setup_tools::{cmd_err, loc_view, obj};
use super::tools::{Tool, opt_str, req_str};
use crate::commands::AlignModelToZPlane;
use crate::model;
use crate::pick::{FaceDir, ModelLay};
use crate::script::Env;

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "align_model_to_z_plane",
    description: "Align ONE imported part to a setup's XY plane by one picked flat face (a list_features face id of that part, as {model, id}). The part turns about its own bounds centre until the face's outside looks along -Z (direction \"down\", the default: the part stands above the plane) or +Z (\"up\"); the bounds centre keeps its X and Y. With place_at_zero (default true) the face is then set on setup Z = 0; false changes the orientation only. Runs in the frame of setup (default: the active setup) and stores the part's own pose: no other part moves and the setup's part alignment is not changed. Stock made from the part, or the stock of a one-part document, moves with it and is listed under \"stock\"; shared stock stays. Returns the model, its pose, the setup used, target_normal and a fixture-clash warning when there is one. One undo step. Refused by name: an unknown model or setup, a fixture, an edge, a vertex, a curved or degenerate face, more than one face, a face of another model, a pose that is not finite, and a part that is already aligned.",
    schema: s_align_model_to_z_plane,
    run: align_model_to_z_plane,
}];

fn s_align_model_to_z_plane() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "An imported part's name (not a fixture or work offset)." },
            "face": {
                "type": "object",
                "description": "One flat face of that part: {\"model\", \"id\"} with a list_features face id.",
                "properties": { "model": { "type": "string" }, "id": { "type": "string" } },
                "required": ["model", "id"]
            },
            "setup": { "type": "string", "description": "A declared setup; defaults to the active one." },
            "direction": { "type": "string", "enum": ["down", "up"], "description": "Where the face's outside looks: down is -Z (default), up is +Z." },
            "place_at_zero": { "type": "boolean", "description": "Set the face on setup Z = 0 (default true); false changes only the orientation." }
        }),
        &["name", "face"],
    )
}

fn align_model_to_z_plane(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let dir = match opt_str(a, "direction")? {
        None | Some("down") => FaceDir::Down,
        Some("up") => FaceDir::Up,
        Some(other) => return Err(format!("\"direction\" must be \"down\" or \"up\", got \"{other}\"")),
    };
    let place = match a.get("place_at_zero") {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("\"place_at_zero\" must be true or false, got {other}")),
    };
    let setup = opt_str(a, "setup")?;
    // The command names an unknown model or setup; check them before the
    // pick is parsed, so the refusal names the true cause.
    if model::find_by_name(env.session.world(), name).is_none() {
        return Err(format!("no model named '{name}'"));
    }
    if let Some(s) = setup.filter(|s| !crate::setup::exists(env.session.world(), s)) {
        return Err(format!("no setup named '{s}'"));
    }
    // One pick object; an array is passed on so the command refuses more than one by name.
    let face = match a.get("face") {
        Some(v @ Value::Object(_)) => Value::Array(vec![v.clone()]),
        Some(v) => v.clone(),
        None => Value::Null,
    };
    let picks = picks_of(env, Some(&face), "face")?;
    let cmd = AlignModelToZPlane::new(env.session.world(), name, setup, &picks, ModelLay { dir, place }).map_err(cmd_err)?;
    // `execute` takes the command, so read its report first.
    let followers: Vec<String> = cmd.following_stock().map(str::to_owned).collect();
    let (pose, used, target) = (cmd.pose(), cmd.setup().map(str::to_owned), cmd.target_normal());
    let warning = cmd.warning().map(str::to_owned);
    env.session.execute(cmd);
    let stock: Vec<Value> = followers
        .iter()
        .map(|s| {
            let at = model::find_by_name(env.session.world(), s).and_then(|e| model::transform_of(env.session.world(), &e)).unwrap_or_default();
            let mut view = loc_view(&at);
            view["name"] = json!(s);
            view
        })
        .collect();
    Ok(json!({
        "model": name,
        "pose": loc_view(&pose),
        "setup": used,
        "target_normal": target,
        "stock": stock,
        "warning": warning,
    }))
}
