//! `pick_sheet_tab` / `list_sheet_tabs` (#5319): the viewport's tab pick
//! over MCP. A point near an automatic tab of a Plasma, Laser or
//! Waterjet Profile suppresses it, any other point places a manual tab
//! (`operation::pick_sheet_tab`, the click's own rule), stored as one
//! undoable `EditOperationParams`; the list says where the tabs lie, as
//! the viewport draws them, so an agent can aim at an automatic tab.
//!
//! Provenance: our own tool surface over this repo's commands; no vendor
//! material.

use crate::mcp::edit::find_op;
use crate::mcp::tools::{req_str, Tool};
use crate::model;
use crate::operation::{self, SheetTabView, TabPickAction};
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "pick_sheet_tab",
        description: "Place or suppress ONE holding tab of a Plasma, Laser or Waterjet Profile by a point, as a viewport click with Pick tabs does. at [x, y] (mm, world X and Y) within reach of an automatic tab's gap middle suppresses that automatic tab (its gap middle goes into tabs.suppress); the reach is half a tab gap: the tab width / 2 + the kerf / 2. Any other point places a manual tab there (tabs.at, count + 1); it must lie near a closed contour's edge. The tabs are laid again by the generator's rule: a point off every contour, an overlap with another tab or a suppression that names no automatic tab is refused by name and changes nothing. Tabs must be on. Answers the action, the tab and the tabs after the pick. One undo step.",
        schema: s_pick,
        run: pick_sheet_tab,
    },
    Tool {
        name: "list_sheet_tabs",
        description: "Where the holding tabs of a Plasma, Laser or Waterjet Profile lie, as the generator lays them and the viewport draws them: each tab's gap middle (xy, world mm, on the kerf ring), whether it is automatic, its number and its contour's cut-order id (C<n>), and the sheet top Z. Aim pick_sheet_tab at an automatic tab's xy to suppress it. Read only; a layout the generator refuses is refused by name.",
        schema: s_list,
        run: list_sheet_tabs,
    },
];

fn s_pick() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Operation name (key or label)." },
            "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "The point, [x, y] in world mm." }
        },
        "required": ["name", "at"]
    })
}

fn s_list() -> Value {
    json!({
        "type": "object",
        "properties": { "name": { "type": "string", "description": "Operation name (key or label)." } },
        "required": ["name"]
    })
}

fn point(a: &Map<String, Value>) -> Result<[f64; 2], String> {
    let v = a.get("at").and_then(Value::as_array).filter(|v| v.len() == 2);
    let n = |i: usize| v.and_then(|v| v.get(i)).and_then(Value::as_f64).filter(|f| f.is_finite());
    match (n(0), n(1)) {
        (Some(x), Some(y)) => Ok([x, y]),
        _ => Err("\"at\" must be [x, y], two finite numbers in mm".into()),
    }
}

fn tabs_json(view: &SheetTabView) -> Value {
    json!(view
        .marks
        .iter()
        .map(|m| json!({ "xy": [m.at.x, m.at.y], "auto": m.auto, "number": m.no, "contour": m.contour }))
        .collect::<Vec<_>>())
}

fn stored(env: &Env, a: &Map<String, Value>) -> Result<(String, crate::schema::Operation), String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let e = model::find_by_name(env.session.world(), &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let op = model::operation_of(env.session.world(), &e).ok_or_else(|| format!("'{key}' is not an operation"))?;
    Ok((key, op))
}

fn list_sheet_tabs(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let (key, op) = stored(env, a)?;
    let view = operation::sheet_tabs_of(env.session.world(), &key, &op.params)?;
    Ok(json!({ "operation": key, "z": view.z, "half_gap": view.half, "tabs": tabs_json(&view) }))
}

fn pick_sheet_tab(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let (key, op) = stored(env, a)?;
    let at = point(a)?;
    let done = operation::pick_sheet_tab(env.session.world(), &key, &op.params, at, 0.0)?;
    let action = match done.action {
        TabPickAction::Placed => "placed",
        TabPickAction::Suppressed => "suppressed",
    };
    let tabs = tabs_json(&done.view);
    super::store_params(env, &key, done.params)?;
    Ok(json!({
        "operation": key,
        "action": action,
        "tab": { "number": done.number, "auto": done.action == TabPickAction::Suppressed, "contour": done.contour, "xy": done.xy },
        "tabs": tabs,
        "status": "stale"
    }))
}
