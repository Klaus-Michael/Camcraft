//! In-app posting: the live world to NC text, through the CPS
//! architecture of [`crate::post`].
//!
//! Provenance: our own design; the three-file role split (script,
//! machine, intermediate) per `docs/CNC-INTERMEDIATE.md` and
//! ROADMAP M1.7, specced from Autodesk's published post-processor
//! documentation, behavior only, per the Clean-Room Protocol.
//!
//! The law here is the validation gate: a program is written only
//! when every operation is generated, fresh, and warning-free, AND
//! the program-level verification passes - no gouge in the material
//! sim, no limit violated on the mounted machine (M2.3 D; or nothing
//! is written at all - the Prime Directive's blocking rule). Context
//! resolution mirrors generation exactly - the same `resolve_params`,
//! the same stock box, the tool library's own rank for `T..`/`H..` -
//! so the posted numbers are the machined ones.

use crate::cl::Toolpath as ClPath;
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::model;
use crate::operation::{self, Height, OpStatus, OpParams};
use crate::post::{
    self, cnc, engine,
    options::{self, DeclaredOption, OptionValue},
};
use crate::schema::{EndUnits, Operation, PostOptions, PostRef, ThreadingOutput};
use crate::verify::Warning;
use flecs_ecs::prelude::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[path = "posting_agie.rs"]
pub mod agie;
#[path = "posting_review.rs"]
mod review;
pub(crate) use review::{
    DeclaringRow, declared_setup_problem, is_experimental, missing_setup_problem, planner_fields, profile_source_problem,
    review_problem_of,
};
use review::review_problems;
#[path = "posting_aliases.rs"]
pub mod aliases;

#[path = "posting_waterjet.rs"]
mod waterjet;

#[path = "posting_files.rs"]
mod files;
pub use files::{
    builtin_machine_text, builtin_post_path, builtin_post_text, default_mch_text, shipped_machines, shipped_posts, AssetFile, BUILTINS,
    DEFAULT_MCH_FILE, MACHINES,
};
pub use camcraft_post::data_scan::{scan_folder, FolderScan};
pub use files::{machine_scan, post_scan, rescan, scan_reads};
#[path = "posting_default_machine.rs"]
mod default_mch;
pub use default_mch::{default_limits, default_machine, default_machine_checked, parse_default_machine, KeptMachine};
// #5172: the per-operation spindle speed override.
#[path = "posting_spindle_rpm.rs"]
mod spindle_rpm;
#[path = "posting_belt_range.rs"]
pub mod belt_range;
pub use spindle_rpm::{SYNCED_FEED_REFUSAL, feed_depends_on_spindle, is_g97, posted_rpm, posted_rpm_for, posted_rpm_in, spins_spindle};

/// The registry entries that speak TURNING (M13.5): X as a diameter
/// on one meridian, G18, G99, the face cycles. Everything else in
/// `BUILTINS` is a milling dialect. The picker filters by the mounted
/// machine's kind through [`post_serves`]; a mill-turn lists both.
pub const LATHE_POSTS: &[&str] = &[
    "Fanuc Lathe",
    "Haas Lathe",
    "Tormach PathPilot Lathe",
    "Siemens Sinumerik Lathe",
    "Centroid CNC12 Lathe",
    "Doosan Puma Lathe",
];

/// The registry entries that speak PLASMA (#669): the torch words, no
/// spindle and no Z depth. #671 ships the PathPilot plasma post for the
/// Tormach 1300PL; it serves plasma tables only, and no cutting post
/// serves one (a torch has no spindle for their S/M3).
pub const PLASMA_POSTS: &[&str] = &["Tormach PathPilot Plasma"];

/// The registry entries that speak WIRE EDM (#533): RS-274 motion with
/// the control's own codes from the machine file, and (#617) the Sodick
/// dialect with its manual's words, and (#2700) the G-EDM dialect for
/// G-RBLv3 controllers, and (#4045) the Sodick LN2W dialect, and (#7518) the
/// Brother HS series dialect. They serve
/// wire EDMs only, and no cutting post serves one. The first is the
/// default for a wire EDM.
pub const WIRE_POSTS: &[&str] =
    &["Generic ISO Wire EDM", "Sodick Wire EDM (Mark 21)", agie::POST, "G-EDM Wire EDM", "Sodick Wire EDM (LN2W)", "Brother HS Wire EDM"];

/// The registry entries that speak SINKER EDM (#542): RS-274 motion
/// with the control's own codes from the machine file, each declaring
/// `serves = ["sinker_edm"]`. They serve sinker EDMs only, and no
/// cutting or wire post serves one.
pub const SINKER_POSTS: &[&str] = &["Sinker EDM (ISO)"];

/// The registry entries that speak LASER (#4081): the S word as the beam
/// power, M3 / M4 as beam on. They serve laser cutters only, and no
/// cutting post serves one (its S is an rpm, its M3 a spindle).
pub const LASER_POSTS: &[&str] = &["Grbl 1.1 Laser"];

/// Whether a registry entry can post programs for a machine of this
/// kind: a lathe post serves lathes and mill-turns, a mill post serves
/// mills and mill-turns. The picker's listing law, and since #1232 the
/// post's gate too: every posting path refuses by name a mount whose
/// post does not serve its machine's kind (`posting_serves.rs`).
#[must_use]
pub fn post_serves(name: &str, kind: crate::machine::Kind) -> bool {
    use crate::machine::Kind;
    if name == "Heidenhain Klartext" {
        return kind == Kind::Mill;
    }
    let lathe_post = LATHE_POSTS.contains(&name);
    let plasma_post = PLASMA_POSTS.contains(&name);
    let wire_post = WIRE_POSTS.contains(&name);
    let sinker_post = SINKER_POSTS.contains(&name);
    let laser_post = LASER_POSTS.contains(&name);
    match kind {
        Kind::Mill => !lathe_post && !plasma_post && !wire_post && !sinker_post && !laser_post,
        Kind::Lathe => lathe_post,
        Kind::MillTurn => !plasma_post && !wire_post && !sinker_post && !laser_post,
        // #669: a cutting post would write spindle words a torch has not.
        Kind::Plasma => plasma_post,
        // #533: the wire post serves wire EDMs; #542: the sinker post
        // serves sinker EDMs; no milling or turning dialect speaks to an
        // EDM control, and neither EDM post to the other kind.
        Kind::WireEdm => wire_post,
        Kind::SinkerEdm => sinker_post,
        // No waterjet post ships in this data-model slice.
        Kind::Waterjet => false,
        // #4081: the laser post serves laser cutters; a cutting post would
        // write an rpm where the control reads the beam power.
        Kind::Laser => laser_post,
    }
}

/// The registry's default post for a machine kind: entry 0 (Fanuc
/// mill) for mills and mill-turns, the first lathe post for lathes.
/// A mount does not re-point the document's post by itself - the
/// post choice is its own command - but this is the name a Setup
/// pane or a script offers first for a freshly mounted lathe.
#[must_use]
pub fn default_post_for(kind: crate::machine::Kind) -> PostRef {
    match kind {
        crate::machine::Kind::Lathe => LATHE_POSTS
            .first()
            .map_or(PostRef::Builtin, |n| PostRef::Named((*n).to_owned())),
        // #669/#671: the first plasma post (PathPilot's, for the 1300PL).
        crate::machine::Kind::Plasma => PLASMA_POSTS
            .first()
            .map_or(PostRef::Builtin, |n| PostRef::Named((*n).to_owned())),
        // #533: the generic wire post serves wire EDMs; #542: the
        // generic sinker post serves sinker EDMs.
        crate::machine::Kind::WireEdm => WIRE_POSTS
            .first()
            .map_or(PostRef::Builtin, |n| PostRef::Named((*n).to_owned())),
        crate::machine::Kind::SinkerEdm => SINKER_POSTS
            .first()
            .map_or(PostRef::Builtin, |n| PostRef::Named((*n).to_owned())),
        // #4081: the Grbl laser-mode post serves laser cutters.
        crate::machine::Kind::Laser => LASER_POSTS
            .first()
            .map_or(PostRef::Builtin, |n| PostRef::Named((*n).to_owned())),
        crate::machine::Kind::Mill | crate::machine::Kind::MillTurn | crate::machine::Kind::Waterjet => PostRef::Builtin,
    }
}

/// The registry name a post reference resolves to: the first entry
/// for the bare built-in, the name itself for a named one, nothing
/// for a file of the user's own (whose dialect nobody here can read).
#[must_use]
pub fn post_name(post: &PostRef) -> Option<&str> {
    match post {
        PostRef::Builtin => BUILTINS.first().map(|(n, _)| *n),
        PostRef::Named(n) => Some(n.as_str()),
        PostRef::File(_) => None,
    }
}

#[path = "posting_offer.rs"]
mod offer;
pub use offer::{post_mismatch_warning, post_offer, post_offer_for, OfferWhy, PostOffer};

/// The mount path a built-in library entry records (stage C): the
/// pane's combo and the `LoadMachine::builtin` command say the same
/// string, so "loaded from" never quotes a file that does not exist.
#[must_use]
pub fn builtin_path(name: &str) -> String {
    format!("built-in: {name}")
}

/// The machine this document posts to (M3.3 A): the mounted `.mch`
/// restated in the static post grammar, or the default VMC where the
/// document says no machine. The same fact the limit gate judges, now
/// also shaping the script's `machine` global and the sim's traverse
/// clock - post, gate and timeline cannot disagree about the machine.
#[must_use]
pub fn machine_value(world: &World) -> Value {
    machine_value_for(&crate::machine::of(world))
}

/// The post the program runs: the active setup's (#343 - its own, else
/// the document's `PostRef` singleton). Setup furniture moved through
/// commands or a document load, never ad hoc - the `machine::set` law
/// wearing the post's own clothes.
#[must_use]
pub fn post_of(world: &World) -> PostRef {
    post_of_setup(world, crate::setup::active(world).as_deref())
}

/// The document's post as stored - what every setup that owns no post
/// follows (#343). For `SelectPost`, the save and the document section.
#[must_use]
pub fn document_post_of(world: &World) -> PostRef {
    crate::setup_mount::document_post(world)
}

/// Write the singleton. For the `SelectPost` command and the project
/// reader only.
pub fn post_set(world: &World, next: &PostRef) {
    world.set(next.clone());
}

/// The post options the program posts with (issue #34): the active
/// setup's (#389 - its own, else the document's `PostOptions`
/// singleton, [`crate::setup_post_options::document`]).
#[must_use]
pub fn post_options(world: &World) -> PostOptions {
    crate::setup_post_options::in_force(world)
}

/// Write the options singleton. For `SetPostOptions` and the project
/// reader only.
pub fn post_options_set(world: &World, next: PostOptions) {
    world.set(next);
}

/// The options as the script's `postOptions` object: the words a
/// script compares against (`Threading`: `"G32"` or `"G76"`;
/// `EndUnits`: `"inch"` or `"mm"`, absent when the program's unit is
/// left modal, #596).
#[must_use]
pub fn options_value(o: PostOptions) -> Value {
    let threading = match o.threading {
        ThreadingOutput::G32Passes => "G32",
        ThreadingOutput::G76Cycle => "G76",
    };
    let mut v = serde_json::json!({ "Threading": threading });
    // #616: stated only when on - off, the object a script sees is
    // byte-identical to before (the posts read the per-op PARAMs; this
    // word is for a script that wants the document-wide switch).
    if o.smoothing {
        v["Smoothing"] = serde_json::json!(true);
    }
    // #1386: stated only when on, like Smoothing - off, the object is
    // byte-identical to before and no post explains anything.
    if o.explain {
        v["Explain"] = serde_json::json!(true);
    }
    let end = match o.end_units {
        EndUnits::Leave => None,
        EndUnits::Inch => Some("inch"),
        EndUnits::Millimeters => Some("mm"),
    };
    if let (Some(end), Some(map)) = (end, v.as_object_mut()) {
        map.insert("EndUnits".to_owned(), Value::from(end));
    }
    if o.wcs_rotation == crate::schema::WcsRotationOutput::Control
        && let Some(map) = v.as_object_mut()
    {
        map.insert("WcsRotation".to_owned(), Value::from("control"));
    }
    v
}

/// The document's post for display: built-in name, or the file path
/// as chosen. Never touches disk - a pane may draw this every frame,
/// and it names exactly what `script_source` resolves. One truth,
/// read two ways.
#[must_use]
pub fn post_label(world: &World) -> String {
    post_ref_label(&post_of(world))
}

/// [`post_label`] for any post reference (#343: a setup's own post).
#[must_use]
pub fn post_ref_label(post: &PostRef) -> String {
    match post.clone() {
        PostRef::Builtin => match BUILTINS.first() {
            Some((name, _)) => format!("{name} (built-in)"),
            None => "built-in".to_owned(),
        },
        PostRef::Named(name) => match BUILTINS.iter().find(|(n, _)| *n == name) {
            Some((n, _)) => format!("{n} (built-in)"),
            // Unresolvable at display time: name the stranger. A
            // removed registry entry must show as itself, not as the
            // default it will never post as (script_source refuses).
            None => format!("{name} (built-in, missing)"),
        },
        PostRef::File(path) => path,
    }
}

/// The path of the post script a reference runs: for a shipped built-in or
/// named registry entry, `posting::builtin_post_path` resolves the shipped
/// `assets/posts/<name>.cps` (issue #2292 shows it in the post section
/// beside the name). A user file already names itself through
/// [`post_ref_label`], so it gets no extra row. Nothing for a registry
/// entry that is gone, since `script_source` refuses it anyway.
#[must_use]
pub fn post_path(post: &PostRef) -> Option<String> {
    let shipped = |name: &str| -> Option<String> {
        builtin_post_path(name)
            .map(|p| p.to_string_lossy().to_string())
    };
    match post {
        PostRef::Builtin => BUILTINS.first().and_then(|(name, _)| shipped(name)),
        PostRef::Named(name) => BUILTINS.iter().find(|(n, _)| *n == name).and_then(|_| shipped(name)),
        PostRef::File(_) => None,
    }
}

/// The script source this document posts with: (label, text). A
/// `File` post whose text cannot be read, or a `Named` post missing
/// from the registry, is a refusal naming what is gone - never a
/// silent run with the default instead (a substituted post is exactly
/// the silent wrong answer this whole codebase exists to prevent; the
/// Prime Directive).
pub fn script_source(world: &World) -> Result<(String, String), String> {
    script_of(&post_of(world))
}

/// [`script_source`] for any post reference (#388: a mount's own).
pub fn script_of(post: &PostRef) -> Result<(String, String), String> {
    match post.clone() {
        PostRef::Builtin => {
            let (name, _) = BUILTINS.first().ok_or_else(|| "the built-in post registry is empty".to_owned())?;
            Ok((format!("{name} (built-in)"), builtin_post_text(name)?.to_owned()))
        }
        PostRef::Named(name) => Ok((format!("{name} (built-in)"), builtin_post_text(&name)?.to_owned())),
        PostRef::File(path) => {
            let text = job::snapshot_script(&path).unwrap_or_else(|| crate::session_files::read_post(&path)
                .map_err(|e| format!("post script {path}: {e}")))?;
            Ok((path, text))
        }
    }
}

/// What a successful post says back.
#[derive(Debug)]
pub struct Posted {
    /// The controller files published together for a native multi-file post.
    pub bundle_files: Vec<std::path::PathBuf>,
    /// Required checks on the posted native job before the controller generates its steps.
    pub controller_review: Option<String>,
    pub ops: usize,
    pub lines: usize,
    /// The exact program that was written, also used by the viewer.
    pub program: String,
    /// Whether the writer used a source supported by read-back, or the reason it did not.
    pub(crate) readback_source: Result<(), String>,
    /// One entry per program line: the world position of the move that
    /// line writes, or `None` for header, tool and section lines.
    pub line_pos: Vec<Option<[f64; 3]>>,
    /// Block-by-block trace of this very run (M3.3 stage D): which
    /// toolpath record wrote which program lines, in the engine's own
    /// words. The viewer's trace pane rides the same run that wrote
    /// the file - one source of truth, never a re-post.
    pub blocks: Vec<engine::TraceBlock>,
    /// The material sim's "did not judge this program: <reason>" line
    /// when it refused the program and the generator-time verify
    /// covered every op ([`sim_clause`]'s non-blocking arm). `None`
    /// means the sim judged it. Never written into the NC text - the
    /// program a judged post writes stays byte-identical - but every
    /// surface that reports the post (status line, viewer header,
    /// script result) shows it.
    pub not_judged: Option<String>,
    /// Non-blocking post warnings (for example, posting a built-in post
    /// that differs from the mounted machine's named post, #6132).
    pub warnings: Vec<String>,
    /// #5859: the kind of each warning, in the order of `warnings`.
    pub warning_kinds: Vec<PostWarningKind>,
}

#[path = "posting_sim.rs"]
mod sim_clause_impl;
#[path = "posting_plasma.rs"]
mod plasma_clause_impl;
pub use plasma_clause_impl::{plasma_clause, GateWarning, PlasmaClause, PLASMA_VERDICT};
// #4587: the marking clause (marks before the cuts).
pub use plasma_clause_impl::marks::{mark_clause, phase_of as sheet_phase_of, MarkClause};
#[path = "posting_wire.rs"]
mod wire;
pub use wire::{wire_clause, WireClause, WIRE_VERDICT};
#[path = "posting_per_op.rs"]
mod per_op;
#[path = "posting_write.rs"]
mod write;
#[path = "posting_suppressed.rs"]
mod suppressed;
#[path = "posting_wcs_rotation.rs"]
mod wcs_rotation;
#[path = "posting_wcs_rotation_bake.rs"]
mod wcs_rotation_bake;
#[path = "posting_wcs_slot.rs"]
mod wcs_slot;
pub(crate) use wcs_slot::same_placement;
#[path = "posting_mounts.rs"]
mod mounts;
#[path = "posting_setup_change.rs"]
mod setup_change;
#[path = "posting_split_note.rs"]
mod split_note;
pub use split_note::{posted_files_note, split_kind, SplitKind};
#[path = "posting_pattern.rs"]
pub(crate) mod pattern;
pub(crate) use pattern::copied_members as pattern_copied_members;
#[path = "posting_program.rs"]
mod program;
pub use program::{
    check as check_program_info, document_program_id, document_program_id_for_op, document_program_id_for_setups,
    parse_number as parse_program_number, program_id, program_info, program_info_set,
    klartext_program_comment, posted_program_name, posted_program_names, KLARTEXT_POST, PROGRAM_COMMENT_MAX, PROGRAM_NUMBER_MAX,
};
pub(crate) use program::normalised as normalised_program_info;
#[path = "posting_units.rs"]
mod program_unit;
pub use program_unit::{end_units_words, program_options, unit_word};

/// Declared per-post options read from a [`PostRef`]'s `.cps` source (#258).
pub fn declared_options_for_post(post: &PostRef) -> Result<Vec<DeclaredOption>, String> {
    let (_, cps) = script_of(post)?;
    options::declared_options(&cps).map_err(|e| e.to_string())
}

/// Host [`program_options`] layered with a script's `declaredOptions` defaults,
/// stored overrides for `(setup, post)`, and optional per-run `extra` overrides (#258).
pub fn program_options_for_script(
    world: &World,
    cps: &str,
    post: Option<&PostRef>,
    setup: Option<&str>,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Value, String> {
    let host = match setup {
        Some(s) => {
            let mut v = options_value(crate::setup_post_options::of(world, Some(s)));
            if let Some(map) = v.as_object_mut() {
                map.insert(
                    "Units".to_owned(),
                    Value::from(unit_word(crate::units::of(world))),
                );
            }
            v
        }
        None => program_options(world),
    };
    let schema = options::declared_options(cps).map_err(|e| e.to_string())?;
    let mut overrides = post
        .map(|p| crate::setup_post_options::script_for_post(world, setup, p))
        .unwrap_or_default();
    if let Some(extra) = extra {
        for (k, v) in extra {
            overrides.insert(k.clone(), v.clone());
        }
    }
    crate::rest::ahead::posted(world, cps, options::merge_post_options(&schema, &host, &overrides)?, setup)
}

/// Convert a JSON `{ key: scalar }` map into post script overrides (#258).
pub(crate) fn json_map_to_overrides(val: &Value) -> Result<BTreeMap<String, OptionValue>, String> {
    let map = val
        .as_object()
        .ok_or_else(|| "\"options\" must be an object".to_owned())?;
    let mut out = BTreeMap::new();
    for (k, v) in map {
        if options::RESERVED_KEYS.contains(&k.as_str()) {
            return Err(format!("post option '{k}' is reserved by host settings"));
        }
        let ov: OptionValue = serde_json::from_value(v.clone())
            .map_err(|_| format!("post option '{k}' must be a bool, number, or string"))?;
        if !ov.is_finite() {
            return Err(format!("post option '{k}' must be finite"));
        }
        out.insert(k.clone(), ov);
    }
    Ok(out)
}

/// Resolve a built-in post name or `.cps` file path to its [`PostRef`] and script text (#258, #2190).
pub fn resolve_cps(cps: &str) -> Result<(PostRef, String), String> {
    let cps = aliases::current_name(cps);
    if BUILTINS.iter().any(|(n, _)| *n == cps) {
        return Ok((PostRef::Named(cps.to_owned()), builtin_post_text(cps)?.to_owned()));
    }
    if Path::new(cps)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cps"))
    {
        let text = crate::session_files::read_post(cps)
            .map_err(|e| format!("cannot read post script {cps}: {e}"))?;
        return Ok((PostRef::File(cps.to_owned()), text));
    }
    let names: Vec<&str> = BUILTINS.iter().map(|(n, _)| *n).collect();
    Err(format!(
        "unknown built-in post '{cps}' - names: {}; or give a .cps file path",
        names.join(", ")
    ))
}

/// Resolve a built-in post name or `.cps` file path to its script text (#258).
pub fn resolve_cps_text(cps: &str) -> Result<String, String> {
    resolve_cps(cps).map(|(_, text)| text)
}

#[path = "posting_cli_opts.rs"]
mod cli_opts;
pub use cli_opts::{parse_cli_post_options, split_cli_post_option};
#[path = "posting_serves.rs"]
mod serves; pub(crate) use serves::registry_name as shipped_post;
#[path = "posting_edm.rs"]
mod edm_params;
#[path = "posting_laser.rs"]
mod laser_params;
#[path = "posting_stock_shape.rs"]
mod stock_shape;
#[path = "posting_nose.rs"]
pub mod nose;
#[path = "posting_index_swing.rs"]
pub mod index_swing;
#[path = "posting_swing_standing.rs"]
pub mod swing_standing;
#[path = "posting_swing_chain.rs"]
mod swing_chain;
// #5455: where the swing clauses measure from.
#[path = "posting_swing_pivot.rs"]
pub mod swing_pivot;
#[path = "posting_section_mode.rs"]
mod section_mode;
// #1973: the fixture track reads how the post runs an op's section.
pub(crate) use section_mode::classify as section_mode_of;
pub(crate) use wcs_rotation::{offset_frame, OffsetFrame};
pub use wcs_rotation_bake::bake_yaw_setup_warning;
pub(crate) use wcs_rotation_bake::bake_yaw_warnings_for_setups;
pub use mounts::{
    machine_checks, machine_value_for, machine_value_of, post_mounts, verify_report,
    post_mounts_for_post_with_options, post_mounts_script, post_mounts_script_with_options,
    post_mounts_with_script_options, post_of_setup, PostedMount,
};
#[path = "posting_preview.rs"]
mod preview;
#[path = "posting_streams.rs"]
mod streams;
use streams::prepare as prepare_streams;
pub use preview::{program_context, ProgramContext}; pub(crate) use preview::context_or_refused;
pub use per_op::{
    file_stem, leftover_files, post_per_op, post_per_op_for_post_with_options, post_per_op_script,
    post_per_op_script_with_options, post_per_op_with_script_options, PostedFile, post_hold, post_hold_in, AGIE_NOT_RUN, job,
};
pub use sim_clause_impl::{sim_clause, SimClause, NOT_JUDGED};

// #5859 I2: the kinds of the gate's problems and of a post's warnings, next to the gate's report.
#[path = "posting_gate_kind.rs"] mod gate_kind;
// #5859 I3: a refusal with the findings that made it.
#[path = "posting_refusal.rs"]
pub mod refusal;
pub use refusal::Refusal; #[path = "posting_refusal_json.rs"] mod refusal_json; pub(crate) use refusal_json::{shown_findings, warning_json}; // I4: its JSON.
pub use gate_kind::{gate_finding, GateProblemKind, GateReport, PostWarningKind}; pub(crate) use gate_kind::{gate_finding_of, warning_finding};

/// Post every operation of the document, in tree order, to one NC
/// file. Every refusal names its reason; nothing partial is ever
/// written. Cached generation warnings ride the stream as `WARN`
/// records, so the engine's own warning count is the gate.
///
/// One file holds one post for one machine: the program's own mount
/// (#388 - its setups', not the active one's). A program over several
/// mounts is refused here by name; [`post_mounts`] writes it as one
/// file per mount.
pub fn post_setup(world: &World, out_path: &Path) -> Result<Posted, String> {
    post_setup_with_script_options(world, out_path, None)
}

/// [`post_setup`] with temporary per-run script option overrides (#258).
pub fn post_setup_with_script_options(
    world: &World,
    out_path: &Path,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, String> {
    Ok(refusal::post_setup(world, out_path, extra)?)
}

/// The gate's post at a given script (M3.3 A): the stream and the
/// verification are the document's own; only the translation is
/// parameterized - what a caller holding a script text runs, and
/// what the tests use to exercise the script seam directly.
pub fn post_script(world: &World, out_path: &Path, cps: &str) -> Result<Posted, String> {
    post_script_with_script_options(world, out_path, cps, None)
}

/// [`post_script`] with temporary per-run script option overrides (#258).
pub fn post_script_with_script_options(
    world: &World,
    out_path: &Path,
    cps: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, String> {
    Ok(post_script_as(world, out_path, cps, None, None, extra)?)
}

/// [`post_script`] for a resolved [`PostRef`] with temporary per-run script option overrides (#258, #2190).
pub fn post_script_for_post_with_options(
    world: &World,
    out_path: &Path,
    post: &PostRef,
    cps: &str,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, String> {
    let label = post_ref_label(post);
    Ok(post_script_as(world, out_path, cps, Some(&label), Some(post), extra)?)
}

/// [`post_script`] with the script's label (a post file's path), for
/// the refusal that names a post not serving the machine (#1232).
fn post_script_as(
    world: &World,
    out_path: &Path,
    cps: &str,
    label: Option<&str>,
    post: Option<&PostRef>,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, Refusal> {
    let started = crate::clock::Instant::now();
    if post.is_some_and(agie::is_native) {
        return agie::post(world, out_path, extra);
    }
    let posted = post_script_body_with(world, cps, label, post, extra)
        .and_then(|p| Ok(write_program(out_path, p)?));
    match &posted {
        Ok(p) => tracing::info!(
            file = %crate::logging::file_name(out_path),
            bytes = p.program.len(),
            ops = p.ops,
            lines = p.lines,
            ms = crate::logging::elapsed_ms(started),
            "NC program written"
        ),
        Err(why) => tracing::warn!(file = %crate::logging::file_name(out_path), "NC program not written: {why}"),
    }
    posted
}

/// The whole program gate of [`post_setup`] with nothing written (#1431):
/// the same mount, stream, verification and engine run, the program held
/// in memory. The browser build hands it to a download, which has no path
/// to write to; a program over several mounts is refused by name, as the
/// one-file post refuses it.
pub fn post_setup_unwritten(world: &World) -> Result<Posted, String> {
    Ok(refusal::post_setup_unwritten(world)?)
}

/// Write a gated program to `out_path` atomically (#5852): a failed
/// write leaves the previous file as it was, never a half-written one.
fn write_program(out_path: &Path, posted: Posted) -> Result<Posted, String> {
    write::write_one(out_path, &posted.program)?;
    Ok(posted)
}

fn post_script_body_with(
    world: &World,
    cps: &str,
    label: Option<&str>,
    post: Option<&PostRef>,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, Refusal> {
    // The one mount, its records and the blocking checks (#2074: shared
    // with the MCP document preview, so the two cannot disagree).
    let preview::Gated { mount, records, not_judged, setup: mount_setup } = preview::gate(world, cps, label, post, extra)?;
    let machine = mount.machine;
    let id = document_program_id_for_setups(world, 1, &mount.setups)?;
    let opts = program_options_for_script(world, cps, post, mount_setup.as_deref(), extra)?;
    // #2319: no mounted machine and a bad default file refuses by name.
    let mch = mounts::posted_machine_for(&machine)?;
    // #7820: a swallowed record refuses before a program is returned.
    let out = crate::post_refusal_groups::run_refusing_swallowed("", cps, &mch, &records, &opts, &id)?;
    if !out.warnings.is_empty() {
        let hint = offer::document_rotary_hint(world, post, mount_setup.as_deref(), &out.warnings)
            .unwrap_or_default();
        return Err(Refusal::by_warnings("", &out, hint));
    }
    let ops = records
        .iter()
        .filter(|r| matches!(r, cnc::Record::Section { begin: true }))
        .count();
    let lines = out.program.lines().count();
    let line_pos = viewer_map(&records, &out);
    let bake = wcs_rotation_bake::bake_yaw_warnings_for_setups(world, &mount.setups, post, Some(cps));
    let (warnings, warning_kinds) = gate_kind::posted_warnings(offer::post_mismatch_warning(&machine.1, post, cps), out.notices, bake, crate::chip_pair::warning_texts(world, None), crate::seat_check::said(world, &mount.setups), crate::fixture_clearance::warnings_for_setups(world, &mount.setups), crate::tool_body::drill_chuck::texts(world, None));
    Ok(Posted {
        bundle_files: Vec::new(),
        controller_review: None,
        ops,
        lines,
        program: out.program,
        readback_source: crate::posting_readback::qualify_source(post, cps, &records, &mch),
        line_pos,
        blocks: out.blocks,
        not_judged,
        warnings,
        warning_kinds,
    })
}

/// Program line -> world position: the dump emits one Move record per path move
/// ([`post::dump`]), so the k-th Move record is the k-th global move -
/// the same counter that seats cycles' `first_move` stream-global
/// above. Move coordinates are pre-origin-shift world millimeters (the
/// script applies the origin, M1.7b's law) - the very numbers the
/// viewport draws, so a highlighted line and a highlighted move cannot
/// disagree.
fn viewer_map(records: &[cnc::Record], out: &engine::PostOutput) -> Vec<Option<[f64; 3]>> {
    // A cycle's anchor counts Move records alone (`join_streams`, #5800):
    // a probe's touch, retreat and protected move resolve below by their
    // own records, and are not in this list.
    let moves: Vec<[f64; 3]> = records
        .iter()
        .filter_map(|r| match r {
            cnc::Record::Move(m) => Some([m.x, m.y, m.z]),
            _ => None,
        })
        .collect();
    let mut line_pos = vec![None; out.program.lines().count()];
    for info in &out.line_map {
        let Some(rec) = info.record.filter(|i| *i < records.len()) else {
            continue; // header lines carry no record; a broken map must not panic
        };
        let pos = match &records[rec] {
            cnc::Record::Move(m) => Some([m.x, m.y, m.z]),
            cnc::Record::Touch(t) => Some(t.expect),
            cnc::Record::Retreat(t) => Some(t.expect),
            cnc::Record::Guard(g) => Some(g.to),
            cnc::Record::Cycle(c) => moves.get(c.first_move).copied(),
            _ => None,
        };
        if let Some(slot) = line_pos.get_mut(info.line) {
            *slot = pos;
        }
    }
    line_pos
}

/// The program in posting order: every operation entity, document
/// order, validated the way posting validates - all generated, all
/// fresh, or a refusal naming the op. `stream_records` walks on it;
/// the M2.3 program sim walks on it too, so *what the sim judges is
/// what would post* holds by construction, not by two copies of the
/// law agreeing (stage D makes the agreement load-bearing).
pub fn program_ops(world: &World) -> Result<Vec<(String, Entity)>, String> {
    gated_ops(world, false).map(|(ops, _)| ops)
}

/// Operations by name, in program order.
pub(crate) type OpList = Vec<(String, Entity)>;

/// [`program_ops`] for the stock playback only (#2280): the same order
/// and the same gates, but the walk ends before the first operation
/// with no toolpath, which comes back with every op from it on. The
/// playback shows the program up to there; it never skips that op and
/// cuts the next ones on a stock the skipped op did not cut. The post
/// and the Deviate verdict keep [`program_ops`]: it refuses.
pub(crate) fn program_ops_until_ungenerated(world: &World) -> Result<(OpList, OpList), String> {
    gated_ops(world, true)
}

/// The walk under [`program_ops`]; `stop_at_ungenerated` turns the
/// "no toolpath yet" refusal into the end of the list.
fn gated_ops(world: &World, stop_at_ungenerated: bool) -> Result<(OpList, OpList), String> {
    // THE order law by call (M3.2 A): setup rank, then operation position - the same
    // walk re-machining, the sim and the machine-limit check make.
    // A suppressed op (#110) is not in the program: skipped before the
    // freshness law, so a stale op the user left out never holds the
    // post - and the program sim walks this same list, so what it
    // judges is still exactly what posts. #5855: the membership is the
    // application's one answer (`active_program`), which the script and
    // MCP `verify` read too.
    let program = crate::active_program::membership(world);
    if let Some(why) = program.refusal() {
        return Err(why.into());
    }
    let mut ops: Vec<(String, Entity)> = program.active;

    // Validate early: every operation must be generated and fresh
    // before a single record is built (a half-posted program is the
    // silent wrong answer this file exists to prevent).
    // #2280: the playback ends before the first op with no toolpath -
    // nothing at or after it is cut, so their gates are not read.
    // #4480: a failed op with no cache has no toolpath either.
    let rest = match ops.iter().position(|(_, e)| !crate::model::toolpath_nonempty(world, e)) {
        Some(i) if stop_at_ungenerated => ops.split_off(i),
        _ => Vec::new(),
    };
    // #6645: safety floor - if a setup has a managed "Probe work offset"
    // operation in the document, every active program that posts operations
    // from that setup must include that probe as the setup's first operation
    // (never suppressed, never after a cut).
    for (probe_name, probe_e) in crate::setup::operation_order(world) {
        if !model::operation_meta_of(world, &probe_e).setup_work_offset_probe {
            continue;
        }
        let Some(probe_op) = model::operation_of(world, &probe_e) else {
            continue;
        };
        let setup_name = crate::setup::effective(world, probe_op.setup.as_deref())
            .unwrap_or_default();
        let mut setup_ops = ops.iter().filter(|(_, e)| {
            model::operation_of(world, e).is_some_and(|op| {
                crate::setup::belongs(world, op.setup.as_deref(), &setup_name)
            })
        });
        if let Some((first_name, _)) = setup_ops.next() {
            let probe_present = first_name == &probe_name
                || ops.iter().any(|(n, _)| n == &probe_name);
            if !probe_present {
                return Err(format!(
                    "{probe_name}: setup '{setup_name}' has 'Probe work offset' enabled, so '{probe_name}' cannot be suppressed or omitted before posting"
                ));
            }
            if first_name != &probe_name {
                return Err(format!(
                    "{first_name}: appears before setup '{setup_name}'s work-offset probe '{probe_name}' - move '{probe_name}' first or turn 'Probe work offset' off"
                ));
            }
        }
    }
    for (name, e) in &ops {
        // M10.1 C first: an op whose tool is gone or cannot cut its kind
        // is blocked by name - "regenerate" would be the wrong advice,
        // since generation refuses it too - and a cache generated before
        // the tool went wrong never posts behind the warning.
        if let Some(why) = operation::tool_gate::tool_problem_of(world, e) {
            return Err(format!("{why} - fix the tool before posting"));
        }
        if let Some(why) = review_problem_of(world, name, e) {
            return Err(why);
        }
        // Issue #62 at the post, before freshness (like the tool gate:
        // "regenerate" alone is the wrong advice when generation would
        // refuse too): the post measures every diameter from where the
        // work offset is NOW, so the spindle law is read again against
        // that origin - a moved offset refuses by name, whatever the
        // stamp says.
        if let Some(why) = operation::spindle_law::post_problem(world, name, e) {
            return Err(why);
        }
        // #6645: safety floor - a setup's work-offset probe must set the
        // setup's current work offset (never post a stale G10 P<old>).
        if model::operation_meta_of(world, e).setup_work_offset_probe
            && let Some(op) = model::operation_of(world, e)
            && let OpParams::Probe { set_wcs, .. } = op.params
        {
            let expected = u8::try_from(crate::setup::wcs_slot(world, op.setup.as_deref())).ok();
            if set_wcs != expected {
                return Err(format!(
                    "{name}: probe work offset does not match setup's work offset - update the setup's work offset or recreate 'Probe work offset'"
                ));
            }
        }
        match operation::status_of(world, e) {
            OpStatus::Never => {
                return Err(format!("{name}: no toolpath yet - generate it first"))
            }
            OpStatus::Stale => {
                // #8181: a V2 path under v1 is stale too; its hold line is the advice.
                return Err(review::experimental_problem(world, name, e)
                    .unwrap_or_else(|| format!("{name}: inputs moved since generation - regenerate before posting")))
            }
            // #4480: the old cache of a failed op never posts.
            OpStatus::Failed => {
                let why = operation::failure_of(world, e).map(|f| f.message).unwrap_or_default();
                return Err(format!("{name}: its last generation failed ({why}) - fix the cause and generate it again"));
            }
            OpStatus::Ok => {}
        }
    }
    Ok((ops, rest))
}

/// The program-level verification, made binding (M2.3 D): the two
/// judgments the Deviate cell informs about, read again here as the
/// release gate over exactly the op list `program_ops` just blessed -
/// the shared-gate law, so the verdict and the gate can never disagree
/// about WHICH program they judged. Every line already names its op;
/// a refusal that cannot say where is trivia, not a warning.
///
/// What blocks: a GOUGE (the program cuts below the model's final
/// geometry - the Prime Directive's "never", located); a stated machine
/// limit the program outruns; and a PROBE ask the program's own cuts
/// cannot measure to (M5.3 D): the part is what the program's blades
/// cut together, so the ask is judged on that composition, at the
/// post - the law and the lines in `operation::probe_problems`. What
/// does not: REST material on a program that asked no probe (a
/// roughing program posts with its promise of a later finish op -
/// Deviate shows the shortfall, the gate respects the intent; an
/// authored ask is what turns that promise into a fact), and a sim
/// that cannot run at all (no stock, rotated stock, a revolved path's
/// own frame, a rotary sector, a posed move) WHEN every op carries its
/// generator-time verify verdict - and then it is never silent: the
/// not-judged line rides [`GateReport::not_judged`] to every surface
/// that reports the post. A sim refusal with an op no generator
/// verdict covers blocks (see [`sim_clause`]).
#[must_use]
pub fn verification_gate(world: &World) -> Vec<String> {
    verification_report(world).problems
}

/// [`verification_gate`] with the stock sim's not-judged line beside
/// the problems - what the post, the script API and the status line
/// read, so the visible line and the binding gate are one run.
#[must_use]
pub fn verification_report(world: &World) -> GateReport {
    verification_report_by(world, &crate::setup_workholding::mounted_voices(world))
}

/// [`verification_report`] with the workholding clause (#1174) judged
/// for the post scripts that will actually run: `voice` names the
/// dialect of the script each operation's setup context posts through
/// (an explicit script: the same for every op).
#[must_use]
pub fn verification_report_by(world: &World, voice: &dyn Fn(Option<&str>) -> post::dialect::WorkVoice) -> GateReport {
    use GateProblemKind as K;
    let mut gate = GateReport::default();

    // The fidelity clause (#864), first: an operation judged against a
    // model imported too coarsely to verify is refused by name - the sim
    // below then refuses to judge it too, so no gouge verdict is read off
    // a mesh that cannot carry one.
    gate.add(K::ModelFidelity, crate::model_fidelity::gate_problems(world));
    for (kind, p) in review_problems(world) { gate.add(kind, [p]); }
    gate.add(K::Waterjet, waterjet::problems(world)); gate.add(K::ThreadCallout, crate::thread_callouts::problems(world).into_iter().chain(crate::thread_callout_ops::problems(world))); // #6374

    let mut sim_problems = Vec::new();
    let (sim, sim_ops) = sim_clause_impl::push_sim_clause(world, &mut sim_problems); // #4812: and the ops it names
    gate.add_named(K::StockSim, sim_problems, sim_ops);
    // The plasma clause (#672): the 3D stock sim carves nothing for a
    // torch, so a plasma op's verdict is the 2D through-cut laws, run
    // here - a refusal blocks, and the not-judged line says the sim did
    // not run for it, never a silent skip.
    let plasma = plasma_clause(world);
    gate.add(K::Plasma, plasma.problems);
    // The wire clause (#534): likewise for a wire EDM cut - the 2.5D
    // kerf, threading and slug laws, every finding binding.
    let wire = wire_clause(world);
    gate.add(K::Wire, wire.problems);

    // The suppression clause (#110 review B1): an op generated against
    // a suppressed op's cut refuses by name - the cut it assumed is not
    // in the program.
    gate.add(K::SuppressedCut, suppressed::suppressed_problems(world));
    // The rotated-offset clause (#315): the post carries translation only.
    gate.add(K::RotatedWcs, wcs_rotation::rotated_wcs_problems(world));
    // #1649: a flipped axis is carried by the post (X, Y); what is not
    // carried - a flipped Z, a rotated or unverified case - is refused.
    gate.add(K::WcsFlip, crate::setup_wcs_flip::post_problems(world));
    // The offset-range clause (#931): each setup's offset index against
    // its own post's maximum - never posted at offset 1.
    gate.add(K::OffsetRange, crate::setup_offsets::range_problems(world));
    // #389: the setups' post options must agree on what shapes the whole
    // program (the Output, the thread output and, #1540, the End units) -
    // never posted half one way. Judged program-wide, ahead of #388's
    // per-mount split.
    gate.add(K::PostOptions, crate::setup_post_options::program_problems(world));
    // #1031/#1174: the work spindle over a setup's workholding maximum,
    // by name - judged for the post dialect each op runs through.
    gate.add(K::WorkholdingRpm, crate::setup_workholding::program_problems_by(world, voice));
    // #3070: a sheet job's allowance floor and clamp plane, by name.
    gate.add(K::SheetJob, crate::sheet_job::program_problems(world));
    // #3406 / #4486: a part-in-spindle setup - its collet's rating, a tool
    // with no table station, a station's shared work offset - by name.
    gate.add(K::PartInSpindle, crate::part_in_spindle::program_problems(world));
    // #319: a feed into carried material outside a setup's declared stock is not verified.
    gate.add(K::CarriedStock, crate::operation::carried_problems(world));
    gate.add(K::CopiedStock, crate::setup_stock_copy::program_problems(world)); // #8078: a copy its source outgrew

    // The limit check (M2.3 D), each op against the machine its own
    // setup mounts (#388): one block per machine, the program's order.
    gate.add(K::MachineLimits, mounts::machine_problems(world));
    gate.add(K::FeedRating, crate::operation::feed_rating::problems(world)); // #2598: a Drill or Thread op above its tool's stated feed.
    // #5172: a spindle override on an op whose feed is tied to the tool's rpm; #8143: the posted S and F pair, with or without a machine.
    gate.add(K::SyncedFeed, spindle_rpm::synced_feed_problems(world));
    gate.add(K::ChipLoad, crate::chip_pair::problems(world));
    // #804: before a work-turning A indexes, the retracted tool tip
    // clears what the stock, parts and turning fixtures sweep about it.
    gate.add(K::IndexSwing, index_swing::index_swing_problems(world));
    // #5455: a swing about a WCS origin nobody placed on the pivot: refused.
    gate.add(K::SwingPivot, swing_pivot::not_stated(world));
    // #1107: ... and the work it sweeps clears the face the rotary
    // stands on and the fixed fixtures over its length.
    let standing = swing_standing::standing_problems(world);
    gate.add(K::SwingStanding, standing.problems);

    // The workholding clause (M3.2 B, live-gate law): the same fixture
    // bands and rapid laws generation reports early, re-run HERE against
    // the paths as cached and the steel as it stands now. A vise slid
    // under a programmed tool after generation - or a machine file that
    // just grew a table the paths were never checked against - blocks
    // the post without staling a single stamp (the M2.3 machine-limits
    // precedent: what the room is made of is verified now, never baked
    // into a digest).
    gate.add(K::Fixture, fixture_problems(world));
    // #321: a carried setup's fixtures against the body it is entered
    // with - workholding modelled into material the program carries in.
    gate.add(K::CarriedFixture, crate::fixture_carried::carried_fixture_problems(world));
    gate.add(K::FixtureStack, crate::fixture_stack::stack_problems(world)); // #8329: a fixture modelled over a gap
    // The in-process measurement ask (M5.3 D): a Part op's probe
    // budget is a claim about the FINISHED part, and the finished
    // part is the program's blades composed - so it is judged here,
    // against every blade leg's cached path, not at any single
    // operation's generation (a rough's left floor is a fact about
    // what came after it). The law and lines live in
    // `operation::probe_problems`.
    gate.add(K::Probe, crate::operation::probe_problems(world));
    gate.add(K::DoNotTouch, crate::operation::avoid::live_avoid_problems(world));
    // #3012: each shifted copy of a pattern folder, against the machine
    // travel and the fixtures - the copy-1 clauses above do not see it.
    gate.add(K::PatternCopy, pattern::pattern_problems(world));
    let plasma_line = match (plasma.line, wire.line) {
        (Some(p), Some(w)) => Some(format!("{p}; {w}")),
        (p, w) => p.or(w),
    };
    let not_judged = match (sim.not_judged, plasma_line) {
        (Some(s), Some(p)) => Some(format!("{s}; {p}")),
        (None, Some(p)) => Some(format!("{NOT_JUDGED}: {p}")),
        (s, None) => s,
    };
    // #1107: standing steel the swing clause could not read, named.
    let swing = (!standing.not_judged.is_empty())
        .then(|| format!("{}: {}", swing_standing::SWING_NOT_JUDGED, standing.not_judged.join("; ")));
    let not_judged = match (not_judged, swing) {
        (Some(s), Some(w)) => Some(format!("{s}; {w}")),
        (s, w) => s.or(w),
    };
    let not_judged = [
        pattern::not_judged(world),                       // #3012 the pattern copies
        crate::part_in_spindle::not_judged(world),        // #5722 the part-in-spindle contacts
        crate::fixture_struck::housing_not_judged(world), // #5775 a spindle housing
        crate::operation::feed_rating::not_judged(world), // #2725 a hole op with no tool feed
    ]
    .into_iter()
    .flatten()
    .fold(not_judged, |all, line| Some(all.map_or(line.clone(), |all| format!("{all}; {line}"))));
    gate.warnings = plasma.warnings; // #7148: and a speed outside the belt range; #8143: a chip over the table. Warned, not refused.
    gate.warnings.extend(belt_range::warnings(world).into_iter().chain(crate::chip_pair::warnings(world)).chain(crate::tool_body::drill_chuck::warnings(world)));
    crate::seat_check::judge(world, &mut gate); review::judge_plan(world, &mut gate); // #8305, #8551: these can hold the post
    gate.not_judged = not_judged;
    #[cfg(test)]
    streams::trace::record_gate_finished();
    gate
}

/// The gate's fixture walk: one problem string per live collision,
/// naming the op, the move, and the struck steel.
/// Ops that lost their tool or path mid-session are skipped here -
/// `stream_records` refuses those by name before this ever releases
/// metal; the gate's job is the steel, not the bookkeeping.
fn fixture_problems(world: &World) -> Vec<String> {
    let mut collisions = Vec::new();
    let Ok(mut problems) = walk_fixtures(world, |name, e, op, path, boxes, meshes, hits| {
        let messages = crate::fixture_struck::live_messages(world, (Some(e), op), path, op.setup.as_deref(), boxes, meshes, &hits);
        collisions.extend(messages.into_iter().map(|message| format!("{name}: {message}")));
    }) else {
        return Vec::new();
    };
    problems.extend(collisions);
    problems
}

/// The fixture walk's verdict as data (#181), read by both the gate's
/// strings and the MCP `get_fixture_findings` tool.
#[derive(Debug, Default)]
pub struct FixtureFindings {
    /// `(operation key, warning)` per live collision, in program order.
    pub hits: Vec<(String, Warning)>,
    /// Operations the walk could not judge, by name and reason (#368: a
    /// modelled tool body that no longer fits its tool) - each a problem
    /// in its own right, never read as clear.
    pub unjudged: Vec<String>,
}

/// The fixture walk (#181). `Err` is the program-order refusal (a stale
/// op): no verdict, never "clear".
pub fn fixture_findings(world: &World) -> Result<FixtureFindings, String> {
    let mut hits = Vec::new();
    let unjudged = walk_fixtures(world, |name, _, _, _, _, _, warnings| {
        hits.extend(warnings.into_iter().map(|hit| (name.to_owned(), hit)));
    })?;
    Ok(FixtureFindings { hits, unjudged })
}

fn walk_fixtures(
    world: &World,
    mut record_hits: impl FnMut(&str, &Entity, &Operation, &ClPath, (&[FixtureBox], &[FixtureBox]), &[MeshedFixture], Vec<Warning>),
) -> Result<Vec<String>, String> {
    let mut unjudged = Vec::new();
    let ops = program_ops(world)?;
    let mut mesh_cache: std::collections::HashMap<Option<String>, Vec<MeshedFixture>> = std::collections::HashMap::new();
    for (name, e) in ops {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        let Some(cache) = model::toolpath_of(world, &e) else {
            continue;
        };
        // Split by whether the steel turns with the part (M13.8 (2)):
        // fixed boxes are judged in the machine frame where the op's
        // rotary axis is known, in the path frame otherwise.
        let (turning, fixed) = crate::fixture::workholding_for(world, op.setup.as_deref());
        // #339: the tagged models' meshes, indexed once per setup and
        // shared by every op in it.
        let meshes = mesh_cache
            .entry(crate::setup::effective(world, op.setup.as_deref()))
            .or_insert_with(|| crate::fixture::meshes_for(world, op.setup.as_deref()));
        // The one per-op law, shared with the viewport's struck-fixture
        // view (#339 slice 4) so the two can never disagree. Its `Err`
        // is #368's tool body that no longer fits its tool: unjudged,
        // by name, never read as clear.
        match crate::fixture_struck::op_hits_at(world, Some(&e), &op, &cache.path, &turning, &fixed, meshes) {
            Ok(hits) if !hits.is_empty() => record_hits(&name, &e, &op, &cache.path, (&turning, &fixed), meshes, hits),
            Ok(_) => {}
            Err(why) => unjudged.push(format!("{name}: {why}")),
        }
    }
    for meshes in mesh_cache.values() {
        crate::fixture::log_mesh_refusals(meshes);
    }
    Ok(unjudged)
}

/// The stream we would feed the engine: every operation's records,
/// in document order, validated first. Split from the write so the
/// gate's evidence (WARN records, cycle anchors) is testable without
/// touching the filesystem or the script. Public (M13.5) as the
/// dialect-golden seam: a test posts the document's own stream
/// through one script without the verification gate, which the
/// posting suites lock separately - the golden locks the translation.
pub fn stream_records(world: &World) -> Result<Vec<cnc::Record>, String> {
    mounts::refuse_per_op(world, "one combined stream")?;
    Ok(join_streams(op_streams(world)?))
}

/// Join per-op streams into one program's records, cycle anchors made
/// stream-global - [`stream_records`]' join, and one mount's file's
/// (#388) over its own ops.
pub(crate) fn join_streams(streams: Vec<(String, Vec<cnc::Record>)>) -> Vec<cnc::Record> {
    let mut records: Vec<cnc::Record> = Vec::new();
    let mut moved = 0usize; // cycle AT anchors are stream-global
    for (_name, mut recs) in streams {
        if moved > 0 {
            for r in &mut recs {
                if let cnc::Record::Cycle(c) = r {
                    c.first_move += moved;
                }
            }
        }
        // The emitted Move records, not the path's moves: a
        // control-compensated span (M13.11) writes its programmed
        // contour in place of its centre moves. Move records ALONE
        // (#5800): an anchor is seated by `post::normalize_program_order`,
        // which counts Move records - a probe's touch, retreat and
        // protected move are not among them, and counting them here
        // seated every cycle after a Probe operation that many moves late.
        moved += recs.iter().filter(|r| matches!(r, cnc::Record::Move(_))).count();
        records.extend(recs);
    }
    records
}

/// Each program operation's own records (op entity name, records), in
/// program order, cycle anchors local to the op - the unit one file per
/// operation (#111) posts on its own, and [`stream_records`] joins.
pub fn op_streams(world: &World) -> Result<Vec<(String, Vec<cnc::Record>)>, String> {
    op_streams_by(world, true)
}

/// [`op_streams`], with the setup-change stops (#1532) placed for files
/// grouped as `setup_mount::program_mounts(world, by_post)` groups them:
/// `false` for an explicit script, which posts every post's setups of a
/// machine in one file.
pub(crate) fn op_streams_by(world: &World, by_post: bool) -> Result<Vec<(String, Vec<cnc::Record>)>, String> {
    op_streams_through(world, by_post, &|_| None)
}

/// [`op_streams_by`] for a program that a given script writes: `script`
/// gives that script's text for an operation's declared setup (`None`:
/// the setup's mounted post). #5769: the live first-traverse recheck reads
/// the rotary order of the script that writes the program, not the mount's.
pub(crate) fn op_streams_through(
    world: &World,
    by_post: bool,
    script: &dyn Fn(Option<&str>) -> Option<String>,
) -> Result<Vec<(String, Vec<cnc::Record>)>, String> {
    streams::prepare(world, by_post)?.build_all(world, script)
}

/// The work offset an operation of the `setup` context posts to: the
/// setup's 1-based offset index (#196, #342, #931: its label, else 1)
/// and the setup's one WCS origin as the machine would measure it.
/// `pub` so the document's readers (the machine-limit travel check, M2.3
/// C; the display's judged-axis key, #2774) read program coordinates by
/// exactly this law, not by a second copy of it.
///
/// The stream carries the INDEX; the post writes its own word for it. An
/// index the post cannot express is never read as offset 1 here - the
/// gate refuses it by setup name ([`crate::setup_offsets::range_problems`]).
/// The ENTITY the origin is measured from is the setup's WCS (M3.2 A,
/// #342), whatever offset it is labelled.
pub fn wcs_context(world: &World, setup: Option<&str>) -> (u32, [f64; 3]) {
    let index = crate::setup_offsets::index(world, setup);
    let origin = crate::setup::wcs_entity(world, setup)
        .and_then(|e| model::transform_of(world, &e))
        .map_or([0.0; 3], |t| [t.pos.x, t.pos.y, t.pos.z]);
    (index, origin)
}

/// The setup's part turn (#326) for the stream: the rotation row by row,
/// then the translation, document frame to setup frame. `None` as
/// modelled, so an unturned setup's stream is unchanged.
pub(crate) fn part_turn(world: &World, setup: Option<&str>) -> Option<[f64; 12]> {
    use crate::geometry::{Point3, quat_rotate_point};
    let a = crate::setup_align::alignment(world, setup)?;
    let (x, y, z) = (
        quat_rotate_point(a.rot, Point3::new(1.0, 0.0, 0.0)),
        quat_rotate_point(a.rot, Point3::new(0.0, 1.0, 0.0)),
        quat_rotate_point(a.rot, Point3::new(0.0, 0.0, 1.0)),
    );
    Some([x.x, y.x, z.x, x.y, y.y, z.y, x.z, y.z, z.z, a.pos.x, a.pos.y, a.pos.z])
}

/// #760: signed Z-axis rotation in degrees (`yaw_deg`) for a setup's
/// WCS when WCS `+Z` stays aligned with machine `+Z` and `|yaw| > 1e-9`
/// rad; `None` when square, tilted, or non-finite.
#[must_use]
pub(crate) fn wcs_yaw(world: &World, setup: Option<&str>) -> Option<f64> {
    let loc = crate::setup::wcs_entity(world, setup).and_then(|e| model::transform_of(world, &e))?;
    match offset_frame(&loc) {
        OffsetFrame::Yaw { yaw_deg, .. } => Some(yaw_deg),
        _ => None,
    }
}

/// Every height a parameter set references (the same walk
/// `resolve_params` makes, but of the references themselves).
pub trait HeightRefs {
    fn heights(&self) -> Vec<&Height>;
}

impl HeightRefs for OpParams {
    fn heights(&self) -> Vec<&Height> {
        match self {
            OpParams::Probe { clearance_z, .. } => vec![clearance_z],
            OpParams::PlasmaProfile(p) => vec![&p.clearance_z, &p.top_z, &p.bottom_z],
            OpParams::WaterjetProfile(p) => vec![&p.clearance_z, &p.top_z, &p.bottom_z],
            OpParams::LaserProfile(p) => vec![&p.clearance_z, &p.top_z, &p.bottom_z],
            OpParams::CenterPunch(p) => vec![&p.clearance_z, &p.top_z],
            OpParams::WireContour(p) => vec![&p.top_z, &p.bottom_z],
            OpParams::SinkerBurn(p) | OpParams::SinkerSideBurn(crate::operation::SinkerSideBurnOp { burn: p, .. }) => vec![&p.clearance_z, &p.top_z, &p.floor_z],
            OpParams::SlotUndercut(p) => {
                let mut v = vec![&p.clearance_z, &p.top_z, &p.bottom_z];
                v.extend(p.retract_z.as_ref());
                v
            }
            OpParams::Face {
                clearance_z,
                cut_z,
                top_z,
                ..
            } => {
                let mut v = vec![clearance_z, cut_z];
                v.extend(top_z.iter());
                v
            }
            OpParams::Contour {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            } => vec![clearance_z, retract_z, top_z, bottom_z],
            OpParams::Pocket {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The twins reference the pocket's four heights (M2.4 A).
            | OpParams::Adaptive2D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Offset2D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Slot {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::TrochoidalSlot {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Trace {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The engrave twin states trace's four verbatim, and the
            // circular ladder is the pocket family's shape - vault or
            // flat floors, both read top and bottom (M2.4 B).
            | OpParams::Engrave {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::VCarve {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Circular {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Pocket3D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Finish3D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The 5-axis twins carry the finish's height shape one for
            // one (M5.1 stage C) - the optional hop included.
            | OpParams::Contour5D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Parallel5D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // ...and the swarf family's (M5.1 stage D).
            | OpParams::Swarf {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::AdvancedSwarf {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The rotary twins' shape is the same four world planes;
            // the generator reads them into axial stations itself
            // (M5.1 stage E), so the post sees the finish's law.
            | OpParams::RotaryContour {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::RotaryParallel {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The stamped ladder's heights are the pocket family's
            // four, hop included (M5.1 stage E3), and flow states
            // the same four (M5.1 I).
            | OpParams::MultiAxisRough {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Flow5D {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            // The drive-curve contour states the same four (M5.1 J).
            | OpParams::MultiAxisContour {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            } => {
                let mut v = vec![clearance_z, top_z, bottom_z];
                v.extend(retract_z.iter());
                v
            }
            // The flow band's two radii (#2826): the same walk, minus
            // the window the picks replaced.
            OpParams::RotaryFlow {
                clearance_z,
                retract_z,
                ..
            }
            // #6462: the guided passes' same two radii.
            | OpParams::RotaryGuided {
                clearance_z,
                retract_z,
                ..
            } => {
                let mut v = vec![clearance_z];
                v.extend(retract_z.iter());
                v
            }
            // The chamfer ride resolves three: its floor is DERIVED
            // from width and angle, so there is no bottom plane to
            // reference - the top plane is the only height the ride
            // reads (M2.4 B, variant docs).
            OpParams::Chamfer2D {
                clearance_z,
                retract_z,
                top_z,
                ..
            } => {
                let mut v = vec![clearance_z, top_z];
                v.extend(retract_z.iter());
                v
            }
            // The deburr ride resolves three too, the finish's shape
            // without the hop: the kernel returns to clearance
            // between runs itself, and the window's two planes clip
            // the loci (M2.5 E B).
            OpParams::Deburr {
                clearance_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::MultiAxisDeburr {
                clearance_z,
                top_z,
                bottom_z,
                ..
            } => vec![clearance_z, top_z, bottom_z],
            // The wrap ladder's three - no hop plane exists to ask
            // about; the kernel's rapids ride the skin, not a height
            // (M5.1 stage E2).
            OpParams::RotaryOffset {
                clearance_z,
                top_z,
                bottom_z,
                ..
            }
            // The facing ladder states the same three: the station
            // rapids ride the profile, not a hop height (M5.2 A) -
            // and so do the profile rungs, whose rapids clear the
            // ride's reach (M5.2 B).
            | OpParams::Facing { clearance_z, top_z, bottom_z, .. }
            | OpParams::ProfileRough { clearance_z, top_z, bottom_z, .. }
            | OpParams::ProfileFinish { clearance_z, top_z, bottom_z, .. }
            // The blade kinds carry the same three heights - the
            // parting plane is one of them, spelled `bottom_z`
            // (M5.2 C).
            | OpParams::GrooveRough { clearance_z, top_z, bottom_z, .. }
            | OpParams::GrooveFinish { clearance_z, top_z, bottom_z, .. }
            // Threading carries the same three - the rapids plane
            // and the window of turns (M5.2 D) - and so do the
            // contour rides: the plane and the face's two stations
            // (M5.2 E).
            | OpParams::Part { clearance_z, top_z, bottom_z, .. }
            | OpParams::Threading { clearance_z, top_z, bottom_z, .. }
            | OpParams::Chamfering { clearance_z, top_z, bottom_z, .. }
            | OpParams::TaperTurning { clearance_z, top_z, bottom_z, .. }
            | OpParams::MultiPassTurning { clearance_z, top_z, bottom_z, .. }
            // The crown gauge rides the same trio (M5.2 E2), and so
            // does the boring bar (M5.2 F).
            | OpParams::FormTurning { clearance_z, top_z, bottom_z, .. }
            | OpParams::BoringTurning { clearance_z, top_z, bottom_z, .. } =>
                vec![clearance_z, top_z, bottom_z],
            // Bore and Thread reference the drill's four (M2.4 C) -
            // the same optional-floor, optional-hop shape.
            OpParams::Drill {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Bore {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            }
            | OpParams::Thread {
                clearance_z,
                retract_z,
                top_z,
                bottom_z,
                ..
            } => {
                let mut v = vec![clearance_z, top_z];
                v.extend(retract_z.iter());
                v.extend(bottom_z.iter());
                v
            }
        }
    }
}
