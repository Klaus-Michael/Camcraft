//! `set_tilt_from_face` (#6918): the Tilted plane (3+2) group's "Pick a
//! face" over MCP. One flat face of a part sets the operation's Tool axis
//! A and Tool axis B so the tool stands square to the face
//! (`pick::tilt_from_face`, the same reader as the page), stored as one
//! undoable `EditOperationParams`. The plane origin is kept.
//!
//! Provenance: our own tool surface over this repo's commands; no vendor
//! material.

use super::edit::find_op;
use super::hole_pick_tools::store_params;
use super::pick::picks_of;
use super::setup_tools::obj;
use super::tools::{Tool, req_str};
use crate::model;
use crate::operation::{CURRENT_TILT_BASIS, Tilt};
use crate::script::Env;

use serde_json::{Map, Value, json};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_tilt_from_face",
    description: "Set a planar operation's Tilted plane (3+2) from ONE picked flat face of a part (a list_features face id, as {model, id}): Tool axis A and Tool axis B are calculated from the face's outward normal in the operation's setup frame, so the tool stands square to the face (A -90..90, B -180..180; the face opposite the top is A 0, B 180). The Plane origin is not changed; an operation without a tilt gets one at the origin [0, 0, 0], as the page's check box does. Returns a_deg, b_deg, the normal, the origin and face_height (the face's distance from the origin along the tool axis, mm). One undo step; the operation is stale. Refused by name: an unknown operation, a kind without a Tilted plane, an edge, a vertex, a curved or degenerate face, a face with no area, more than one face, a fixture, and a face of an open or inside-out body. A machine that cannot reach the angles is still refused at the post.",
    schema: s_set_tilt_from_face,
    run: set_tilt_from_face,
}];

fn s_set_tilt_from_face() -> Value {
    obj(
        json!({
            "name": { "type": "string", "description": "Operation name (key or label)." },
            "face": {
                "type": "object",
                "description": "One flat face of a part: {\"model\", \"id\"} with a list_features face id.",
                "properties": { "model": { "type": "string" }, "id": { "type": "string" } },
                "required": ["model", "id"]
            }
        }),
        &["name", "face"],
    )
}

fn set_tilt_from_face(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let e = model::find_by_name(env.session.world(), &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let op = model::operation_of(env.session.world(), &e).ok_or_else(|| format!("'{key}' is not an operation"))?;
    let mut params = op.params.clone();
    let kind = params.kind();
    let Some(slot) = params.tilt_slot() else {
        return Err(format!("'{key}' ({kind:?}) has no Tilted plane (3+2) - pick a planar operation"));
    };
    // One pick object; an array is passed on so the reader refuses more than one by name.
    let face = match a.get("face") {
        Some(v @ Value::Object(_)) => Value::Array(vec![v.clone()]),
        Some(v) => v.clone(),
        None => Value::Null,
    };
    let picks = picks_of(env, Some(&face), "face")?;
    let got = crate::pick::tilt_from_face(env.session.world(), op.setup.as_deref(), &picks)?;
    let before = slot.unwrap_or(Tilt { basis_version: CURRENT_TILT_BASIS, a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3] });
    let tilt = Tilt { a_deg: got.a_deg, b_deg: got.b_deg, ..before };
    *slot = Some(tilt);
    store_params(env, &key, params)?;
    Ok(json!({
        "operation": key,
        "a_deg": got.a_deg,
        "b_deg": got.b_deg,
        "normal": got.normal,
        "origin": tilt.origin,
        "face_height": got.height_above(tilt.origin),
        "status": "stale"
    }))
}
