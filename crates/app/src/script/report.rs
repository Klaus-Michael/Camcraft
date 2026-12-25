//! `cam.report()` - the job on one page. Every number is read from
//! the same seams the Setup sheet draws (the tool list's time law,
//! the operation order), never recomputed here: a report that
//! invented its own arithmetic would be a second truth, and the
//! batch lane exists to avoid exactly that.

use super::fnum;
use super::api::ops_view;
use super::Env;

use crate::tool_list;

use serde_json::{json, Value};

pub(crate) fn summary(env: &Env) -> Value {
    let rows = tool_list::program(env.session.world());
    let (mut minutes, mut cut, mut rapid) = (0.0f64, 0.0f64, 0.0f64);
    let tools: Vec<Value> = rows
        .iter()
        .map(|r| {
            minutes += r.minutes;
            cut += r.cut_mm;
            rapid += r.rapid_mm;
            json!({
                "tool": r.tool,
                "ops": r.ops,
                "cut_mm": fnum(r.cut_mm),
                "rapid_mm": fnum(r.rapid_mm),
                "minutes": fnum(r.minutes),
                "changes": r.changes,
            })
        })
        .collect();
    json!({
        "document": env.session.path().map(|p| p.display().to_string()),
        "posted": env.posted.as_ref().map(|p| p.display().to_string()),
        "operations": ops_view(env),
        "tools": tools,
        "minutes": fnum(minutes),
        "cut_mm": fnum(cut),
        "rapid_mm": fnum(rapid),
        // #7222: cutting, rapid and tool-change time by operation.
        "program_time": crate::program_time::program(env.session.world()).to_json(),
        // #7223: minimum signed distances from tools/holders to fixtures.
        "fixture_clearance": crate::fixture_clearance::program(env.session.world()).to_json(),
    })
}

/// Build the shared `cam.post` summary fields (`path`, `ops`, `lines`,
/// `not_judged`) and record the first written file on `env.posted`.
fn posted_header(env: &mut Env, items: &[(&std::path::Path, &crate::posting::Posted)]) -> Value {
    let ops: usize = items.iter().map(|(_, p)| p.ops).sum();
    let lines: usize = items.iter().map(|(_, p)| p.lines).sum();
    let first = items.first().copied();
    env.posted = first.map(|(path, _)| path.to_path_buf());
    let mut out = json!({
        "path": first.map(|(path, _)| path.display().to_string()).unwrap_or_default(),
        "ops": ops,
        "lines": lines,
    });
    if let Some(line) = first.and_then(|(_, p)| p.not_judged.as_ref()) {
        out["not_judged"] = json!(line);
    }
    let mut warnings: Vec<&str> = Vec::new();
    for (_, p) in items {
        for w in &p.warnings {
            if !warnings.contains(&w.as_str()) {
                warnings.push(w.as_str());
            }
        }
    }
    if !warnings.is_empty() {
        out["warning"] = json!(warnings.join("; "));
    }
    // #5859: the same warnings as verify findings, each once.
    let mut findings: Vec<Value> = Vec::new();
    for f in items.iter().flat_map(|(_, p)| p.warning_findings()) {
        if !findings.contains(&f) {
            findings.push(f);
        }
    }
    out["findings"] = Value::Array(findings);
    out
}

/// Push deduplicated post warnings and an optional caller warning to `env.logs` (#6132).
pub(crate) fn log_post_warnings<'a>(
    env: &mut Env,
    posted: impl IntoIterator<Item = &'a crate::posting::Posted>,
    extra: Option<&str>,
) {
    for p in posted {
        for w in &p.warnings {
            if !env.logs.contains(w) {
                env.logs.push(w.clone());
            }
        }
    }
    if let Some(w) = extra {
        env.logs.push(w.to_owned());
    }
}

fn append_warning(out: &mut Value, warning: Option<&str>) {
    if let Some(w) = warning {
        let combined = match out.get("warning").and_then(Value::as_str) {
            Some(existing) if !existing.is_empty() => format!("{existing}; {w}"),
            _ => w.to_owned(),
        };
        out["warning"] = json!(combined);
        if let Some(findings) = out["findings"].as_array_mut() {
            findings.push(crate::posting::warning_finding(None, w));
        }
    }
}

/// `cam.post`'s answer (#388): one file reads as it always did (path,
/// ops, lines); a program over several mounts adds `files` (every path,
/// program order), `split` (`per_setup` or `per_machine_and_post`, #7055)
/// and `mounts` (each file's setups, machine, post, ops,
/// lines - and its text when asked), `path` naming the first.
pub(crate) fn posted_view(
    env: &mut Env,
    files: Vec<crate::posting::PostedMount>,
    with_program: bool,
    warning: Option<&str>,
) -> Value {
    let items: Vec<_> = files.iter().map(|f| (f.path.as_path(), &f.posted)).collect();
    let mut out = posted_header(env, &items);
    append_warning(&mut out, warning);
    // #5859: the read-back of what was written, as structured findings.
    out["readback"] = crate::posting_readback::readback_of_files(env.session.world(), &files).to_json();
    if let [file] = files.as_slice()
        && !file.posted.bundle_files.is_empty()
    {
        out["format"] = json!("Agie native wire EDM");
        out["files"] = json!(file.posted.bundle_files);
        out["working_steps_generated"] = json!(false);
        out["controller_review"] = json!(file.posted.controller_review);
        if let Some(fields) = out.as_object_mut() { fields.remove("lines"); }
        return out;
    }
    if files.len() <= 1 {
        if with_program && let Some(f) = files.first() {
            out["program"] = json!(f.posted.program);
        }
        return out;
    }
    out["files"] = json!(files.iter().map(|f| f.path.display().to_string()).collect::<Vec<_>>());
    // #7055: why the program split - one file per setup, or per machine and post.
    out["split"] = json!(crate::posting::split_kind(env.session.world()).key());
    let mounts: Vec<Value> = files
        .iter()
        .map(|f| {
            let mut m = json!({
                "path": f.path.display().to_string(),
                "setups": f.mount.setups,
                "machine": crate::setup_mount::machine_label(&f.mount.machine),
                "post": crate::posting::post_ref_label(&f.mount.post),
                "ops": f.posted.ops,
                "lines": f.posted.lines,
            });
            if with_program {
                m["program"] = json!(f.posted.program);
            }
            m
        })
        .collect();
    out["mounts"] = Value::Array(mounts);
    out
}

/// `cam.post`'s answer when `per_op` writes one standalone program per
/// operation (#2188): lists every written file and per-operation entry.
pub(crate) fn posted_per_op_view(
    env: &mut Env,
    dir: &std::path::Path,
    program: &str,
    files: Vec<crate::posting::PostedFile>,
    with_program: bool,
    warning: Option<&str>,
) -> Value {
    let leftover = crate::posting::leftover_files(dir, program, &files);
    let items: Vec<_> = files.iter().map(|f| (f.path.as_path(), &f.posted)).collect();
    let mut out = posted_header(env, &items);
    append_warning(&mut out, warning);
    out["files"] = json!(files.iter().map(|f| f.path.display().to_string()).collect::<Vec<_>>());
    out["readback"] = crate::posting_readback::ReadbackView::not_checked("one program is written for each operation; read-back reads one whole program").to_json();
    if !leftover.is_empty() {
        out["leftover_files"] = json!(leftover.iter().map(|p| p.display().to_string()).collect::<Vec<_>>());
    }
    if files.len() == 1 {
        if with_program && let Some(f) = files.first() {
            out["program"] = json!(f.posted.program);
        }
        return out;
    }
    let ops_view: Vec<Value> = files
        .iter()
        .map(|f| {
            let mut row = json!({
                "path": f.path.display().to_string(),
                "operation": f.op,
                "lines": f.posted.lines,
            });
            if with_program {
                row["program"] = json!(f.posted.program);
            }
            row
        })
        .collect();
    out["operations"] = Value::Array(ops_view);
    out
}

/// Split a `cam.post` target path into `(output_dir, program_prefix)`
/// for `post_per_op`; folder paths use the `"program"` prefix inside that folder.
pub(super) fn per_op_target(to: &std::path::Path) -> Result<(&std::path::Path, &str), String> {
    if to.as_os_str().is_empty() {
        return Err("a \"to\" path is required - a program that exists nowhere is not a result".into());
    }
    let s = to.as_os_str().to_string_lossy();
    if to.is_dir() || s.ends_with('/') || s.ends_with('\\') {
        return Ok((to, "program"));
    }
    let dir = to.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));
    let program = to.file_stem().and_then(|s| s.to_str()).unwrap_or("program");
    Ok((dir, program))
}
