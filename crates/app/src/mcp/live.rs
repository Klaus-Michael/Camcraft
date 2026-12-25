//! The live seam (#183): one MCP wire line answered against a document
//! the caller already owns - the GUI's world and its command History -
//! instead of the headless session's own. Same tool table, same
//! dispatch, same commands: an agent's step lands on the app's own
//! History, so the app's Ctrl+Z undoes it like any user step.
//!
//! Provenance: our own seam over this module's JSON-RPC handler
//! (JSON-RPC 2.0 framed as the public MCP specification, 2025-06-18).
//! Clean-room, public sources only.

use super::selection::SelectionContext;
use super::{tool_err, Server};
use crate::commands::History;
use crate::project::DiskStamp;
use crate::script::Env;

use flecs_ecs::prelude::World;
use serde_json::{json, Value};
use std::path::Path;

// #7031: a live `generate` on the window's background worker.
mod generate;
pub use generate::{start_live_generate, LiveGenerate, LiveStart};

/// Tools the live session refuses before the approval gate, with their reasons.
const LIVE_REFUSED: &[(&str, &str)] = &[
    (
        "open_project",
        "open_project is not available in a live app session - it would replace the user's document \
without the app's unsaved-changes prompt; ask the user to open the file (File > Open)",
    ),
    (super::nc_sim_tools::TOOL.name, super::nc_sim_tools::HEADLESS_ONLY),
    (super::planner_tools::NAME, super::planner_tools::LIVE_REFUSED),
    // #6880: the same law for the blank - the window's New asks first.
    (
        "new_document",
        "new_document is not available in a live app session - it would replace the user's document \
without the app's unsaved-changes prompt; ask the user to start a new document (File > New)",
    ),
];

/// True for a tool that a live session refuses before the approval gate.
pub(super) fn is_live_refused(tool: &str) -> bool {
    LIVE_REFUSED.iter().any(|(name, _)| *name == tool)
}

/// Why a live MCP tool call requires explicit user approval before dispatch (#1942).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateKind {
    /// G-code posting (`post`). Never auto-approved.
    Posting,
    /// Machine mount or machine definition edits (`load_machine`, `edit_machine`). Never auto-approved.
    MachineEdit,
    /// Post choice or workholding limit edits (`set_setup_post`, `select_post`, `set_workholding_max_rpm`, `set_setup_nose_to_axis`,
    /// `set_setup_wcs_from_pivot`: it moves the pivot the index-swing check measures from;
    /// `set_sheet_job`: its allowance is a floor the post holds the program to; `set_part_in_spindle`,
    /// `set_table_station`: they open a mill setup to turning work).
    LimitEdit,
    /// File writes (`save_project`, `export_sim_job`, `export_tool_library`, `save_post_script`, `export_fixture_dxf` with `path`,
    /// `convert_tool_step_to_profile` with `dxf_out_path`, and the cut recipe library writes
    /// `save_cut_recipe`, `rename_cut_recipe`, `delete_cut_recipe`).
    FileWrite,
    /// File-path reads or arguments (`import_model`, `import_tool_library`, `set_tool_body`,
    /// `set_lathe_tool_body`, `attach_tool_body_piece`, `import_dxf_fixture` with `path`,
    /// `convert_tool_step_to_profile`, `insert_outline_text`,
    /// or any tool call carrying a non-null `path` or `output` argument).
    FilePathAccess,
}

impl GateKind {
    /// G-code posting and machine edits are NEVER auto-approvable.
    #[must_use]
    pub const fn allows_auto_approve(self) -> bool {
        !matches!(self, Self::Posting | Self::MachineEdit)
    }
}

/// Classify whether a tool call requires explicit user approval at live dispatch.
#[must_use]
pub fn requires_approval(tool: &str, args: &Value) -> Option<GateKind> {
    match tool {
        "post" | "export_agie_inspection" => Some(GateKind::Posting),
        "load_machine" | "edit_machine" => Some(GateKind::MachineEdit),
        // #4608: the guide mounts a machine on the new setup.
        "finish_setup_guide" if has_non_null_arg(args, "builtin") || has_non_null_arg(args, "path") => {
            Some(GateKind::MachineEdit)
        }
        // #5409: the guide can give the new setup its own post.
        "finish_setup_guide" if has_non_null_arg(args, "post") => Some(GateKind::LimitEdit),
        "set_setup_post"
        | "select_post"
        | "set_workholding_max_rpm"
        | "set_setup_nose_to_axis"
        // #5455: the pivot offset moves what the index-swing check reads.
        | "set_setup_wcs_from_pivot"
        // #3592: the trunnion mount moves every posted coordinate.
        | "set_setup_trunnion"
        | "set_sheet_job"
        | "set_part_in_spindle"
        | "set_table_station" => Some(GateKind::LimitEdit),
        "save_project"
        | "export_tool_library"
        | "export_holders"
        | "export_setup_sheet_pdf"
        | "export_sim_job"
        | "save_library_component"
        | "delete_library_component"
        | "save_post_script"
        // #7102: a recipe library write, the user's own library too (as
        // save_library_component writes the user's component library).
        | "save_cut_recipe"
        | "rename_cut_recipe"
        | "delete_cut_recipe" => Some(GateKind::FileWrite),
        "export_fixture_dxf" if has_non_null_arg(args, "path") => Some(GateKind::FileWrite),
        "import_model"
        | "import_tool_library"
        | "set_tool_body"
        | "set_lathe_tool_body"
        | "attach_tool_body_piece" => Some(GateKind::FilePathAccess),
        "import_dxf_fixture" if has_non_null_arg(args, "path") => Some(GateKind::FilePathAccess),
        // #7729: the controller's probe log is a file-path read.
        "import_probe_results" if has_non_null_arg(args, "file") => Some(GateKind::FilePathAccess),
        // #7102: a STEP read with an optional DXF write, and a font file read.
        "convert_tool_step_to_profile" if has_non_null_arg(args, "dxf_out_path") => Some(GateKind::FileWrite),
        "convert_tool_step_to_profile" | "insert_outline_text" => Some(GateKind::FilePathAccess),
        "list_tool_components"
        | "get_tool_assembly"
        | "sync_tool_component"
        // #7102: a named recipe library is a file-path read.
        | "list_cut_recipes"
        | "apply_cut_recipe"
            if has_non_null_arg(args, "library") =>
        {
            Some(GateKind::FilePathAccess)
        }
        _ if has_non_null_arg(args, "path") || has_non_null_arg(args, "output") => {
            Some(GateKind::FilePathAccess)
        }
        _ => None,
    }
}

fn has_non_null_arg(args: &Value, key: &str) -> bool {
    args.get(key).is_some_and(|v| !v.is_null())
}

fn normalize_args(args: Value) -> Value {
    if args.is_null() { json!({}) } else { args }
}

/// Explicit single-call user approval binding exact tool name and arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovedCall {
    tool: String,
    arguments: Value,
}

impl ApprovedCall {
    /// Bind user approval to one exact tool call and argument object.
    #[must_use]
    pub fn new(tool: impl Into<String>, arguments: Value) -> Self {
        Self {
            tool: tool.into(),
            arguments: normalize_args(arguments),
        }
    }

    fn matches(&self, tool: &str, args: &Value) -> bool {
        self.tool == tool && self.arguments == normalize_args(args.clone())
    }
}

/// Permission state evaluated before `answer_live` dispatches a gated tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveGate {
    /// Single-call explicit user approval from the UI Allow/Deny confirmation.
    pub approved: Option<ApprovedCall>,
    /// Optional caller opt-in for non-posting, non-machine file/limit tools.
    /// G-code posting (`post`) and machine edits (`load_machine`, `edit_machine`)
    /// ignore this flag and ALWAYS require explicit [`Self::approved`].
    pub auto_approve_non_critical: bool,
}

impl LiveGate {
    /// Construct a gate permitting one exact tool call approved by the user.
    #[must_use]
    pub fn allow_once(tool: impl Into<String>, arguments: Value) -> Self {
        Self {
            approved: Some(ApprovedCall::new(tool, arguments)),
            auto_approve_non_critical: false,
        }
    }

    /// Check whether `tool` with `args` is authorized under this gate.
    pub fn check(&self, tool: &str, args: &Value) -> Result<(), String> {
        let Some(kind) = requires_approval(tool, args) else {
            return Ok(());
        };
        if self.approved.as_ref().is_some_and(|a| a.matches(tool, args)) {
            return Ok(());
        }
        if self.auto_approve_non_critical && kind.allows_auto_approve() {
            return Ok(());
        }
        Err(refusal_message(tool, kind))
    }
}

/// How long a live single-call approval request or grant stays valid.
pub const APPROVAL_LIFETIME: std::time::Duration = std::time::Duration::from_secs(300);

/// Window title of the CamCraft live-approval dialog for `tool`.
#[must_use]
pub fn approval_dialog_title(tool: &str) -> String {
    format!("Approve {tool}?")
}

fn refusal_reason(kind: GateKind) -> &'static str {
    match kind {
        GateKind::Posting => "before posting G-code (auto-approval is forbidden)",
        GateKind::MachineEdit => "before changing machine configuration (auto-approval is forbidden)",
        GateKind::LimitEdit => "before changing post or workholding limits",
        GateKind::FileWrite => "before writing files",
        GateKind::FilePathAccess => "before accessing file-path arguments",
    }
}

fn refusal_message(tool: &str, kind: GateKind) -> String {
    let reason = refusal_reason(kind);
    let dialog = approval_dialog_title(tool);
    let ttl_secs = APPROVAL_LIFETIME.as_secs();
    format!(
        "{tool}: explicit user approval is required {reason}; waiting for approval in the \
         CamCraft window (\"{dialog}\"). Approve it there, then send the same call again with \
         the same arguments. The approval covers that one call and expires after {ttl_secs} s."
    )
}

/// Caller-supplied live gate, UI selection context and read-only state for
/// [`answer_live_with`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveOptions {
    pub gate: LiveGate,
    pub selection: Option<SelectionContext>,
    /// The window's project is open read-only (`camcraft-ui --read-only`,
    /// #3609): `save_project` refuses to save over `doc_path`.
    pub read_only: bool,
    /// #3608: the window's disk stamp of `doc_path`, so that an agent's save
    /// over a file whose copy on disk changed is refused as in a headless
    /// session.
    pub doc_stamp: Option<DiskStamp>,
}

/// What one live line did.
#[derive(Debug, Default)]
pub struct LiveAnswer {
    /// The wire answer, `None` for a notification.
    pub reply: Option<String>,
    /// The tool a `tools/call` named, when the line was one: the document
    /// may have changed (a read-only tool too - the caller refreshes its
    /// views, which is cheap and never wrong).
    pub tool: Option<String>,
    /// #3608: the session's disk stamp after the call - new after a save -
    /// for the window to keep when it is the stamp of the window's file.
    /// `None` when the call did not run.
    pub doc_stamp: Option<DiskStamp>,
}

/// Refuse a live post while the window owns a post check. A notification
/// still gets no wire response. Other calls keep their normal dispatch.
pub fn busy_post_refusal(line: &str, active: &Path) -> Option<LiveAnswer> {
    let msg: Value = serde_json::from_str(line).ok()?;
    let params = msg.get("params")?;
    let tool = params.get("name")?.as_str()?;
    if msg.get("method")?.as_str()? != "tools/call" || !matches!(tool, "post" | "export_agie_inspection") {
        return None;
    }
    let requested = params.get("arguments").and_then(|args| args.get("output")).and_then(Value::as_str);
    let operation = requested.map_or_else(|| tool.to_owned(), |path| format!("{tool} to {path}"));
    let why = format!("{operation} refused: the window post to {} is still running or stopping", active.display());
    let reply = msg.get("id").map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": tool_err(&why) }).to_string());
    Some(LiveAnswer { reply, ..LiveAnswer::default() })
}

/// Answer one wire line against `world` and `history` using the default
/// unapproved [`LiveGate`] (blocking unconfirmed posting, file writes,
/// file-path arguments, and machine/post/workholding limit edits).
pub fn answer_live(world: &World, history: &mut History, doc_path: Option<&Path>, line: &str) -> LiveAnswer {
    answer_live_with(world, history, doc_path, line, &LiveOptions::default())
}

/// Answer one wire line against `world` and `history` with explicit live
/// gate approvals and optional UI selection snapshot (#1942).
pub fn answer_live_with(
    world: &World,
    history: &mut History,
    doc_path: Option<&Path>,
    line: &str,
    options: &LiveOptions,
) -> LiveAnswer {
    let parsed = serde_json::from_str::<Value>(line.trim()).ok();
    let call_params = parsed
        .as_ref()
        .filter(|m| m.get("method").and_then(Value::as_str) == Some("tools/call"))
        .and_then(|m| m.get("params"));
    let tool = call_params
        .and_then(|p| p.get("name")?.as_str().map(str::to_owned));
    let args = call_params
        .and_then(|p| p.get("arguments").cloned())
        .map_or_else(|| json!({}), normalize_args);
    if let (Some(msg), Some(name)) = (&parsed, &tool)
        && let Some(refused) = refuse_before_dispatch(msg, name, &args, options)
    {
        return refused;
    }
    let mut server = Server {
        env: live_env(world, std::mem::take(history), doc_path, options),
        headless: false,
        // The live bridge answers one line at a time: no background lane.
        bg: None,
        gate: None,
    };
    let saved = server.env.session.history().saved_point();
    let reply = server.handle_line(line);
    let (_, lent, path, doc_stamp) = server.env.session.into_parts();
    *history = lent;
    // #6881 review: the window keeps its own file. A save to another file is
    // a copy for the window, so its unsaved changes stay unsaved (#107).
    if path.as_deref() != doc_path {
        history.restore_saved_point(saved);
    }
    LiveAnswer { reply, tool, doc_stamp }
}

/// The live refusals that come before any dispatch: a tool the live
/// session never runs, or a call that the approval gate stops.
fn refuse_before_dispatch(msg: &Value, name: &str, args: &Value, options: &LiveOptions) -> Option<LiveAnswer> {
    let why = match LIVE_REFUSED.iter().find(|(n, _)| *n == name) {
        Some((_, why)) => (*why).to_owned(),
        None => options.gate.check(name, args).err()?,
    };
    let reply = msg
        .get("id")
        .map(|id| json!({ "jsonrpc": "2.0", "id": id, "result": tool_err(&why) }).to_string());
    Some(LiveAnswer { reply, tool: None, doc_stamp: None })
}

/// The session state of one live call against the caller's document.
fn live_env(world: &World, history: History, doc_path: Option<&Path>, options: &LiveOptions) -> Env {
    let session = crate::session::Session::from_parts(world.clone(), history, doc_path.map(Path::to_path_buf), options.doc_stamp.clone());
    Env {
        session,
        logs: Vec::new(),
        errors: Vec::new(),
        refused: Vec::new(),
        doc_read_only: options.read_only,
        posted: None,
        last_value: Value::Null,
        selection: options.selection.clone(),
        user_posts: None,
        // The live gate asks the user before each post file write.
        post_save: true,
        window: None,
    }
}
