//! The MCP post tools (#2074): list the shipped and user posts, select
//! the document's post through the undo history (`SelectPost`), preview
//! a script on a sample or the document stream without writing a file,
//! and save a script of the user's own in the user posts folder.
//!
//! Provenance: our own tool surface over this repo's `SelectPost`
//! command, the user post store (`post_store`) and the preview service
//! (`post_preview`, #2070) over the post engine and its preview samples.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

use super::setup_tools::{cmd_err, obj};
use super::tools::{opt_str, req_str, Tool};
use crate::commands::SelectPost;
use crate::post::options::OptionValue;
use crate::post::preview::SAMPLES;
use crate::post_preview::{self, PreviewRequest, ScriptError};
use crate::schema::PostRef;
use crate::script::Env;
use crate::{post_store, posting};

/// The post options rows (#1534), then these, in the order `tools/list` shows.
pub(super) fn all() -> impl Iterator<Item = &'static Tool> {
    super::post_options_tools::TOOLS.iter().chain(TOOLS)
}

const TOOLS: &[Tool] = &[
    Tool {
        name: "list_posts",
        description: "List the built-in posts (name, the machine kinds each serves, description, program_units, extension, declared options) and the user's own .cps files in the user posts folder (file, path, the kinds its manifest states or null, the same manifest fields). A file that does not load lists its problem. selected is the document's post.",
        schema: s_empty,
        run: list_posts,
    },
    Tool {
        name: "select_post",
        description: "Select the document's post as one undo step: a built-in post name (see list_posts), a .cps path, or null for the default built-in post. A .cps file must read and run, and a name must be in the registry. A setup's own post is set_setup_post's.",
        schema: s_select_post,
        run: select_post,
    },
    Tool {
        name: "preview_post",
        description: "Run a post script without writing a file, and return the program text. Give the script as source (text) or path (.cps). The stream is a built-in sample (Facing, Contour, Pocket, Drilling; on the default VMC machine) or, without sample, the document's operations with the machine and post options of the setups that own them, as post reads them. A document preview passes the same gate as post with that script: a program that post blocks is refused with the same reasons (post adds the clause on its target), and engine warnings give ok: false and no program. machine names a built-in machine for a sample; a document preview refuses machine, as post takes none. post_options sets declared options of the script. Returns ok, program, lines, warnings, warning_count and swallowed, with findings, the warnings in the shape of verify's findings, and not_judged when the stock simulation did not judge the program (that line is also in warnings, and is no finding); a refusal carries reason and findings as post's does. A script that fails returns ok: false and errors, each with a message and its 1-based line and column in the script when the engine states them. The engine's runtime limits stop a script that loops.",
        schema: s_preview_post,
        run: preview_post,
    },
    Tool {
        name: "get_readback",
        description: "Post the document's program with its mounted post in memory and read it back. Returns verdict (passed, partial, not-checked or failed), blocks_post, findings and more. Each finding has rule, severity (error or not-checked), line (1-based program line, or null for the whole program), message and compared. compared is null, or for a finding that compares the plan with the program: quantity, axis, unit, planned and posted. A position is in mm. A null side means that no such word exists there. Read-back can judge a single built-in Heidenhain Klartext program in a supported frame. The post answer checks the writer's actual output, including an explicit post override. The report is advisory. If the program does not post, this tool returns the refusal.",
        schema: s_empty,
        run: get_readback,
    },
    Tool {
        name: "save_post_script",
        description: "Save a post script as a .cps file in the user posts folder (CAMCRAFT_POSTS, else the per-user data folder camcraft/posts). file is a plain file name, never a path. The script must load and run before it is saved. An existing file is replaced only with overwrite: true. The write is atomic. Returns the path, which select_post and preview_post take. A headless server saves only when it was started with --allow-post-save; a live app asks the user first.",
        schema: s_save_post_script,
        run: save_post_script,
    },
];

fn s_empty() -> Value {
    obj(json!({}), &[])
}

fn s_select_post() -> Value {
    obj(
        json!({ "post": { "type": ["string", "null"], "description": "A built-in post name, a .cps path, or null for the default built-in post." } }),
        &["post"],
    )
}

fn s_preview_post() -> Value {
    let samples: Vec<&str> = SAMPLES.iter().map(|s| s.name).collect();
    obj(
        json!({
            "source": { "type": "string", "description": "The .cps script text." },
            "path": { "type": "string", "description": "A .cps file to read instead of source." },
            "sample": { "type": "string", "enum": samples, "description": "A built-in sample stream; omitted = the document's operations." },
            "machine": { "type": "string", "description": "A built-in machine name for a sample; omitted = the default VMC. Refused without sample: the document uses the machine of its mount." },
            "post_options": { "type": "object", "description": "Values for options that the script declares (declaredOptions)." }
        }),
        &[],
    )
}

fn s_save_post_script() -> Value {
    obj(
        json!({
            "file": { "type": "string", "description": "A plain file name, such as my-post.cps (.cps is added when absent)." },
            "source": { "type": "string", "description": "The .cps script text." },
            "overwrite": { "type": "boolean", "description": "Replace an existing file of that name (default false)." }
        }),
        &["file", "source"],
    )
}

fn user_folder(env: &Env) -> Option<std::path::PathBuf> {
    env.user_posts.clone().or_else(post_store::user_dir)
}

fn sanitize_row(mut row: Value) -> Value {
    if let Some(obj) = row.as_object_mut() {
        for key in ["description", "extension", "program_units", "problem"] {
            if let Some(Value::String(s)) = obj.get_mut(key) {
                *s = crate::post::engine::sanitize_script_text(s);
            }
        }
    }
    row
}

fn list_posts(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    let builtin: Vec<Value> = posting::BUILTINS.iter().map(|(n, _)| post_store::builtin_row(n)).collect();
    let folder = user_folder(env);
    let (user, problem) = match folder.as_deref().map(post_store::user_files) {
        None => (Vec::new(), Some(format!("no user posts folder (set {} or a home folder)", post_store::ENV_VAR))),
        Some(Ok(files)) => (post_store::user_rows(&files).into_iter().map(sanitize_row).collect(), None),
        Some(Err(why)) => (Vec::new(), Some(why)),
    };
    Ok(json!({
        "selected": posting::post_ref_label(&posting::document_post_of(env.session.world())),
        "builtin": builtin,
        "user_folder": folder.map(|p| p.display().to_string()),
        "user": user,
        "user_problem": problem,
    }))
}

fn select_post(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let next = match a.get("post") {
        None => return Err("\"post\" is required (a built-in post name, a .cps path, or null for the default)".into()),
        Some(Value::Null) => PostRef::Builtin,
        Some(Value::String(s)) if s.trim().is_empty() => return Err("\"post\" must not be empty (null selects the default)".into()),
        Some(Value::String(s)) if s.trim().to_ascii_lowercase().ends_with(".cps") => PostRef::File(s.trim().to_owned()),
        Some(Value::String(s)) => PostRef::Named(s.trim().to_owned()),
        Some(other) => return Err(format!("\"post\" must be a string or null, got {other}")),
    };
    let previous = posting::post_ref_label(&posting::document_post_of(env.session.world()));
    let cmd = SelectPost::new(env.session.world(), next).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(json!({
        "post": posting::post_ref_label(&posting::document_post_of(env.session.world())),
        "previous": previous,
        "post_source": crate::post_source::document(env.session.world()).word(),
    }))
}

fn preview_script(a: &Map<String, Value>) -> Result<(String, Option<PostRef>), String> {
    match (opt_str(a, "source")?, opt_str(a, "path")?) {
        (Some(s), None) => Ok((s.to_owned(), None)),
        (None, Some(p)) => {
            let cps = crate::session_files::read_post(p).map_err(|e| format!("post script {p}: {e}"))?;
            Ok((cps, Some(PostRef::File(p.to_owned()))))
        }
        _ => Err("give exactly one of \"source\" or \"path\"".into()),
    }
}

fn option_overrides(a: &Map<String, Value>) -> Result<Option<BTreeMap<String, OptionValue>>, String> {
    let Some(raw) = a.get("post_options") else {
        return Ok(None);
    };
    let map = raw.as_object().ok_or("\"post_options\" must be an object")?;
    let mut out = BTreeMap::new();
    for (k, v) in map {
        let parsed: OptionValue = serde_json::from_value(v.clone()).map_err(|_| format!("invalid value for post option '{k}'"))?;
        out.insert(k.clone(), parsed);
    }
    Ok(Some(out))
}

/// The named built-in machine, or `None` when the call names none.
fn named_machine(a: &Map<String, Value>) -> Result<Option<Value>, String> {
    let Some(name) = opt_str(a, "machine")? else {
        return Ok(None);
    };
    let text = posting::builtin_machine_text(name)?;
    serde_json::from_str(text).map(Some).map_err(|e| format!("machine file: {e}"))
}

/// One script error as the tool states it.
fn error_json(e: &ScriptError) -> Value {
    json!({ "message": e.message, "line": e.line, "column": e.column })
}

fn preview_post(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let (cps, post) = preview_script(a)?;
    let sample = match opt_str(a, "sample")? {
        None => None,
        Some(n) => Some(SAMPLES.iter().find(|s| s.name.eq_ignore_ascii_case(n)).ok_or_else(|| {
            let names: Vec<&str> = SAMPLES.iter().map(|s| s.name).collect();
            format!("no sample named '{n}' - samples: {}", names.join(", "))
        })?),
    };
    // The document uses the machine of its mount (`post_preview::preview`
    // says why): refuse before the name is looked up.
    if sample.is_none() && a.get("machine").is_some_and(|v| !v.is_null()) {
        return Err("\"machine\" applies to a sample only; the document uses the machine of its mount".into());
    }
    let path = match &post {
        Some(PostRef::File(p)) => Some(p.as_str()),
        _ => None,
    };
    let options = option_overrides(a)?;
    let req = PreviewRequest { cps: &cps, path, sample, machine: named_machine(a)?, options: options.as_ref() };
    let got = post_preview::preview_or_refused(env.session.world(), req).map_err(|e| env.refuse(e))?;
    let errors: Vec<Value> = got.errors.iter().map(error_json).collect();
    let warnings = got.formatted_warnings();
    let warning_count = warnings.len();
    let mut out = match got.program {
        Some(program) if errors.is_empty() => json!({
            "ok": true,
            "lines": program.lines().count(),
            "program": program,
            "warnings": warnings,
            "warning_count": warning_count,
            "swallowed": got.swallowed,
        }),
        _ if warnings.is_empty() => json!({ "ok": false, "errors": errors }),
        _ => json!({ "ok": false, "errors": errors, "warnings": warnings, "warning_count": warning_count }),
    };
    // #5859: the warnings as verify findings, next to their texts.
    out["findings"] = json!(got.findings);
    if let Some(line) = got.not_judged {
        out["not_judged"] = json!(line);
    }
    Ok(out)
}

/// The refusal of a post file write in a session without the opt-in (#4688).
const POST_SAVE_REFUSED: &str = "save_post_script: refused - this session was not started with the opt-in to write post scripts (camcraft-cli mcp --allow-post-save); a post script decides the G-code that CamCraft writes";

fn save_post_script(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    if !env.post_save {
        return Err(POST_SAVE_REFUSED.into());
    }
    let file = req_str(a, "file")?;
    let source = req_str(a, "source")?;
    let overwrite = match a.get("overwrite") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("\"overwrite\" must be true or false, got {other}")),
    };
    let dir = user_folder(env).ok_or_else(|| format!("no user posts folder (set {} or a home folder)", post_store::ENV_VAR))?;
    let (path, replaced) = post_store::save(&dir, file, source, overwrite)?;
    Ok(json!({ "path": path.display().to_string(), "replaced": replaced, "bytes": source.len() }))
}

/// The `get_readback` tool (#5859): the read-back of the document's posted program.
fn get_readback(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    crate::posting_readback::readback_document(env.session.world()).map(|v| v.to_json())
}

/// The `post` tool: write the program to an NC file.
pub(super) fn post(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let to = req_str(a, "output")?;
    let mut opts = json!({ "to": to });
    if let Some(p) = opt_str(a, "post")? {
        opts["cps"] = json!(p);
    }
    // #1532: the between-setups choice, its own undo step. #4783: the
    // step is kept only when the post is not refused.
    let mut out = match opt_str(a, "between_setups")? {
        Some(word) => post_between_setups(env, word, opts)?,
        None => crate::script::api::v_post(env, vec![opts])?,
    };
    // #388: a program over several mounts names its files itself;
    // otherwise what v_post itself reports as written, not the path asked for.
    if out.get("files").is_none() {
        out["files"] = json!([out.get("path").cloned().unwrap_or_else(|| json!(to))]);
    }
    // #7222: the posted program's time by operation, as get_job reads it.
    out["program_time"] = crate::program_time::program(env.session.world()).to_json();
    // #7223: minimum signed distances from tools/holders to fixtures.
    out["fixture_clearance"] = crate::fixture_clearance::program(env.session.world()).to_json();
    Ok(out)
}

/// Post with the program's between-setups choice (#1532) set where the
/// program reads it: the active setup's own post options when it owns
/// them, else the document's - through the undoable command, one undo
/// step; the current choice again changes nothing.
fn post_between_setups(env: &mut Env, word: &str, opts: Value) -> Result<Value, String> {
    use crate::schema::{BetweenSetups, PostOptions};
    let want = BetweenSetups::from_word(word).ok_or_else(|| {
        let words: Vec<&str> = BetweenSetups::ALL.iter().map(|b| b.word()).collect();
        format!("unknown between_setups '{word}' - one of: {}", words.join(", "))
    })?;
    let active = crate::setup::active(env.session.world());
    if let Some(name) = active.as_deref()
        && let Some(own) = crate::setup_post_options::own(env.session.world(), Some(name))
    {
        if own.between_setups == want {
            return crate::script::api::v_post(env, vec![opts]);
        }
        let next = PostOptions { between_setups: want, ..own };
        let cmd = crate::commands::SetSetupPostOptions::new(env.session.world(), name, Some(next)).map_err(|e| e.to_string())?;
        return post_under(env, cmd, opts);
    }
    let doc = crate::setup_post_options::document(env.session.world());
    if doc.between_setups == want {
        return crate::script::api::v_post(env, vec![opts]);
    }
    let next = PostOptions { between_setups: want, ..doc };
    let cmd = crate::commands::SetPostOptions::new(env.session.world(), next).map_err(|e| e.to_string())?;
    post_under(env, cmd, opts)
}

/// Post with `cmd` applied (#4783). The change runs through the session
/// history as one group (#6879): a refused post rolls the group back and
/// leaves the document and both stacks as they were. A program that posts
/// makes the change one undo step.
fn post_under(env: &mut Env, cmd: impl crate::commands::Command + 'static, opts: Value) -> Result<Value, String> {
    env.session.history_mut().begin_group("Post with change");
    env.session.execute(cmd);
    match crate::script::api::v_post(env, vec![opts]) {
        Ok(value) => {
            env.session.history_mut().commit_group();
            Ok(value)
        }
        Err(e) => {
            env.session.rollback_group();
            Err(e)
        }
    }
}
