//! One NC file per operation (#111): the program cut into standalone
//! programs, one per operation, so an operator can rerun or prove out
//! a single op on its own.
//!
//! Provenance: our own design (issue #111, RECOMMENDED.md); the gate is
//! `posting`'s own, and each file's shape (header, tool change, safe
//! start, end) is the dialect's whole-program shape from the shipped
//! `.cps` scripts - public RS-274 / ISO 6983 behaviour only, per the
//! Clean-Room Protocol.
//!
//! The law: every file is judged before any is written. The program
//! gate (freshness, tools, gouge, limits, fixtures, probe) runs once
//! over the same op list, each op's own post must come back with no
//! counted warning, and only then are the files written - each staged
//! beside its target and renamed into place, keeping the previous file
//! until the set is ready. A refusal anywhere writes nothing: never a
//! folder with ops 1 and 3 but not 2.

use super::write::write_all;
#[path = "posting_hold.rs"]
mod hold;
pub use hold::{post_hold, post_hold_in, AGIE_NOT_RUN};
#[path = "posting_job.rs"]
pub mod job;
use super::{
    mounts::posted_machine_for, post_of_setup, prepare_streams, script_of, script_source, viewer_map, Posted, Refusal,
};
use crate::post::{engine, options::OptionValue};
use crate::schema::PostRef;
use flecs_ecs::prelude::World;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One written program of a per-operation post.
#[derive(Debug)]
pub struct PostedFile {
    /// Where it was written.
    pub path: PathBuf,
    /// The operation it carries (entity name).
    pub op: String,
    /// The program as posted, the same evidence a whole-job post gives.
    pub posted: Posted,
}

/// A post script as a per-op post resolves it: its label (a post
/// file's path, for a refusal to name; `None` for a caller's own text)
/// and its text.
type Script = (Option<String>, String);

/// Which post identity supplies stored options for each operation.
enum ScriptPost<'a> {
    Setup,
    Explicit(&'a PostRef),
    Anonymous,
}

/// Longest sanitised operation name in a file name: a file system
/// limit is never the reason a post fails.
const NAME_MAX: usize = 48;

/// A name cut to the portable file-name characters (ASCII letters,
/// digits, `-`, `_`; everything else becomes `_`, runs collapse, ends
/// are trimmed). Empty after that is `fallback`.
pub(super) fn sanitise(name: &str, fallback: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        let c = if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' };
        if c == '_' && out.ends_with('_') {
            continue;
        }
        out.push(c);
    }
    let cut: String = out.trim_matches('_').chars().take(NAME_MAX).collect();
    let cut = cut.trim_end_matches('_');
    if cut.is_empty() { fallback.to_owned() } else { cut.to_owned() }
}

/// The file stem of operation `index` (1-based, program order):
/// `<program>_<nn>_<op>`, both names sanitised, `nn` at least two
/// digits so a folder listing sorts in program order.
#[must_use]
pub fn file_stem(program: &str, index: usize, op_name: &str) -> String {
    format!("{}_{index:02}_{}", sanitise(program, "program"), sanitise(op_name, "op"))
}

/// Post every program operation into `dir` as its own standalone
/// program, each through its own setup's post for its own setup's
/// machine (#388). See [`post_per_op_script`].
pub fn post_per_op(world: &World, dir: &Path, program: &str) -> Result<Vec<PostedFile>, String> {
    post_per_op_with_script_options(world, dir, program, None)
}

/// [`post_per_op`] with temporary per-run script option overrides (#258).
pub fn post_per_op_with_script_options(
    world: &World,
    dir: &Path,
    program: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Vec<PostedFile>, String> {
    Ok(per_op_by_setup(world, dir, program, extra, PerOpMode::Write)?)
}

/// The hold leaves out destination checks. A post job keeps the same
/// preflight as a synchronous post and leaves publication to its caller.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PerOpMode {
    Hold,
    Check,
    Write,
}

pub(super) fn per_op_by_setup(
    world: &World,
    dir: &Path,
    program: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
    mode: PerOpMode,
) -> Result<Vec<PostedFile>, Refusal> {
    // Every mount's script first: a post that cannot be read refuses
    // before anything is judged.
    let mounts = crate::setup_mount::program_mounts(world, true);
    if mounts.is_empty() {
        script_source(world)?;
    }
    let mut scripts: Vec<(Vec<String>, Script)> = Vec::with_capacity(mounts.len());
    for m in mounts {
        let (label, text) = script_of(&m.post)?;
        scripts.push((m.setups, (Some(label), text)));
    }
    post_per_op_with(world, (dir, mode), program, ScriptPost::Setup, extra, |setup| {
        scripts.iter().find(|(s, _)| s.contains(&setup.to_owned())).map(|(_, t)| t.clone())
    })
}

/// [`post_per_op`] at a given script. Suppressed ops write no file
/// (`program_ops` leaves them out). Each op's stream posts alone, as
/// program number 1, 2, 3... (the O-word a numbering dialect writes),
/// so each file opens with the header and units, calls its own tool,
/// states its work offset, spindle and coolant, and ends with the
/// dialect's spindle stop, coolant off, home and program end.
pub fn post_per_op_script(
    world: &World,
    dir: &Path,
    program: &str,
    cps: &str,
) -> Result<Vec<PostedFile>, String> {
    post_per_op_script_with_options(world, dir, program, cps, None)
}

/// [`post_per_op_script`] with temporary per-run script option overrides (#258).
pub fn post_per_op_script_with_options(
    world: &World,
    dir: &Path,
    program: &str,
    cps: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Vec<PostedFile>, String> {
    Ok(post_per_op_with(world, (dir, PerOpMode::Write), program, ScriptPost::Anonymous, extra, |_| Some((None, cps.to_owned())))?)
}

/// Post every operation through a resolved post, retaining its identity so
/// each operation's matching document/setup script options apply.
pub fn post_per_op_for_post_with_options(
    world: &World,
    dir: &Path,
    program: &str,
    post: &PostRef,
    cps: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Vec<PostedFile>, String> {
    Ok(per_op_for_post(world, dir, program, post, cps, extra)?)
}

/// [`post_per_op_for_post_with_options`] with the findings of a refusal (#5859).
pub(super) fn per_op_for_post(
    world: &World,
    dir: &Path,
    program: &str,
    post: &PostRef,
    cps: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Vec<PostedFile>, Refusal> {
    let script = |_: &str| Some((Some(super::post_ref_label(post)), cps.to_owned()));
    post_per_op_with(world, (dir, PerOpMode::Write), program, ScriptPost::Explicit(post), extra, script)
}

/// A native job is one directory, not one file for each operation.
pub(super) const NATIVE: &str = "Choose One program to create an Agie Wire EDM job directory";

/// #3012: a by-part pattern folder posts an operation in several sections;
/// one file per operation cannot hold that order. `verify` asks here too (#8606).
pub(super) fn repeated<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let dup = names.into_iter().find(|n| !seen.insert(*n))?;
    Some(format!("{dup}: a by-part pattern folder posts it once per copy - post one program, or set the folder to by tool"))
}

/// The per-op post with each op's script chosen by its effective setup
/// name (`""` for the implicit setup) with its label (a post file's
/// path, for a refusal to name); the machine is always the op's own
/// setup's (#388).
/// The mode controls destination preflight and publication.
fn post_per_op_with(
    world: &World,
    (dir, mode): (&Path, PerOpMode),
    program: &str,
    script_post: ScriptPost<'_>,
    extra: Option<&BTreeMap<String, OptionValue>>,
    script: impl Fn(&str) -> Option<Script>,
) -> Result<Vec<PostedFile>, Refusal> {
    if mode != PerOpMode::Hold && !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()).into());
    }
    // #8435: validate stream inputs before the gate, but build each
    // operation's record stream only after the gate passes so all
    // operations' streams are never held during stock simulation.
    let prepared = prepare_streams(world, true).map_err(|why| Refusal::of_walk(world, why))?;
    let units = prepared.units();
    if let Some(why) = repeated(units.iter().map(|u| u.name.as_str())) {
        return Err(why.into());
    }
    // Each op's setup and script, resolved once - and the lathe door
    // (#1190) before anything else is judged: a turning dialect opens
    // only what a lathe may run.
    let mut resolved = Vec::with_capacity(units.len());
    // #1232: each setup's ops, for the post-serves-kind door below.
    let mut by_setup: Vec<(String, Vec<&str>, Option<String>, String)> = Vec::new();
    for unit in units {
        let name = &unit.name;
        let setup = crate::model::find_by_name(world, name)
            .and_then(|e| crate::model::operation_of(world, &e))
            .and_then(|op| op.setup);
        let effective = crate::setup::effective(world, setup.as_deref()).unwrap_or_default();
        let native = match script_post {
            ScriptPost::Explicit(post) => super::agie::is_native(post),
            ScriptPost::Setup => super::agie::is_native(&super::post_of_setup(world, setup.as_deref())),
            ScriptPost::Anonymous => false,
        };
        if native {
            return Err(NATIVE.into());
        }
        let (label, cps) = script(&effective).ok_or_else(|| format!("{name}: no post resolved for its setup"))?;
        crate::lathe_voice::at_post(world, [name.as_str()], &cps, label.as_deref())?;
        match by_setup.iter_mut().find(|(s, ..)| *s == effective) {
            Some((_, ops, ..)) => ops.push(name.as_str()),
            None => by_setup.push((effective, vec![name.as_str()], label, cps.clone())),
        }
        resolved.push((setup, cps));
    }
    let mut unserved = Vec::new();
    for (setup, ops, label, cps) in &by_setup {
        let machine = crate::setup_mount::machine_of(world, Some(setup.as_str()).filter(|s| !s.is_empty()));
        unserved.extend(super::serves::refusal(world, std::slice::from_ref(setup), ops, &machine, cps, label.as_deref())?);
    }
    drop(by_setup);
    // #1174: the workholding clause reads each op's own script's dialect
    // (keyed by effective setup name, as `script` is); unreadable reads
    // as undeclared - the stricter reading.
    let voice = |declared: Option<&str>| {
        let setup = crate::setup::effective(world, declared).unwrap_or_default();
        script(&setup).map_or(crate::post::dialect::WorkVoice::Undeclared, |(_, c)| {
            crate::post::dialect::work_voice(&c).unwrap_or(crate::post::dialect::WorkVoice::Undeclared)
        })
    };
    let mut report = crate::posting::verification_report_by(world, &voice);
    // PR #5824 review: the opening traverse in each op's own script's order.
    report.add(crate::posting::GateProblemKind::DoNotTouch, crate::operation::avoid::script_avoid_problems(world, &|declared| {
        script(&crate::setup::effective(world, declared).unwrap_or_default()).map(|(_, c)| c)
    }));
    report.add_first(crate::posting::GateProblemKind::PostServes, unserved);
    if !report.problems.is_empty() {
        return Err(Refusal::by_gate("post blocked", &report));
    }
    // #5769: each op's first traverse is judged in the order of the
    // script that writes its file. Build and drop one stream per op.
    let script_text = |setup: Option<&str>| {
        script(&crate::setup::effective(world, setup).unwrap_or_default()).map(|(_, text)| text)
    };
    let mut files = Vec::with_capacity(units.len());
    for (k, (unit, (setup, cps))) in units.iter().zip(resolved).enumerate() {
        let name = &unit.name;
        let records = prepared.build_unit(world, unit, &script_text)?;
        let index = k + 1;
        camcraft_post::watch::enter(camcraft_post::watch::Stage::File { at: index, of: units.len() })?; // #7054
        let setups = [setup.clone().unwrap_or_default()];
        let id = super::document_program_id_for_op(world, index, &setups, Some(name))?;
        let ext = engine::extension_of(&cps).map_err(|e| format!("post engine: {}", e.shown()))?;
        let ext = sanitise(&ext, "nc");
        // #2319: a missing or malformed default machine file refuses by name.
        let mount_machine = crate::machine::of_setup(world, setup.as_deref());
        let mch = posted_machine_for(&mount_machine)
            .map_err(|why| format!("{name}: {why}"))?;
        let post_ref = match script_post {
            ScriptPost::Setup => Some(post_of_setup(world, setup.as_deref())),
            ScriptPost::Explicit(post) => Some(post.clone()),
            ScriptPost::Anonymous => None,
        };
        let options = super::program_options_for_script(
            world,
            &cps,
            post_ref.as_ref(),
            setup.as_deref(),
            extra,
        )?;
        let out = engine::run_program_with(&cps, &mch, &records, &options, &id)
            .map_err(|e| format!("{name}: post engine: {}", e.shown()))?;
        if out.swallowed > 0 {
            return Err(Refusal::by_swallowed(name, &out));
        }
        if !out.warnings.is_empty() {
            return Err(Refusal::by_warnings(name, &out, String::new()));
        }
        let line_pos = viewer_map(&records, &out);
        let bake = super::wcs_rotation_bake::bake_yaw_warnings_for_setups(world, &setups, post_ref.as_ref(), Some(&cps));
        let mismatch = super::post_mismatch_warning(&mount_machine.1, post_ref.as_ref(), &cps);
        let (warnings, warning_kinds) = super::gate_kind::posted_warnings(mismatch, out.notices, bake, crate::chip_pair::warning_texts(world, Some(std::slice::from_ref(name))), crate::seat_check::said(world, &setups), crate::fixture_clearance::warnings_for_setups(world, &setups), crate::tool_body::drill_chuck::texts(world, Some(std::slice::from_ref(name))));
        files.push(PostedFile {
            path: dir.join(format!("{}.{ext}", file_stem(program, index, name))),
            op: name.clone(),
            posted: Posted {
                bundle_files: Vec::new(),
                readback_source: Err("a standalone operation has no whole-program read-back".into()),
                controller_review: None,
                ops: 1,
                lines: out.program.lines().count(),
                program: out.program,
                line_pos,
                blocks: out.blocks,
                not_judged: report.not_judged.clone(),
                warnings,
                warning_kinds,
            },
        });
    }
    let texts: Vec<(&Path, &str)> = files.iter().map(|f| (f.path.as_path(), f.posted.program.as_str())).collect();
    if mode == PerOpMode::Write {
        write_all(&texts)?;
    }
    Ok(files)
}

/// List existing NC files in `dir` that match this per-operation post's
/// `<program>_<nn>_<op>.<ext>` naming and were not written by `files` (#6253).
/// Nothing is removed.
#[must_use]
pub fn leftover_files(dir: &Path, program: &str, files: &[PostedFile]) -> Vec<PathBuf> {
    let exts: Vec<String> = files
        .iter()
        .filter_map(|f| f.path.extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase))
        .collect();
    if exts.is_empty() {
        return Vec::new();
    }
    let written: Vec<String> = files
        .iter()
        .filter_map(|f| f.path.file_name().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();
    let prefix = format!("{}_", sanitise(program, "program"));
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                return None;
            }
            let name = path.file_name()?.to_str()?;
            if written.iter().any(|w| if cfg!(windows) { w.eq_ignore_ascii_case(name) } else { w == name }) {
                return None;
            }
            let ext = path.extension()?.to_str()?;
            if !exts.iter().any(|e| e.eq_ignore_ascii_case(ext)) {
                return None;
            }
            let stem = path.file_stem()?.to_str()?;
            let rest = stem.strip_prefix(&prefix)?;
            let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
            if digits < 2 {
                return None;
            }
            let after_digits = &rest[digits..];
            if !after_digits.starts_with('_') || after_digits.len() <= 1 {
                return None;
            }
            Some(path)
        })
        .collect();
    out.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    out
}
