//! The MCP setup probe work-offset tool (#6645): toggle a setup's leading
//! Probe work-offset operation through `SetSetupProbeWorkOffset`.
//!
//! Provenance: our own tool surface over this repo's setup probe command;
//! work-offset semantics per RS-274 / ISO 6983 (G54-G59).

use super::setup_tools::{cmd_err, obj, setup_or_active};
use super::tools::Tool;
use crate::commands::SetSetupProbeWorkOffset;
use crate::script::Env;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_setup_probe_work_offset",
    description: "Enable or disable a setup's leading Probe work-offset operation (creates it as the first operation of the setup with the setup's work offset, or removes it). One undo step.",
    schema: s_probe_work_offset,
    run: set_setup_probe_work_offset,
}];

fn set_setup_probe_work_offset(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let enabled = a
        .get("enabled")
        .and_then(Value::as_bool)
        .ok_or_else(|| "\"enabled\" is required (true or false)".to_owned())?;
    let name = setup_or_active(env, a)?;
    let (world, history) = env.session.parts();
    SetSetupProbeWorkOffset::run(world, history, name.as_deref(), enabled).map_err(cmd_err)?;
    Ok(json!({
        "setup": name,
        "enabled": SetSetupProbeWorkOffset::is_enabled(world, name.as_deref()),
    }))
}

fn s_probe_work_offset() -> Value {
    obj(
        json!({
            "setup": { "type": "string", "description": "A declared setup; omitted uses the active setup." },
            "enabled": { "type": "boolean", "description": "true adds the leading Probe work-offset operation; false removes it." }
        }),
        &["enabled"],
    )
}
