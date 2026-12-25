//! The verbs: every `cam` method as a pure JSON function over the
//! run's document. No JsValue crosses in here - the dispatcher has
//! already spoken to serde (script/mod.rs's bridge law) - and no
//! world write skips a command (the seam law). A verb that could not
//! do its whole job returns `Err(reason)`; the dispatcher records it,
//! and the script sees a catchable `Error` whose text is the reason.

use super::{arg_opt, arg_str, inventory, only_keys, Env};
// #6127: the verb lives in its own module; callers keep `api::v_generate`, and
// the MCP background lane shares its refusal text.
pub(crate) use super::generate::{outcome_text, v_generate};
pub(crate) use super::op_view::{failure_view, mark_incomplete, op_view, ops_view};

use crate::commands::{ImportMode, ImportModel, ImportTools};
use crate::{model, operation::OpStatus, posting};
#[path = "gate_ops.rs"] mod gate_ops; // #4812: the gate's problem_ops

use flecs_ecs::prelude::Entity;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// `cam.load(path)` - open a project file into this run's world. The
/// loader replaces the document and clears the history (M1.2), and
/// the run owns that law here exactly as the app's menu does.
pub(crate) fn v_load(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let path = PathBuf::from(arg_str(&args, 0, "a project path")?);
    // #6881: the app's one open; a refused read leaves the document and its undo/redo intact.
    let loaded = crate::project::load_document_path(&path).map_err(|e| e.to_string())?;
    let notes = loaded.notes().to_vec();
    crate::project::install_document(slots(env), loaded);
    env.posted = None;
    let mut out = json!({ "path": path.display().to_string(), "operations": ops_view(env) });
    if !notes.is_empty() {
        out["notes"] = json!(notes);
    }
    Ok(out)
}

/// The run's document, lent to the app's open and save (#6881).
fn slots(env: &mut Env) -> crate::project::DocumentSlots<'_> {
    env.session.document_slots(&mut env.doc_read_only)
}

/// `cam.save(path?, options?)` - write the document. With no path this saves
/// over the file `cam.load` opened; with neither, it refuses - a
/// document that silently goes nowhere is the silent-wrong answer. A
/// document open read-only is not saved over its own file (#3609).
/// #3608: a save over the file loaded or saved here is refused when another
/// program changed it since, unless `options.overwrite` is true.
pub(crate) fn v_save(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    if args.len() > 2 {
        return Err(format!("save takes a path and one options object, got {} arguments", args.len()));
    }
    let path = match arg_opt(&args, 0, "a project path")? {
        Some(p) => PathBuf::from(p),
        None => env.session.path().map(Path::to_path_buf).ok_or("no document was loaded to save over - pass a path")?,
    };
    let overwrite = super::save_guard::overwrite(args.get(1))?;
    // #6881: the app's one save; a script or an agent words the changed-on-disk refusal with its override.
    crate::project::save_document(slots(env), &path, overwrite).map_err(|e| match e {
        crate::project::SaveError::ChangedOnDisk(_) => super::save_guard::changed_refusal(&path),
        e => e.to_string(),
    })?;
    Ok(json!({ "path": path.display().to_string() }))
}

/// `cam.import(path, name?, facetBudget?)` - parse a mesh file and land
/// it as a model entity, by its file stem unless named otherwise (a null
/// name keeps the stem). `facetBudget` is the STEP facet budget (#1054):
/// absent or null is the default; out of bounds, or given for a file that
/// is not STEP, refuses by name. `units` (#1874) is the length unit,
/// `"mm"` or `"in"`, for a STEP file that states none: such a file is
/// refused without it, never read in a guessed unit. A name that
/// already wears a model updates it (the revision counts, the stale
/// marks follow); a name that belongs to setup furniture refuses -
/// an import never overwrites the stock solid by accident.
pub(crate) fn v_import(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let path = PathBuf::from(arg_str(&args, 0, "a mesh path")?);
    // The command's own construction door: parse, validate, and the
    // extension refusals (IGES needs a kernel we do not have) are
    // ImportModel's law, not a second copy here.
    let explicit = crate::geometry::import::step_budget::from_json(args.get(2))?;
    // #1185: no budget given -> a re-import keeps the model's recorded one.
    let given_name = arg_opt(&args, 1, "a model name")?;
    let budget = explicit.or_else(|| crate::model_fidelity::reimport_budget(env.session.world(), &path, given_name.as_deref()));
    let units = match arg_opt(&args, 3, "a length unit")? {
        None => None,
        Some(u) => Some(crate::units::Unit::parse(&u).ok_or_else(|| format!("the length unit must be \"mm\" or \"in\", got \"{u}\""))?),
    };
    let imp = ImportModel::within_in(&path, budget, units).map_err(|e| e.to_string())?;
    let notes = imp.notes().to_vec();
    let landed =
        super::model_import::land(env, &path, imp, given_name.as_deref())?;
    let entity = model::find_by_name(env.session.world(), &landed.name);
    let facets = entity.and_then(|e| model::facets_of(env.session.world(), &e)).map_or(0, |a| a.len());
    let mut out = json!({ "model": landed.name, "facets": facets });
    if let Some(names) = landed.updated_models {
        out["updated_models"] = json!(names);
    }
    // #864: a mesh imported coarser than the importer promises says so,
    // with the error it carries; a full-fidelity import adds nothing.
    if let Some((e, chord)) = entity.and_then(|e| crate::model_fidelity::chord_of(env.session.world(), &e).map(|c| (e, c))) {
        out["reduced_fidelity"] = crate::mesh_open::facts(env.session.world(), &e, chord);
    }
    if let Some(b) = entity.and_then(|e| crate::model_fidelity::budget_of(env.session.world(), &e)) {
        out["facet_budget"] = json!(b);
    }
    // #1573 review: what the importer changed (a STEP face flipped to agree
    // with its neighbours) is in the result, by name.
    if !notes.is_empty() {
        out["notes"] = json!(notes);
    }
    // #3915: the picks that followed their SolidCraft names at this
    // update, and each that could not, by operation and name.
    if let Some(p) = landed.picks {
        out["picks"] = p;
    }
    Ok(out)
}

/// `cam.exportTools(path, format?, units?)` - write the document's tools
/// as a CamCraft `.camtools` library, a Tormach PathPilot `.csv` tool
/// table, or a Hurco WinMax `.TCM` tool library (#300, #2566).
pub(crate) fn v_export_tools(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    if args.is_empty() || args.len() > 3 {
        return Err(format!("exportTools takes 1 to 3 arguments, got {}", args.len()));
    }
    let path = PathBuf::from(arg_str(&args, 0, "a tool library path")?);
    let explicit_format = match arg_opt(&args, 1, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(&f)?,
    };
    let explicit_unit = match arg_opt(&args, 2, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(&u)?),
    };
    export_tools(env, &path, explicit_format, explicit_unit)
}

/// Shared export helper behind `cam.exportTools` and MCP `export_tool_library`.
pub(crate) fn export_tools(
    env: &Env,
    path: &Path,
    explicit_format: Option<crate::tool_table::ToolTableFormat>,
    explicit_unit: Option<crate::units::Unit>,
) -> Result<Value, String> {
    let out = crate::tool_table::export_for_path(env.session.world(), path, explicit_format, explicit_unit)?;
    let count = model::named_entities(env.session.world())
        .iter()
        .filter(|(_, e)| model::tool_of(env.session.world(), e).is_some())
        .count();
    crate::data_dir::check_written_size(path, out.text.len(), crate::data_dir::MAX_LIBRARY_BYTES)
        .and_then(|()| std::fs::write(path, out.text))
        .map_err(|e| format!("tool library not written to {}: {e}", path.display()))?;
    Ok(json!({ "path": path.display().to_string(), "tools": count, "format": out.format.label() }))
}

/// `cam.importTools(path, mode?, holders?, format?, units?)` - read a
/// tool library or machine tool table into the document through
/// `ImportTools`, one undo step (#300, #889, #899, #2566).
pub(crate) fn v_import_tools(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    if args.is_empty() || args.len() > 5 {
        return Err(format!("importTools takes 1 to 5 arguments, got {}", args.len()));
    }
    let path = PathBuf::from(arg_str(&args, 0, "a tool library path")?);
    let mode = match args.get(1) {
        None | Some(Value::Null) => ImportMode::Add,
        Some(v) => ImportMode::parse(v.as_str().ok_or("import mode must be a string")?)?,
    };
    let holders = match args.get(2) {
        None | Some(Value::Null) => true,
        Some(Value::Bool(b)) => *b,
        Some(other) => return Err(format!("holders must be true or false, got {other}")),
    };
    let explicit_format = match arg_opt(&args, 3, "format")? {
        None => None,
        Some(f) => crate::tool_table::ToolTableFormat::parse_opt(&f)?,
    };
    let explicit_unit = match arg_opt(&args, 4, "units")? {
        None => None,
        Some(u) => Some(crate::tool_table::parse_unit(&u)?),
    };
    import_tools(env, &path, mode, holders, explicit_format, explicit_unit)
}

/// The import behind `cam.importTools` and MCP's `import_tool_library`.
pub(crate) fn import_tools(
    env: &mut Env,
    path: &Path,
    mode: ImportMode,
    holders: bool,
    explicit_format: Option<crate::tool_table::ToolTableFormat>,
    explicit_unit: Option<crate::units::Unit>,
) -> Result<Value, String> {
    let text = crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_LIBRARY_BYTES)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let (format, library) = crate::tool_table::parse_import_for(
        env.session.world(),
        &text,
        path,
        explicit_format,
        explicit_unit,
    )?;
    let cmd = ImportTools::with_options(env.session.world(), library, mode, holders)
        .map_err(|e| e.to_string())?;
    let report = cmd.report().clone();
    env.session.execute(cmd);
    let renamed: Vec<Value> = report
        .renamed
        .iter()
        .map(|(from, to)| json!({ "from": from, "to": to }))
        .collect();
    Ok(json!({
        "path": path.display().to_string(),
        "format": format.label(),
        "added": report.added,
        "renamed": renamed,
        "skipped": report.skipped,
        "updated": report.updated,
        "replaced": report.replaced,
        "removed": report.removed,
        "mode": mode.label(),
        "holders": report.holders,
        "holders_left_out": report.holders_left_out,
        "summary": report.summary(),
    }))
}

/// `cam.operations()` - the tree's own order, one row per operation.
pub(crate) fn v_operations(env: &mut Env, _args: Vec<Value>) -> Result<Value, String> {
    Ok(ops_view(env))
}

/// The operations a `generate` call runs, in program order: every one
/// for no names (the caller skips the Ok ones as it reaches them), or
/// each named one. #3035: the MCP server's background generate reads
/// the same list, so the two paths cannot disagree on what runs.
pub(crate) fn generate_targets(env: &Env, args: &[Value]) -> Result<Vec<(String, Entity)>, String> {
    let all = inventory(env);
    Ok(if args.is_empty() {
        all.iter()
            .map(|(n, e, _)| (n.clone(), *e))
            .collect()
    } else {
        let mut out = Vec::with_capacity(args.len());
        for i in 0..args.len() {
            let name = arg_str(args, i, "an operation name")?;
            match all.iter().find(|(n, e, _)| *n == name || model::operation_label(env.session.world(), n, e) == name) {
                Some((key, e, _)) => out.push((key.clone(), *e)),
                None => return Err(format!("no operation named '{name}'")),
            }
        }
        out
    })
}

/// A refused generation as the script's (and MCP's) error: the refusal,
/// plus - when the generator handed back the moves it had built (#261
/// part 3) - how many there were. The moves themselves stay out: they are
/// the GUI's display-only ghost, never kept, never a toolpath.
pub fn refusal_text(name: &str, e: &crate::commands::CommandError) -> String {
    match e.ghost() {
        Some(g) => format!(
            "{name} - {e} [a partial path of {} move(s){} was built before the refusal; it is not kept]",
            g.len(),
            if g.truncated() { ", capped" } else { "" }
        ),
        None => format!("{name} - {e}"),
    }
}

/// Does this operation hold the post with its own warnings? The rule
/// `posting::stream_records` applies when it writes the program: a
/// suppressed op is not in the program, and every live warning (cached and
/// first-traverse rechecked) that `blocks_post()` refuses the
/// post (a scallop or probe-search note never does). #722: `ok` read only
/// generation status, so it said `true` for a program the post refused.
/// #6123: the same predicate as every operation row's status word.
fn holds_post(env: &Env, entity: &Entity) -> bool {
    crate::operation::post_hold(env.session.world(), entity).holds()
}

/// `cam.verify(...names)` - what the post would say, without writing:
/// per-operation status and cached warnings, and the program-level
/// gate over the active program (gouge, machine limits, the probe
/// verdict) once every operation of it is fresh. While any operation of
/// the program is stale or never generated the gate is SKIPPED and says
/// why - its verdict would speak of paths older than the inputs, and a
/// stale answer about metal is worse than none. `ok` is the post's whole
/// verdict: every op in scope fresh, the gate passed, and no op in
/// scope holding the post with its own warnings (named under
/// `held_by`).
///
/// #5855: the program is `active_program`'s, the one the post writes. A
/// suppressed operation keeps its row (marked `suppressed`) and is named
/// under `not_in_program`; its status holds nothing. Named by the caller
/// it makes `ok` false - the post does not write it. Every operation
/// suppressed is the post's own refusal, as a gate problem.
pub(crate) fn v_verify(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let all = inventory(env);
    let named = !args.is_empty();
    let scope: Vec<(String, Entity, OpStatus)> = if args.is_empty() {
        all.clone()
    } else {
        let mut out = Vec::with_capacity(args.len());
        for i in 0..args.len() {
            let name = arg_str(&args, i, "an operation name")?;
            match all.iter().find(|(n, e, _)| *n == name || model::operation_label(env.session.world(), n, e) == name) {
                Some(row) => out.push(row.clone()),
                None => return Err(format!("no operation named '{name}'")),
            }
        }
        out
    };
    let mut operations = Vec::with_capacity(scope.len());
    let mut not_in_program = Vec::new();
    for (n, e, _) in &scope {
        let mut row = op_view(env, n, e, true);
        if crate::active_program::is_suppressed(env.session.world(), e) {
            row["suppressed"] = json!(true);
            not_in_program.push(model::operation_label(env.session.world(), n, e));
        }
        operations.push(row);
    }
    // The gate judges the PROGRAM - every unsuppressed operation of the
    // document - so it runs (or not) on the program's freshness, whatever
    // slice the caller named. A judgment that could not run never reads
    // as passed.
    let program = crate::active_program::membership(env.session.world());
    let gate = if let Some(why) = program.refusal().filter(|_| !all.is_empty()) {
        // Every operation is suppressed: nothing posts, in the post's words.
        json!({ "ok": false, "problems": [why], "problem_kinds": [posting::GateProblemKind::EmptyProgram.name()] })
    } else if program.is_fresh(env.session.world()) {
        // The not-judged line rides beside the problems: a gate that
        // passed without the material sim is said so, never silently.
        let r = posting::verify_report(env.session.world()); // #8606: and what only the post refuses
        let mut g = gate_ops::gate_json(env, &r); // #4812: and problem_ops; #5859: and problem_kinds
        if let Some(line) = r.not_judged {
            g["not_judged"] = json!(line);
        }
        if !r.warnings.is_empty() {
            g["warnings"] = gate_warnings(env, &r.warnings, &mut operations);
        }
        g
    } else {
        json!({ "ok": false, "problems": [], "problem_kinds": [], "skipped": "an operation is stale or never generated - regenerate before judging the program" })
    };
    // #5942: an incomplete path is current and correct; it does not gate.
    let ops_ok = operations
        .iter()
        .all(|o| o["suppressed"] == json!(true) || o["status"] == json!("ok") || o["status"] == json!("incomplete"));
    let held_by: Vec<String> = scope
        .iter()
        .filter(|(_, e, _)| holds_post(env, e))
        .map(|(n, e, _)| model::operation_label(env.session.world(), n, e))
        .collect();
    // A gate that was skipped or refused is never `ok`, so `gate.ok`
    // carries the program's freshness too.
    let asked_for_absent = named && !not_in_program.is_empty();
    let ok = ops_ok && gate["ok"] == json!(true) && held_by.is_empty() && !asked_for_absent;
    Ok(json!({ "ok": ok, "operations": operations, "gate": gate, "held_by": held_by, "not_in_program": not_in_program }))
}

/// #3456: the program laws' non-blocking findings (a plasma tip-up or
/// kerf crossing) as data: each joins its op's `warnings` row (when the
/// op is in scope) and the gate's `warnings` list, op named by label.
/// They hold nothing - the law that found them warns, and `ok` follows
/// the problems and `held_by` alone.
fn gate_warnings(env: &Env, warnings: &[posting::GateWarning], operations: &mut [Value]) -> Value {
    let mut out = Vec::with_capacity(warnings.len());
    for w in warnings {
        if let Some(list) = operations
            .iter_mut()
            .find(|o| o["key"] == json!(w.op))
            .and_then(|o| o["warnings"].as_array_mut())
        {
            list.push(json!(w.message));
        }
        let label = model::find_by_name(env.session.world(), &w.op)
            .map_or_else(|| w.op.clone(), |e| model::operation_label(env.session.world(), &w.op, &e));
        out.push(json!({ "op": label, "kind": w.kind, "message": w.message }));
    }
    Value::Array(out)
}

/// `cam.check()` - the whole document's `verify`, the way the post
/// gate reads it: one judgment, spelled two ways, never two code paths.
pub(crate) fn v_check(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    v_verify(env, args)
}

/// `cam.post({to, cps?, program?})` - translate the program and write
/// the file, through the app's own `post_script` (validation, the
/// verification gate, the engine, the all-or-nothing write - nothing
/// is re-implemented here). `cps` picks a built-in by name or a user
/// `.cps` by path; omitted means the document's own post.
/// `program: true` also hands the text back to the script.
pub(crate) fn v_post(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let opts = only_keys(
        args.first().unwrap_or(&Value::Null),
        &["to", "cps", "program", "options"],
    )?;
    let to = match opts.get("to") {
        Some(Value::String(s)) => PathBuf::from(s),
        Some(_) => return Err("\"to\" must be a path string".into()),
        None => return Err("a \"to\" path is required - a program that exists nowhere is not a result".into()),
    };
    // Omitted: each mount's own post (#388); named: that script for all.
    let cps = match opts.get("cps") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(posting::resolve_cps(s)?),
        Some(_) => return Err("\"cps\" must be a built-in name or a .cps path".into()),
    };
    let with_program = match opts.get("program") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("\"program\" must be true or false".into()),
    };
    let extra = match opts.get("options") {
        None | Some(Value::Null) => None,
        Some(v) => Some(posting::json_map_to_overrides(v)?),
    };
    if posting::post_options(env.session.world()).per_op {
        let (dir, program) = super::report::per_op_target(&to)?;
        let target = crate::post_run::PostTarget::PerOp { dir, program };
        let run = crate::post_run::run_post(env.session.world(), target, cps.as_ref(), extra.as_ref())
            .map_err(|e| crate::post_refusal_note::refused_in_folder(env.refuse(e), dir))?;
        let files = run.files.into_per_op()?;
        super::report::log_post_warnings(env, files.iter().map(|f| &f.posted), run.warning.as_deref());
        return Ok(super::report::posted_per_op_view(env, dir, program, files, with_program, run.warning.as_deref()));
    }
    let run = crate::post_run::run_post(env.session.world(), crate::post_run::PostTarget::Mounts(&to), cps.as_ref(), extra.as_ref())
        .map_err(|e| crate::post_refusal_note::refused(env.refuse(e), &to))?;
    let files = run.files.into_mounts()?;
    super::report::log_post_warnings(env, files.iter().map(|f| &f.posted), run.warning.as_deref());
    Ok(super::report::posted_view(env, files, with_program, run.warning.as_deref()))
}

/// `cam.report()` - the job on one page: the tree, the tool list, the
/// totals, and what this run opened and wrote.
pub(crate) fn v_report(env: &mut Env, _args: Vec<Value>) -> Result<Value, String> {
    Ok(super::report::summary(env))
}

/// `cam.result()` - the value the previous verb returned. The one
/// push into the sandbox the host cannot avoid: shapes too large to
/// chain, parked rather than re-run.
pub(crate) fn v_result(env: &mut Env, _args: Vec<Value>) -> Result<Value, String> {
    Ok(env.last_value.clone())
}

/// `cam.log(...)` - the run's console: strings verbatim, everything
/// else as JSON text (js.rs's serialization law, so a logged object
/// reads the same here and in the envelope).
pub(crate) fn v_log(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    for v in args {
        let text = match v {
            Value::String(s) => s,
            other => other.to_string(),
        };
        env.logs.push(text);
    }
    Ok(Value::Null)
}
