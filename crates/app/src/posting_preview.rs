//! The program gate of the single-file post through an explicit script,
//! shared with the MCP document preview (#2074): one mount, the streams
//! grouped by machine (so the setup-change stops of #1532 fall where that
//! post writes them), and the blocking checks, judged before the engine runs.
//!
//! Provenance: our own design (issues #2074, #388, #1190, #1232, #760,
//! #196); the gate laws are the post's own - no vendor implementation
//! inspected.

use super::{mounts, prepare_streams, serves, verification_report_by, wcs_rotation, wcs_slot, GateProblemKind as K, GateReport, Refusal};
use crate::post::{self, cnc, options::OptionValue};
use crate::schema::PostRef;
use crate::setup_mount::Mount;
use flecs_ecs::prelude::World;
use serde_json::Value;
use std::collections::BTreeMap;

/// What passes the gate: the program's one mount, its joined records,
/// and the setup whose options the script reads (the mount's first).
pub(super) struct Gated {
    pub mount: Mount,
    pub records: Vec<cnc::Record>,
    pub not_judged: Option<String>,
    pub setup: Option<String>,
}

/// The gate of a single-file post through the script `cps` (`label`
/// names a script that is not a shipped one). A program that the gate
/// blocks is an `Err` that starts "post blocked - "; a program over two
/// mounts, or a stream that does not build, is the post's own refusal.
/// `post` and `extra` are the options the post runs with (the mount's
/// post's stored ones when `post` is None): they say whether it indexes
/// a trunnion (the one-file offset clause, [`wcs_slot`]).
pub(super) fn gate(
    world: &World,
    cps: &str,
    label: Option<&str>,
    post: Option<&PostRef>,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Gated, Refusal> {
    // #388: the program's one machine (a program over several refuses).
    let mount = mounts::single(world, false)?;
    // #7054: setups that disagree on the options, before any stream or the sim.
    option_conflicts(world)?;
    // #8435: validate stream inputs ahead of the gate, but defer building
    // the joined record stream until after the gate passes so stock
    // simulation never runs with every operation's records in memory.
    let prepared = prepare_streams(world, false).map_err(|why| Refusal::of_walk(world, why))?;
    // #1190: a turning dialect opens only what a lathe may run.
    crate::lathe_voice::at_post(world, prepared.names(), cps, label)?;
    // #1232: and a post writes only for a machine kind it serves.
    let names: Vec<&str> = prepared.names().collect();
    let unserved = serves::refusal(world, &mount.setups, &names, &mount.machine, cps, label)?;
    // The verification gate (M2.3 D): the same two program-level
    // judgments the Deviate cell shows, made binding. Evidence is
    // computed here and now - never a cached verdict carried in from
    // the viewer (the PostView law: a verdict about an older world
    // must not release this one's metal).
    // #1174: the workholding clause reads the dialect of THIS script.
    let voice = post::dialect::work_voice(cps).map_err(|e| format!("post engine: {}", e.shown()))?;
    let mut report = verification_report_by(world, &|_| voice);
    report.add_first(K::PostServes, unserved);
    // #760: Control mode checks against the explicit script when invoked directly.
    // PR #5824 review: and the opening traverse in THIS script's order.
    let avoid = crate::operation::avoid::script_avoid_problems(world, &|_| Some(cps.to_owned()));
    let rotated = wcs_rotation::explicit_script_problems(world, cps).into_iter().map(|m| (K::RotatedWcs, m));
    for (kind, msg) in rotated.chain(avoid.into_iter().map(|m| (K::DoNotTouch, m))) {
        report.add_once(kind, msg);
    }
    // One file, one register per word (#196): two setups posting the same
    // word from different placements refuse here - per-op files are exempt.
    // An options error is the post's to name; here it reads as not indexed.
    let setup = mount.setups.first().cloned().or_else(|| crate::setup::active(world));
    let indexed = indexes(world, cps, post.unwrap_or(&mount.post), setup.as_deref(), extra);
    report.add(K::SharedOffsetWord, wcs_slot::shared_word_problems(world, indexed));
    if !report.problems.is_empty() {
        return Err(Refusal::by_gate("post blocked", &report));
    }
    camcraft_post::watch::enter(camcraft_post::watch::Stage::Mount { at: 1, of: 1 })?; // #7054
    // #5769: the live first-traverse recheck reads the order of THIS script.
    let records = prepared.build_joined(world, &|_| Some(cps.to_owned()))?;
    Ok(Gated { mount, records, not_judged: report.not_judged, setup })
}

/// Whether the post indexes a trunnion to each setup, so that one work
/// offset serves the turned setups (module header of `wcs_slot`).
pub(super) fn indexes(world: &World, cps: &str, post: &PostRef, setup: Option<&str>, extra: Option<&BTreeMap<String, OptionValue>>) -> bool {
    super::program_options_for_script(world, cps, Some(post), setup, extra)
        .is_ok_and(|o| o.get("trunnionSetups").and_then(Value::as_str) == Some("index"))
}

/// #7054: the setups that disagree on the program-wide post options,
/// refused before a stream is built or the stock is simulated. These are
/// the words of the verification clause (`program_problems`), which reads
/// only the setups' options: the user has to fix them in any case, so the
/// post names them at once, not after the long checks.
pub(super) fn option_conflicts(world: &World) -> Result<(), Refusal> {
    let problems = crate::setup_post_options::program_problems(world);
    if problems.is_empty() {
        return Ok(());
    }
    let mut report = GateReport::default();
    report.add(K::PostOptions, problems);
    Err(Refusal::by_gate("post blocked", &report))
}

/// What a preview of the document stream reads (#2074): the records, the
/// machine and the setup that the single-file post through the same
/// script reads, after the same gate. A program that `post` blocks or
/// refuses gives the same text here, and no program. The setup is the
/// first of the program's one mount - never the active setup when that
/// setup owns no operation. The coverage message reports any part of the
/// program that the stock simulation could not judge.
pub struct ProgramContext {
    pub records: Vec<cnc::Record>,
    pub machine: Value,
    pub setup: Option<String>,
    pub not_judged: Option<String>,
}

/// Read the document stream and its coverage message after the post gate.
pub fn program_context(world: &World, cps: &str, label: Option<&str>) -> Result<ProgramContext, String> {
    Ok(context_or_refused(world, cps, label)?)
}

/// [`program_context`] with the findings of a refusal (#5859).
pub(crate) fn context_or_refused(world: &World, cps: &str, label: Option<&str>) -> Result<ProgramContext, Refusal> {
    mounts::refuse_per_op(world, "one combined stream")?;
    let gated = gate(world, cps, label, None, None)?;
    // #2319: no mounted machine and a bad default file refuses by name.
    Ok(ProgramContext {
        records: gated.records,
        machine: mounts::posted_machine_for(&gated.mount.machine)?,
        setup: gated.setup,
        not_judged: gated.not_judged,
    })
}
