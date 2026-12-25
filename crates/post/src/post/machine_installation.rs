//! The machine and post views of installation facts, from Camcraft's .mch design (#3181).

use crate::machine::{self, Machine, installation};
use serde_json::{Map, Value, json};
use std::borrow::Cow;

/// File-form input through the public engine receives the same typed facts, limits and axis
/// inventory as the app and standalone CLI, which normally supply the static machine mirror.
pub(super) fn checked_input(m: &Value) -> Result<Cow<'_, Value>, String> {
    // Valid on either door. Not a FACT_KEY: a file-form machine that
    // states only this key stays raw, so lathe.mch does not gain the
    // mirrored name, spindle cap or coolant (#6321).
    installation::g_code_system(m)?;
    // #7321: the same for the Grbl sender (`controller.grbl_control`).
    installation::grbl_control(m)?;
    installation::pallet_changer(m)?;
    // #7076: the same for Sinumerik language mode and CYCLE832 switch.
    installation::sinumerik_language(m)?;
    installation::sinumerik_cycle832(m)?;
    let has_facts = installation::FACT_KEYS
        .iter()
        .any(|key| m.pointer(key).is_some_and(|v| !v.is_null()));
    if has_facts {
        if m.pointer("/kinematics/default/parts").is_some() {
            return Ok(Cow::Owned(super::machine::mirror(&machine::parse_mch(
                &m.to_string(),
            )?)));
        }
        installation::identity(m)?;
        installation::haas_control(m)?;
        installation::tool_change(m)?;
        installation::manual_change_verified(m)?;
        installation::max_tool_number(m)?;
        installation::work_offset_max(m)?;
        installation::d_number(m)?;
        installation::change_call(m)?;
    }
    Ok(Cow::Borrowed(m))
}

pub(super) fn mirror(m: &Machine, out: &mut Map<String, Value>) {
    if let Some(id) = &m.controller_identity {
        out.entry("controller").or_insert_with(|| json!({}))["identity"] = json!(id);
        out.insert("kind".into(), json!(machine::kind(Some(m)).word()));
        // The legacy static motion tree carries XYZ only. Retain additional named linear
        // axes so a post requiring exactly three can detect them.
        let extra: Vec<_> = m
            .axes
            .iter()
            .filter(|a| !a.rotary)
            .map(|a| a.name.as_str())
            .filter(|n| !matches!(*n, "X" | "Y" | "Z"))
            .collect();
        if !extra.is_empty() {
            out.insert("additionalLinearAxes".into(), json!(extra));
        }
    }
    if let Some(mode) = m.tool_change {
        out.entry("tooling").or_insert_with(|| json!({}))["tool_change"] = json!(mode);
    }
    if let Some(v) = m.manual_change_verified {
        out.entry("tooling").or_insert_with(|| json!({}))["manual_change_verified"] = json!(v);
    }
    if let Some(n) = m.max_tool_number {
        out.entry("tooling").or_insert_with(|| json!({}))["max_tool_number"] = json!(n);
    }
    if let Some(control) = m.haas_control {
        out.entry("controller").or_insert_with(|| json!({}))["haas_control"] = json!(control);
    }
    if let Some(system) = m.g_code_system {
        out.entry("controller").or_insert_with(|| json!({}))["g_code_system"] = json!(system);
    }
    if let Some(control) = m.grbl_control {
        out.entry("controller").or_insert_with(|| json!({}))["grbl_control"] = json!(control);
    }
    if let Some(lang) = m.sinumerik_language {
        out.entry("controller").or_insert_with(|| json!({}))["sinumerik_language"] = json!(lang);
    }
    if let Some(c832) = m.sinumerik_cycle832 {
        out.entry("controller").or_insert_with(|| json!({}))["sinumerik_cycle832"] = json!(c832);
    }
    if let Some(n) = m.work_offset_max {
        out.entry("controller").or_insert_with(|| json!({}))["work_offset_max"] = json!(n);
    }
    if let Some(rule) = m.d_number {
        out.entry("tooling").or_insert_with(|| json!({}))["d_number"] = json!(rule.word());
    }
    if let Some(call) = &m.change_call {
        out.entry("tooling").or_insert_with(|| json!({}))["change_call"] = json!(call);
    }
    // #4292: the stated spindle direction output; absent when unstated.
    if let Some(b) = m.spindle_direction_output {
        out.entry("spindle").or_insert_with(|| json!({}))["direction_output"] = json!(b);
    }
    // #6316: the stated spindle orientation capability (M19 / G76); absent when unstated.
    if let Some(b) = m.spindle_orientation {
        out.entry("spindle").or_insert_with(|| json!({}))["orientation"] = json!(b);
    }
    // #5556: pallet changer capability; absent when false. One key.
    if m.pallet_changer {
        out.entry("general").or_insert_with(|| json!({}))["pallet_changer"] = json!(true);
    }
    // #2886: the stated fine-bore shift direction; absent when unstated.
    if let Some(d) = &m.fine_bore_shift {
        out.entry("spindle").or_insert_with(|| json!({}))["fine_bore_shift"] = json!(d);
    }
}

/// The stated fine-bore shift direction (#2886): the mirror's key, the
/// static head spindle, or - through the raw door - the file form's head
/// spindle, read by the app's own parser. The word is passed as stated:
/// the post names a word that is not a direction.
fn fine_bore_shift(m: &Value) -> Option<Value> {
    if let Some(v) = m
        .pointer("/spindle/fine_bore_shift")
        .or_else(|| m.pointer("/kinematics/static/head/spindle/fine_bore_shift"))
        .filter(|v| !v.is_null())
    {
        return Some(v.clone());
    }
    if m.pointer("/kinematics/default/parts").is_some() {
        return machine::parse_mch(&m.to_string()).ok()?.fine_bore_shift.map(Value::from);
    }
    None
}

/// The stated spindle orientation capability (#6316): the mirror's key,
/// or - through the raw door - the file form's head spindle, read by the
/// app's own parser. A raw file that the parser refuses states none.
fn spindle_orientation(m: &Value) -> Option<bool> {
    if let Some(v) = m
        .pointer("/spindle/orientation")
        .or_else(|| m.pointer("/kinematics/static/head/spindle/orientation"))
        .or_else(|| m.get("spindleOrientation"))
    {
        return v.as_bool();
    }
    if m.pointer("/kinematics/default/parts").is_some() {
        return machine::parse_mch(&m.to_string()).ok()?.spindle_orientation;
    }
    None
}

/// The stated spindle direction output (#4292): the mirror's key, or -
/// through the raw door - the file form's head spindle, read by the
/// app's own parser. A raw file that the parser refuses states none.
fn spindle_direction_output(m: &Value) -> Option<bool> {
    if let Some(v) = m.pointer("/spindle/direction_output") {
        return v.as_bool();
    }
    if m.pointer("/kinematics/default/parts").is_some() {
        return machine::parse_mch(&m.to_string()).ok()?.spindle_direction_output;
    }
    None
}

pub(super) fn script_props(m: &Value, props: &mut Value) {
    props["linearFeeds"] = super::machine_travel::linear_feeds(m); // #8076
    if let Some(id) = m.pointer("/controller/identity").filter(|v| !v.is_null()) {
        props["controllerIdentity"] = id.clone();
        // #4095: the HEIDENHAIN dialect of the stated control, or the refusal by name.
        props["heidenhainDialect"] = super::heidenhain_dialect::script_value(id);
        let mut axes: Vec<_> = m
            .pointer("/kinematics/static/axes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|a| a.get("letter").and_then(Value::as_str))
            .collect();
        if let Some(extra) = m.get("additionalLinearAxes").and_then(Value::as_array) {
            // A malformed extra entry cannot supply a missing XYZ axis.
            axes.extend(
                extra
                    .iter()
                    .map(|v| v.as_str().filter(|s| !matches!(*s, "X" | "Y" | "Z"))),
            );
        }
        props["linearAxes"] = json!(axes);
    }
    if let Some(control) = m.pointer("/controller/haas_control").filter(|v| !v.is_null()) {
        props["haasControl"] = control.clone();
    }
    // #5556: the one key, general.pallet_changer. checked_input already
    // refused a top-level key and a value that is not true or false.
    if matches!(installation::pallet_changer(m), Ok(true)) {
        props["palletChanger"] = serde_json::json!(true);
    }
    if let Some(system) = m.pointer("/controller/g_code_system").filter(|v| !v.is_null()) {
        props["gCodeSystem"] = system.clone();
    }
    if let Some(control) = m.pointer("/controller/grbl_control").filter(|v| !v.is_null()) {
        props["grblControl"] = control.clone();
    }
    if let Some(lang) = m.pointer("/controller/sinumerik_language").filter(|v| !v.is_null()) {
        props["sinumerikLanguage"] = lang.clone();
    }
    if let Some(c832) = m.pointer("/controller/sinumerik_cycle832").filter(|v| !v.is_null()) {
        props["sinumerikCycle832"] = c832.clone();
    }
    if let Some(mode) = m.pointer("/tooling/tool_change").and_then(Value::as_str) {
        props["toolChangeMode"] = json!(mode);
    }
    // #5258: the stated installation facts of a manual change, typed (both
    // keys, both booleans) or absent. The loader refuses a malformed value.
    if let Ok(Some(v)) = installation::manual_change_verified(m) {
        props["manualChangeVerified"] = json!(v);
    }
    if let Some(tol) = m
        .pointer("/controller/arc_tolerance")
        .and_then(Value::as_f64)
        .or_else(|| m.pointer("/controller/arcTolerance").and_then(Value::as_f64))
        .or_else(|| m.get("arc_tolerance").and_then(Value::as_f64))
        .or_else(|| m.get("arcTolerance").and_then(Value::as_f64))
    {
        props["arcTolerance"] = json!(tol);
    }
    // #4087: absent when unstated; the posts keep their own limit then.
    if let Some(n) = m.pointer("/tooling/max_tool_number").and_then(Value::as_u64) {
        props["toolNumberMax"] = json!(n);
    }
    // #4292: true only when the file STATES a spindle direction output.
    // Unstated and `false` read the same: the Grbl 1.1 post writes no M4.
    props["spindleDirectionOutput"] = json!(spindle_direction_output(m) == Some(true));
    // #6316: true only when the file STATES spindle orientation (M19 / G76).
    props["spindleOrientation"] = json!(spindle_orientation(m) == Some(true));
    // #2886: the direction the control shifts its G76 (`+X` ...), or null.
    props["fineBoreShift"] = fine_bore_shift(m).unwrap_or(Value::Null);
    // #6316: the machine's stated extended WCS limit, when stated.
    if let Some(n) = m
        .pointer("/controller/work_offset_max")
        .and_then(Value::as_u64)
        .or_else(|| m.get("workOffsetMax").and_then(Value::as_u64))
    {
        props["workOffsetMax"] = json!(n);
    }
    // #4143: the stated D rule ("first-edge" / "tool-number"); absent when unstated.
    if let Some(rule) = m.pointer("/tooling/d_number").and_then(Value::as_str) {
        props["dNumber"] = json!(rule);
    }
    // #7077: the stated tool-change call. Absent when unstated, so a script
    // that does not read it posts as before. The loader already refused a
    // word that is not one safe block.
    if let Ok(Some(call)) = installation::change_call(m) {
        props["toolChangeCall"] = json!({ "call": call.call, "dAfter": call.d_after });
    }
}
