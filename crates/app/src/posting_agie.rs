//! Agie Wire EDM (AgieVision) job dispatch and posting preflight. Provenance: CAMCraft's
//! verified Wire Contour workflow and the local Agie controller job contract.

use std::collections::BTreeMap;
use std::path::Path;

use flecs_ecs::prelude::World;

use super::{Posted, Refusal, missing_setup_problem, mounts};
use crate::post::{cnc, options::OptionValue, PostWarning};
use crate::schema::{PostOptions, PostRef};
use crate::model;

#[path = "posting_agie_group.rs"]
mod group;
#[path = "posting_agie_separation.rs"]
mod separation;

pub use separation::{SeparationGap, SeparationInputs, separation_gap, separation_gap_of, separation_inputs};

pub(crate) use camcraft_post::agie::{AgieJob, AgieSide, MAX_PUNCH_WORKS, Quality};
pub use camcraft_post::agie::valid_name;

/// The registry name of the Agie Wire EDM post, the one place it is spelled (#3537, #4000).
/// Its old names are hidden aliases in [`super::aliases`].
pub const POST: &str = "Agie Wire EDM (AgieVision)";
const MODEL: &str = "AGIECUT CLASSIC 2S";
pub(crate) const PREVIEW_GAP: f64 = 0.005;

/// The work quality that a Wire Contour machine condition requests (#2966).
/// `AGIE_QN2` requests CCB030 (Ra 0.30 µm) for every qualified job.
/// `AGIE_BERCO_RA035` requests CCB035 (Ra 0.35 µm) for one 20 mm polygon punch.
/// `AGIE_COBRA_RA030` and `AGIE_COBRA_RA070` request CCD030 and CCD070 (Ra 0.30
/// and 0.70 µm) with Cobra Cut D 0.25 wire for one 40 mm polygon punch (#2986).
pub(crate) fn quality_of(condition: &str) -> Option<Quality> {
    match condition {
        "AGIE_QN2" => Some(Quality::Ccb030),
        "AGIE_BERCO_RA035" => Some(Quality::Ccb035),
        "AGIE_COBRA_RA030" => Some(Quality::Ccd030),
        "AGIE_COBRA_RA070" => Some(Quality::Ccd070),
        _ => None,
    }
}

/// The machine condition that requests `quality`: the inverse of [`quality_of`].
fn condition_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Ccb030 => "AGIE_QN2",
        Quality::Ccb035 => "AGIE_BERCO_RA035",
        Quality::Ccd030 => "AGIE_COBRA_RA030",
        Quality::Ccd070 => "AGIE_COBRA_RA070",
    }
}

pub fn is_native(post: &PostRef) -> bool {
    matches!(post, PostRef::Named(name) if super::aliases::current_name(name) == POST)
}

/// Every check of the Agie post that needs no controller file: the machine,
/// the job rules and the verification gate. The hold of the Post dialog
/// runs this and writes nothing (#7037).
pub(super) fn gate(world: &World) -> Result<(), String> {
    checked(world, None, None, super::verification_report)?;
    Ok(())
}

/// [`gate`] without the program gate, for `verify`, which has that report
/// (#8606): the stock is not simulated a second time.
pub(super) fn job_rules(world: &World) -> Result<(), String> {
    checked(world, None, None, |_| super::GateReport::default())?;
    Ok(())
}

/// What the checks of [`gate`] decide and the writer uses.
struct Checked {
    report: super::GateReport,
    round: Option<(AgieJob, crate::operation::AgieSketch)>,
    jobs: Vec<AgieJob>,
    quality: Quality,
    separation: f64,
}

/// #8829: the first operation, in program order, whose setup reference names
/// a setup that is gone, in [`missing_setup_problem`]'s words - the same list
/// and the same text the program walk refuses on (#8206). The Agie door's
/// mount and machine refusals ask this before they judge, so a gone-setup
/// job names its cause with the walk's finding instead.
pub(super) fn missing_setup(world: &World) -> Option<String> {
    crate::active_program::active(world)
        .iter()
        .find_map(|(key, e)| missing_setup_problem(world, key, e))
}

/// The checks of [`gate`], with the job-name check when `dest` is known.
fn checked(
    world: &World,
    dest: Option<&Path>,
    extra: Option<&BTreeMap<String, OptionValue>>,
    verified: impl FnOnce(&World) -> super::GateReport,
) -> Result<Checked, Refusal> {
    // #8829: a gone setup names itself, with the walk's finding, before the
    // mount and machine checks judge it: an operation on a gone setup takes
    // the machine of the document, so the issue's job (the machine on one
    // setup, an operation on a gone one) would otherwise be refused by those
    // checks in words that name no cause.
    if let Some(why) = missing_setup(world) {
        return Err(Refusal::of_walk(world, why));
    }
    let mount = mounts::single(world, false)?;
    let Some(machine) = mount.machine.1.as_ref() else {
        return Err(format!("The Agie Wire EDM job requires the {MODEL} machine profile").into());
    };
    if machine.model != MODEL
        || crate::machine::kind(Some(machine)) != crate::machine::Kind::WireEdm
    {
        return Err(format!("The Agie Wire EDM job requires the {MODEL} machine profile").into());
    }
    if let Some(axis) = machine.axes.iter().find(|axis| {
        axis.travel.is_some()
            && (axis.name.eq_ignore_ascii_case("X") || axis.name.eq_ignore_ascii_case("Y"))
    }) {
        return Err(format!(
            "The Agie Wire EDM post cannot verify the declared {} travel against the control's resident rough and trim offsets at the installed work datum",
            axis.name
        ).into());
    }
    if let Some(dest) = dest {
        job_name(dest)?;
    }
    let ops = super::program_ops(world).map_err(|why| Refusal::of_walk(world, why))?;
    if !(1..=MAX_PUNCH_WORKS).contains(&ops.len()) {
        return Err(format!("An Agie Wire EDM job requires one active Wire Contour operation, 2 to {MAX_PUNCH_WORKS} for a group of captured punches, or two for the openings of one die plate").into());
    }
    let operations = ops
        .iter()
        .map(|(name, entity)| {
            model::operation_of(world, entity)
                .map(|op| (name.as_str(), op))
                .ok_or("The Wire Contour operation is unavailable")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let (_, op) = operations
        .first()
        .ok_or("An Agie Wire EDM job requires an active Wire Contour operation")?;
    let setup = op.setup.as_deref();
    if operations
        .iter()
        .any(|(_, other)| other.setup != op.setup || other.tool != op.tool)
    {
        return Err("The works of a group must use the same setup and wire tool".into());
    }
    if crate::setup_post_options::of(world, setup) != PostOptions::default() {
        return Err("Agie Wire EDM jobs require default post options and One program output".into());
    }
    if crate::units::of(world) != crate::units::Unit::Millimeters {
        return Err("Agie Wire EDM jobs require a millimetre document".into());
    }
    let info = super::program_info(world);
    if info.number.is_some() || info.comment.is_some() {
        return Err(
            "The Agie Wire EDM job uses the job directory name; clear the NC program number and comment".into(),
        );
    }
    if operations.len() > 1
        && operations.len() != 2
        && operations.iter().all(|(_, o)| {
            matches!(
                &o.params,
                crate::operation::OpParams::WireContour(w) if w.side == crate::operation::WireSide::Die
            )
        })
    {
        return Err(group::DIE_GROUP_TWO_ONLY.into());
    }

    // Use the ordinary post's current operation order, freshness, warning
    // records, setup laws and verification. The wire centres in the stream
    // are only verification evidence; the writer receives the nominal ring.
    for (op_name, records) in super::op_streams_by(world, false).map_err(|why| Refusal::of_walk(world, why))? {
        for record in records {
            if let cnc::Record::Warn { text, info } = record {
                let reason = format!("Agie Wire EDM post blocked - {op_name}: {text}");
                return Err(Refusal { reason, beside: vec![PostWarning { text, info }], ..Refusal::default() });
            }
        }
    }
    let report = verified(world);
    if !report.problems.is_empty() {
        return Err(Refusal::by_gate("Agie Wire EDM post blocked", &report));
    }
    // One selected DXF circle, racetrack (#2022) or convex tangent loop (#2983)
    // punch, or one die opening of lines and arcs (#3178), posts native arcs. A group reads modeled punches or the openings of one
    // modeled die plate.
    let round = match operations.as_slice() {
        [(op_name, op)] if crate::operation::wire_sketch::selected(&op.src, &op.params) => {
            Some(crate::operation::agie_sketch_job(world, op, op_name)?)
        }
        _ => None,
    };
    let jobs = if round.is_some() { Vec::new() } else { group::jobs(world, &operations)? };
    // The control checked CCB035 on one 20 mm polygon punch only (#2966), and
    // CCD030 and CCD070 on one 40 mm polygon punch only (#2986).
    let qualities = operations
        .iter()
        .map(|(_, op)| crate::operation::agie_quality(world, op))
        .collect::<Result<Vec<_>, _>>()?;
    // The piece registers one quality for all its works (#2984). Name a mixed
    // group in either work order before the single-punch limit of CCB035.
    let mut conditions: Vec<_> = qualities.iter().map(|q| condition_name(*q)).collect();
    conditions.sort_unstable();
    conditions.dedup();
    if conditions.len() > 1 {
        return Err(format!(
            "The works of a group must use the same wire condition. This group mixes {}",
            conditions.join(" and ")
        ).into());
    }
    let quality = match qualities.as_slice() {
        [quality] if round.is_none() => *quality,
        _ if qualities.iter().all(|q| *q == Quality::Ccb030) => Quality::Ccb030,
        [quality, ..] => {
            let height = if *quality == Quality::Ccb035 { 20 } else { 40 };
            return Err(format!(
                "{} is qualified for one closed polygon punch on a {height} mm plate only. Select AGIE_QN2 for a punch group or a DXF arc punch",
                condition_name(*quality)
            ).into());
        }
        [] => return Err("An Agie Wire EDM job requires an active Wire Contour operation".into()),
    };
    let options = super::program_options_for_script(
        world,
        super::builtin_post_text(POST)?,
        Some(&PostRef::Named(POST.into())),
        setup,
        extra,
    )?;
    let separation = options
        .get("separationLengthMm")
        .and_then(|v| v.as_f64())
        .ok_or("The Agie Wire EDM post must declare its separation cut length in millimetres")?;
    Ok(Checked { report, round, jobs, quality, separation })
}

/// The job name of `dest`: 1 to 8 uppercase letters or digits, starting with a letter.
fn job_name(dest: &Path) -> Result<&str, String> {
    dest.file_name().and_then(|x| x.to_str()).filter(|s| valid_name(s))
        .ok_or_else(|| "Choose a new Agie Wire EDM job directory named with 1 to 8 uppercase letters or digits, starting with a letter".to_owned())
}

pub(super) fn post(
    world: &World,
    dest: &Path,
    extra: Option<&BTreeMap<String, OptionValue>>,
) -> Result<Posted, Refusal> {
    let Checked { report, round, jobs, quality, separation } = checked(world, Some(dest), extra, super::verification_report)?;
    let name = job_name(dest)?;
    let (bundle, works) = match &round {
        Some((job, crate::operation::AgieSketch::Punch(shape))) => {
            (camcraft_post::agie::export_round_with_review(job, shape, dest, name, separation)?, 1)
        }
        Some((job, crate::operation::AgieSketch::Die(walls))) => {
            (camcraft_post::agie::export_opening_with_review(job, walls, dest, name, separation)?, 1)
        }
        None => match (quality, jobs.as_slice()) {
            (Quality::Ccb035 | Quality::Ccd030 | Quality::Ccd070, [job]) => (
                camcraft_post::agie::export_punch_with_review(
                    job, quality, dest, name, separation,
                )?,
                1,
            ),
            _ => (
                camcraft_post::agie::export_group_with_review(&jobs, dest, name, separation)?,
                jobs.len(),
            ),
        },
    };
    Ok(Posted {
        bundle_files: bundle.files,
        readback_source: Err("a native multi-file post has no program text to read back".into()),
        controller_review: Some(bundle.controller_review),
        ops: works,
        lines: 0,
        program: String::new(),
        line_pos: Vec::new(),
        blocks: Vec::new(),
        not_judged: report.not_judged,
        warnings: Vec::new(),
        warning_kinds: Vec::new(),
    })
}
