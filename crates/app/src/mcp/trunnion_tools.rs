//! The MCP trunnion-mount tools (#3592): read where a setup's AC
//! trunnion `A` pivot stands and the point its work offset is set on,
//! and state (or clear) them - `SetSetupTrunnion`, the very undoable
//! command the setup's Machine page queues, one History step.
//!
//! Provenance: our own tool surface over `setup_trunnion` and the setup
//! command.

use serde_json::{Map, Value, json};

use super::setup_tools::{cmd_err, obj, setup_or_active};
use super::tools::{Tool, req_str};
use crate::commands::SetSetupTrunnion;
use crate::script::{Env, fnum};
use crate::setup_trunnion::{self, WorkDatum};

pub(super) const TOOLS: &[Tool] = &[
    Tool { name: "get_setup_trunnion", description: "Read a setup's AC trunnion mount (#3592): the A pivot the setup states (machine coordinates, mm) and the point its work offset is set on, the machine file's A.pivot, and the `effective` mount the post stream carries (PARAM TrunnionAPivot / TrunnionWcsOffset / TrunnionWorkDatum: the setup's pivot wins over the machine file's; the work datum is resolved to machine coordinates). `effective` is null when the setup states neither. `refused` names why a stated mount cannot post (no machine, no AC trunnion, no finite pivot in the setup or the machine file).", schema: s_get, run: get_setup_trunnion },
    Tool { name: "set_setup_trunnion", description: "State where a setup's AC trunnion A pivot stands on the table (`pivot`, machine coordinates, mm - it wins over the machine file's A.pivot) and the point its work offset (G54) is set on (`work_datum`: \"c_platter\" - the C platter centre at A0 C0; \"a_pivot\"; \"part_wcs\" - the part WCS origin at A0 C0; or {\"machine\": [x, y, z]} - a stated point in machine coordinates). null clears either one. The pair is written together: give both. One undoable step; a coordinate that is not finite (or past 100000 mm) and a call that changes nothing are refused. Only a post that declares trunnionDatum = true (mach4) posts a setup that states a mount; any other post refuses it by name.", schema: s_set, run: set_setup_trunnion },
];

fn vec3(v: [f64; 3]) -> Value {
    json!([fnum(v[0]), fnum(v[1]), fnum(v[2])])
}

fn datum_view(d: WorkDatum) -> Value {
    match d {
        WorkDatum::Machine(v) => json!({ "machine": vec3(v) }),
        other => json!(other.word()),
    }
}

fn view(env: &Env, setup: Option<&str>) -> Value {
    let (pivot, datum) = setup_trunnion::stated(env.session.world(), setup);
    let machine_pivot = crate::machine::of_setup(env.session.world(), setup)
        .1
        .and_then(|m| m.axes.iter().find(|a| a.rotary && a.name == "A").and_then(|a| a.pivot));
    let mut out = json!({
        "setup": setup,
        "pivot": pivot.map(vec3),
        "work_datum": datum.map(datum_view),
        "machine_pivot": machine_pivot.map(vec3),
        "effective": null, "refused": null,
    });
    match setup_trunnion::effective(env.session.world(), setup) {
        Ok(None) => {}
        Ok(Some(m)) => {
            out["effective"] = json!({
                "a_pivot": vec3(m.a_pivot), "wcs_offset": vec3(m.wcs_offset), "work_datum": vec3(m.work_datum),
            });
        }
        Err(why) => out["refused"] = json!(why),
    }
    out
}

fn get_setup_trunnion(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup = setup_or_active(env, a)?;
    Ok(view(env, setup.as_deref()))
}

fn pivot_arg(a: &Map<String, Value>) -> Result<Option<[f64; 3]>, String> {
    const WHAT: &str = "\"pivot\" must be [x, y, z] in machine mm, or null to clear";
    match a.get("pivot") {
        None => Err(format!("\"pivot\" is required: {WHAT}")),
        Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value::<[f64; 3]>(v.clone()).map(Some).map_err(|_| WHAT.to_owned()),
    }
}

fn datum_arg(a: &Map<String, Value>) -> Result<Option<WorkDatum>, String> {
    const WHAT: &str = "\"work_datum\" must be \"c_platter\", \"a_pivot\", \"part_wcs\", {\"machine\": [x, y, z]} in machine mm, or null to clear";
    match a.get("work_datum") {
        None => Err(format!("\"work_datum\" is required: {WHAT}")),
        Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value::<WorkDatum>(v.clone()).map(Some).map_err(|_| WHAT.to_owned()),
    }
}

fn set_setup_trunnion(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let setup = req_str(a, "setup")?.to_owned();
    let (pivot, datum) = (pivot_arg(a)?, datum_arg(a)?);
    let cmd = SetSetupTrunnion::new(env.session.world(), &setup, pivot, datum).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(view(env, Some(&setup)))
}

fn s_get() -> Value {
    obj(json!({ "setup": { "type": "string", "description": "The setup; defaults to the active one." } }), &[])
}

fn s_set() -> Value {
    let xyz = json!({ "type": "array", "items": { "type": "number" }, "minItems": 3, "maxItems": 3 });
    obj(
        json!({
            "setup": { "type": "string", "description": "The setup's name." },
            "pivot": { "type": ["array", "null"], "items": { "type": "number" }, "minItems": 3, "maxItems": 3, "description": "The trunnion A pivot for this setup, [x, y, z] in machine coordinates, mm; null clears it (the machine file's A.pivot is used)." },
            "work_datum": {
                "description": "The point the work offset is set on; null clears it (the C platter centre).",
                "anyOf": [
                    { "type": "string", "enum": ["c_platter", "a_pivot", "part_wcs"] },
                    { "type": "object", "properties": { "machine": xyz }, "required": ["machine"], "additionalProperties": false },
                    { "type": "null" }
                ]
            }
        }),
        &["setup", "pivot", "work_datum"],
    )
}
