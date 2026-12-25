//! The MCP planner tool (#8180): set the session's planner choice, v1 (the
//! default) or v2 (the path kernel), the one switch of every operation
//! (**Path kernel on main**). The choice lives on the session's world, as
//! the app's Settings control DEBUGGING V2 PATHS puts it there: it is not
//! in the project file and not an undo step. `CAMCRAFT_PLANNER` overrides
//! it, and the answer says so. A script reaches it as
//! `cam.call("set_planner", ...)`; the CLI `process` lane as `--planner`.
//!
//! Provenance: our own tool surface over `operation::planner_choice`.

use serde_json::{Map, Value, json};

use super::setup_tools::obj;
use super::tools::{Tool, req_str};
use crate::operation::planner_choice::{self, DEBUG_V2_PATHS, Planner};
use crate::script::Env;
use camcraft_motion::pathkernel::PlannerEngine;

pub(super) const NAME: &str = "set_planner";

/// Why the live window refuses the tool: its Settings control owns the
/// choice and puts it on the world each frame.
pub(super) const LIVE_REFUSED: &str = "set_planner is not available in a live app session - the window's Settings \
control DEBUGGING V2 PATHS sets the planner; ask the user to change it (Settings > Tools)";

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: NAME,
    description: "Set the planner of this session, \"v1\" (the default) or \"v2\" (the path kernel, the app's DEBUGGING V2 PATHS): the one switch of every operation. Not stored in the project file, and not an undo step; a new session starts on v1. Under v2 an operation of the switch that the kernel does not plan yet is refused by name at generate, and a v2 path is experimental: it can be shown and simulated, and the post refuses it. The answer gives the choice, the planner in force, and the override when CAMCRAFT_PLANNER is set (it wins over the choice). Operations generated under the other planner read stale. Refused in a live app session: its Settings control sets the planner.",
    schema: s_set_planner,
    run: set_planner,
}];

/// The word of a planner: v2 for the path kernel, else v1.
pub(crate) const fn word(v2: bool) -> &'static str {
    if v2 { "v2" } else { "v1" }
}

fn set_planner(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let v2 = match req_str(a, "planner")? {
        "v1" => false,
        "v2" => true,
        other => return Err(format!("\"planner\" must be \"v1\" or \"v2\", not \"{other}\"")),
    };
    planner_choice::set_planner_choice(env.session.world(), v2);
    let planner = Planner::of(env.session.world());
    let override_text = planner_choice::override_shown(planner.env).map(|(_, text)| text);
    Ok(json!({
        "planner": word(v2),
        "in_force": word(planner.engine() == PlannerEngine::New),
        "override": override_text,
        "setting": DEBUG_V2_PATHS,
    }))
}

fn s_set_planner() -> Value {
    obj(
        json!({ "planner": { "type": "string", "enum": ["v1", "v2"], "description": "v1: the old planner (default). v2: the path kernel (DEBUGGING V2 PATHS)." } }),
        &["planner"],
    )
}
