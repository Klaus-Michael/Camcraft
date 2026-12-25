//! #6543: the MCP door of `CreateIndexableMill` - make an indexable mill
//! (a face mill, a shoulder mill, a high-feed mill) from a library cutter
//! body, an insert, a seat count and an optional lead angle, with the same
//! refusals as the tool library dialog (one undo step).
//!
//! Provenance: our own tool surface over this repo's indexable mill
//! command (#6120); lead angle rule from textbook cutting-edge geometry.

use serde_json::{Map, Value, json};

use super::component_library_tools::{full_library, library_prop};
use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, req_str};
use crate::commands::CreateIndexableMill;
use crate::component_library::LibraryComponent;
use crate::script::Env;
use camcraft_tools::milling_cutter::MAX_SEATS;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "create_indexable_mill",
    description: "Create an indexable mill tool (a face mill, a shoulder mill, a high-feed mill) in one undo step: tool is the new tool's name, body a library cutter body (a component id or its exact name, from list_tool_components), insert a compatible library insert (id or exact name), seats the occupied seats (default: the body's own count), lead_angle_deg the cutting edge angle KAPR (default: the body's own, for example 45 on the 45-degree face mill; 90 is a square shoulder). The tool gets a diameter, flute count, lead angle and holder body from the assembly, with no tool number. Refused by name: an empty or duplicate tool name, an unknown or ambiguous body or insert, a body with no indexable facts, an insert that does not fit the seat, a seat count of 0 or over the limit, a lead angle that is not a number over 0 and at most 90, a lead angle that the insert shape cannot give (a round insert has none; a wide corner and a small lead angle make the end edge rub), and a cutter that the assembly refuses. Nothing is approximated: a refused request changes nothing.",
    schema: s_create,
    run: create_indexable_mill,
}];

fn s_create() -> Value {
    obj(
        json!({
            "tool": { "type": "string", "description": "The new tool's name." },
            "body": { "type": "string", "description": "A library cutter body: component id or exact name." },
            "insert": { "type": "string", "description": "A library insert: component id or exact name." },
            "seats": { "type": "integer", "minimum": 1, "maximum": MAX_SEATS, "description": "Occupied seats (default: the body's seat count)." },
            "lead_angle_deg": { "type": "number", "maximum": 90, "description": "Cutting edge angle KAPR in degrees, over 0 and at most 90 (default: the body's own)." },
            "library": library_prop(),
        }),
        &["tool", "body", "insert"],
    )
}

/// The library component with this id, else the one with this exact name.
fn find<'a>(lib: &'a [LibraryComponent], key: &str, what: &str) -> Result<&'a LibraryComponent, String> {
    if let Some(c) = lib.iter().find(|c| c.component.id() == key) {
        return Ok(c);
    }
    let mut named = lib.iter().filter(|c| c.component.name() == key);
    match (named.next(), named.next()) {
        (Some(c), None) => Ok(c),
        (Some(_), Some(_)) => Err(format!("the {what} name '{key}' is ambiguous - give the component id")),
        _ => Err(format!("no {what} '{key}' in the component library")),
    }
}

fn opt_number(a: &Map<String, Value>, key: &str) -> Result<Option<f64>, String> {
    match a.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(n) if n.is_finite() => Ok(Some(n)),
            _ => Err(format!("\"{key}\" must be a finite number, got {v}")),
        },
    }
}

fn create_indexable_mill(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "tool")?;
    let body_key = req_str(a, "body")?;
    let insert_key = req_str(a, "insert")?;
    let lead = opt_number(a, "lead_angle_deg")?;
    if let Some(k) = lead
        && !(k > 0.0 && k <= 90.0)
    {
        return Err(format!("\"lead_angle_deg\" is {k} - it must be over 0 and at most 90 degrees"));
    }
    let lib = full_library(a)?;
    let body = find(&lib, body_key, "cutter body")?;
    let insert = find(&lib, insert_key, "insert")?;
    let default_seats = body
        .milling
        .and_then(|m| m.seat_count)
        .or_else(|| u32::try_from(body.component.ports().len()).ok())
        .unwrap_or(1);
    let seats = match a.get("seats") {
        None | Some(Value::Null) => default_seats,
        Some(v) => match v.as_u64().and_then(|n| u32::try_from(n).ok()) {
            Some(n) if (1..=MAX_SEATS as u32).contains(&n) => n,
            _ => return Err(format!("\"seats\" must be a whole number from 1 to {MAX_SEATS}, got {v}")),
        },
    };
    let cmd = CreateIndexableMill::new_with_lead(env.session.world(), name, body, Some(insert), seats, &[], lead).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(json!({ "tool": name, "body": body.component.id(), "insert": insert.component.id(), "seats": seats }))
}
