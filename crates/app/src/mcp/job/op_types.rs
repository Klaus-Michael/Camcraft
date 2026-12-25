//! MCP operation-type catalog (`list_operation_types`, split from `mcp/job/mod.rs`).

use serde_json::{json, Map, Value};

use crate::operation::{self, KindInfo};
use crate::project;
use crate::script::Env;

/// The kind's file key (`"face"`, `"pocket3d"` ...) and its default
/// field object, read off the same default `add_operation` seeds.
pub(in crate::mcp) fn kind_defaults(index: usize) -> (String, Value) {
    let p = crate::mcp::edit::seed(index);
    match project::params_to_json(&p) {
        Value::Object(m) => m.into_iter().next().unwrap_or((String::new(), Value::Null)),
        _ => (String::new(), Value::Null),
    }
}

fn json_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn push_missing_fields(fields: &mut Vec<Value>, extra: &[(&str, &str, Value)]) {
    let mut added = false;
    for (name, ty, default) in extra {
        if !fields.iter().any(|f| f["name"] == *name) {
            fields.push(json!({ "name": name, "type": ty, "default": default }));
            added = true;
        }
    }
    if added {
        fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    }
}

pub(in crate::mcp) fn list_operation_types(_env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let kinds: Vec<Value> = KindInfo::ALL
        .iter()
        .enumerate()
        .map(|(i, k)| {
            let (key, defaults) = kind_defaults(i);
            let mut fields: Vec<Value> = defaults
                .as_object()
                .map(|m| m.iter().map(|(n, v)| json!({ "name": n, "type": json_type(v), "default": v })).collect())
                .unwrap_or_default();
            // `break_through` is skipped when `None` in ParamsDto serialization,
            // so inject it into `list_operation_types` for every through-hole kind (#2441).
            if matches!(key.as_str(), "drill" | "bore" | "thread") {
                push_missing_fields(&mut fields, &[("break_through", "number", Value::Null)]);
            }
            // #4095: the deep-hole pecking group is skipped when off.
            if key == "drill" {
                push_missing_fields(&mut fields, &[("deep_peck", "object", Value::Null)]);
            }
            if matches!(key.as_str(), "face" | "contour" | "pocket") {
                push_missing_fields(&mut fields, &[("floor_stock", "number", json!(0.0))]);
            }
            // `WireContourDto` skips empty/default optional fields in project
            // serialization, so inject them into `list_operation_types` (#3217).
            if key == "wire_contour" {
                push_missing_fields(
                    &mut fields,
                    &[
                        ("condition", "string", json!("")),
                        ("picks", "object", json!({})),
                        ("tabs", "object", Value::Null),
                        ("capture", "boolean", json!(false)),
                        ("both_pieces_restrained", "boolean", json!(false)),
                        ("stock_centered_in_xy_travel", "boolean", json!(false)),
                        ("taper_deg", "number", json!(0.0)),
                        ("burnout_clearance", "number", Value::Null),
                        ("clearance", "number", json!(crate::operation::DEFAULT_CLEARANCE)),
                        ("skims", "array", json!([])),
                        ("four_axis", "object", Value::Null),
                        ("sharp_corners", "boolean", json!(false)),
                        ("overlap", "number", json!(0.0)),
                        ("lead_arc_radius", "number", Value::Null),
                        ("compensation", "string", json!("computer")),
                    ],
                );
            }
            if key == "sinker_burn" {
                fields.push(json!({ "name": "cavity_outline", "type": "array", "default": Value::Null }));
                fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            }
            // #2830: the Bore strategy flags are skipped when false, so
            // list them here: `helical` turns the helix on, `spring_pass`
            // adds the second floor circle.
            if key == "bore" {
                for name in ["helical", "spring_pass"] {
                    if !fields.iter().any(|f| f["name"] == name) {
                        fields.push(json!({ "name": name, "type": "boolean", "default": false }));
                    }
                }
                fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            }
            // #8072: 0 is skipped in the saved form; the field is authored.
            if key == "finish3d" {
                push_missing_fields(&mut fields, &[("stock_to_leave", "number", json!(0.0))]);
            }
            // The zero default is omitted by ParamsDto to preserve old
            // project bytes, but it is still an authored operation
            // parameter on the MCP surface (#3153).
            if key == "chamfer2_d"
                && !fields.iter().any(|f| f["name"] == "minimum_cone_radius")
            {
                fields.push(json!({
                    "name": "minimum_cone_radius",
                    "type": "number",
                    "default": 0.0
                }));
                fields.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            }
            // #5172: the per-operation spindle speed override of each kind
            // that spins a spindle; skipped in the saved form when blank.
            if k.mounts_tool() && k.tool_kinds.iter().any(|t| crate::posting::spins_spindle(*t)) {
                push_missing_fields(&mut fields, &[("spindle_rpm", "number", Value::Null)]);
            }
            // #3449: every accepted field, optional ones and enum values too.
            let traced = crate::mcp::kind_fields::complete(&key, &defaults, &mut fields);
            crate::mcp::kind_ranges::annotate(&key, &mut fields); // #5639
            crate::mcp::auto_rows::annotate(i, k.ty, &mut fields); // #6888
            crate::mcp::edit::rest_patch::annotate(&key, &mut fields); // #5857
            crate::mcp::probe_fields::annotate(&key, &mut fields); // #7132
            if key == "sinker_side_burn" {
                fields.retain(|f| f["name"] != "cavity_outline");
            }
            if key == "drill"
                && let Some(top) = fields.iter_mut().find(|f| f["name"] == "top_z")
            {
                top["description"] = json!(
                    "R plane (feed starts here): where the canned cycle rapid stops and feed begins, not the hole mouth; defaults to 2 mm above model top for approach clearance and tap run-in."
                );
            }
            // #8072: which tool leaves it, and how verify reads it.
            if key == "finish3d"
                && let Some(leave) = fields.iter_mut().find(|f| f["name"] == "stock_to_leave")
            {
                leave["description"] = json!(
                    "Material left on the model, mm (0 or more), measured along the surface normal on flats, slopes and walls. Ball-nose only: a flat end mill or bull-nose refuses a value that is not 0. A concave corner tighter than the ball radius plus this value keeps more. verify judges the path against the part grown by it: a cut into the allowance past the tolerance is a gouge and holds the post."
                );
            }
            // #7189: the spot cycle's own depth law, said where the word is chosen.
            if key == "drill"
                && let Some(cycle) = fields.iter_mut().find(|f| f["name"] == "cycle")
            {
                cycle["description"] = json!(
                    "The canned cycle. \"spot\" (and \"auto\" with a chamfer mill) cuts a dimple: with no bottom_z it stops 2 mm below each hole mouth (or at a shallower hole floor), not at the hole floor, and generate says so in a \"Spot depth:\" note; a stated bottom_z is the spot depth. The other cycles cut to the hole floor, or to bottom_z when it is set."
                );
            }
            let mut kind = json!({
                "label": k.label,
                "key": key,
                "section": format!("{:?}", k.section),
                "tool_kinds": k.tool_kinds.iter().map(|t| format!("{t:?}")).collect::<Vec<_>>(),
                "mounts_tool": k.mounts_tool(),
                "fields": fields,
                "start_exit": start_exit(k),
            });
            if !traced {
                kind["fields_incomplete"] = json!(true);
            }
            if !k.mounts_tool() {
                kind["note"] = json!("mounts no library tool: add_operation takes no \"tool\" for this kind");
            } else if key == "drill" {
                kind["note"] = json!(
                    "top_z is the drilling cycle R plane (where the rapid stops and feed starts, not the hole mouth); it defaults to 2 mm above model top."
                );
            }
            kind
        })
        .collect();
    // #1944: one kind, or one section, for a small context window.
    let kinds = crate::mcp::compact::filter_kinds(kinds, a)?;
    Ok(json!({
        "kinds": kinds,
        "note": "Each kind lists every field it accepts. \"optional\": true marks a field absent from the defaults: it is off until a params patch sets it. \"values\" lists the words of an enum field; \"shape\" spells an object or array field (key? is optional). \"range\" gives the closed {min, max, unit} of a bounded number. \"nullable\": true marks a field that also takes null; its \"description\" says what null means. Type \"any\" is a value that reads itself, such as a height: a number or {reference, offset}. \"auto\" gives the number the field takes when Auto is turned off (the same seed the property page puts in the box), computed from the kind's default parameters: a seed that derives from \"tolerance\" (stepover, steep_stepover, min_step, chord_tolerance), the slot \"width\" (loop_width) or the operation's \"lead_in\" (an override's lead_in and lead_out) holds only for that input's default, and the page seeds from the operation's own value; a null \"auto\" with \"auto_note\" says why this operation has none.",
    }))
}

/// #3324: does the kind take a start / exit pick, and where; or why not.
fn start_exit(k: &KindInfo) -> Value {
    use crate::path_picks::PickRole;
    let cap = k.pick();
    let mut out = json!({ "start": cap.takes(PickRole::Start), "exit": cap.takes(PickRole::Exit) });
    match cap {
        operation::PickCapability::NotTaken(why) => out["why_not"] = json!(why),
        // #3331: a turning pick is [x, y, z] - the lathe (Z, X) plane needs the z.
        operation::PickCapability::Meridian => {
            out["field"] = json!("picks");
            out["plane"] = json!("lathe (Z, X): each pick states its z; the radius is read about the turning axis");
        }
        _ => out["field"] = json!("picks"),
    }
    out
}
