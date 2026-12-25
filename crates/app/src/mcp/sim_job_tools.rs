//! The MCP sim job export (#2588): the same writer as `camcraft-cli
//! sim-job`. A file write, not a document change.
//! Provenance: our own tool surface over `crate::sim_job`.

use serde_json::{Map, Value, json};

use super::setup_tools::obj;
use super::tools::{Tool, opt_str, req_str};
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "export_sim_job",
    description: "Write the sim job of one setup to a new or empty directory, as a camcraft.sim-bundle.v1 bundle: part, stock, workholding, tools and the planned toolpath of each operation, in millimeters in the setup frame. A file write, not a document change. \"setup\" is needed when the project has more than one. Refused by name, writing nothing: a stale or missing toolpath, no stock or part, stock carried from an earlier setup, a tool other than an end, ball or bull mill or a pointed drill, lathe, sheet, wire, tilted or rotary work, a pattern folder, a rotated or flipped work offset, and a directory that is not empty.",
    schema: s_export,
    run: export_sim_job,
}];

fn s_export() -> Value {
    obj(
        json!({
            "directory": { "type": "string", "description": "The directory to write: new or empty." },
            "setup": { "type": "string", "description": "A setup's name; may be absent when the project has one setup." },
        }),
        &["directory"],
    )
}

fn export_sim_job(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let directory = req_str(a, "directory")?.trim();
    let job = crate::sim_job::export_sim_job(env.session.world(), opt_str(a, "setup")?, std::path::Path::new(directory))
        .map_err(|e| format!("sim job not exported: {e}"))?;
    serde_json::to_value(job).map_err(|e| e.to_string())
}
