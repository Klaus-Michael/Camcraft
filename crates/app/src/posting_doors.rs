//! #8606: the refusals that only a post makes, for `verify`. The gate judges
//! the program; which file holds which setup, and the script that writes it,
//! are known at the post. So `verify` passed a program that the document's
//! own post then refused.
//!
//! The files are grouped as [`super::post_mounts_with`] and the
//! per-operation post group them, and each check is the one that they call.
//! A post that a caller names is not judged here: `verify` has none.
//! Provenance: our own post laws (#196, #1190, #1232).

use flecs_ecs::prelude::World;
use serde_json::Value;

use super::{machine_problems, member, posted_machine_for, program_mounts};
use crate::machine::Machine;
use crate::posting::{
    GateProblemKind as K, GateReport, agie, per_op, prepare_streams, program, program_info, program_options_for_script, program_ops, script_of, serves, setup_change, verification_report,
    wcs_slot,
};

/// The post of a native job cannot hold several files.
pub(super) const AGIE_ONE_MOUNT: &str = "An Agie Wire EDM job requires a single mount and setup";

/// The program gate with what the document's own post refuses beyond it.
#[must_use]
pub fn verify_report(world: &World) -> GateReport {
    let mut gate = verification_report(world);
    for (kind, why) in problems(world) {
        gate.add_once(kind, why);
    }
    gate
}

fn problems(world: &World) -> Vec<(K, String)> {
    let split = crate::setup_post_options::in_force(world).per_op;
    let mut mounts = setup_change::split(world, program_mounts(world, true));
    if mounts.iter().any(|m| agie::is_native(&m.post)) {
        let why = match mounts.len() {
            _ if split => Some(per_op::NATIVE.to_owned()),
            // The walk of the program refuses before the rules of the job do,
            // and `verify` has said that.
            1 => program_ops(world).ok().and_then(|_| agie::job_rules(world).err()),
            _ => Some(AGIE_ONE_MOUNT.to_owned()),
        };
        return why.map(|w| (K::ProgramPlan, w)).into_iter().collect();
    }
    let mut out = Vec::new();
    if split {
        if let Ok(plan) = prepare_streams(world, true) {
            out.extend(per_op::repeated(plan.units().iter().map(|u| u.name.as_str())).map(|w| (K::ProgramPlan, w)));
            out.extend(past_the_last_number(world, 1..=plan.units().len()));
        }
        // One file for each operation: a setup is judged alone, and shares no offset.
        mounts = mounts
            .into_iter()
            .flat_map(|m| m.setups.clone().into_iter().map(move |s| crate::setup_mount::Mount { setups: vec![s], ..m.clone() }))
            .collect();
    } else if mounts.len() > 1 {
        out.extend(past_the_last_number(world, mounts.iter().enumerate().map(|(k, m)| program::mount_program_index(Some(&m.post), k + 1))));
    }
    let ops = crate::active_program::active(world);
    let one = mounts.len() == 1;
    for m in &mounts {
        let (label, cps) = match script_of(&m.post) {
            Ok(script) => script,
            Err(why) => {
                out.push((K::ProgramPlan, why));
                continue;
            }
        };
        // A script that does not load is an error of the file, not of the machine kind.
        if let Err(e) = crate::post::dialect::work_voice(&cps) {
            out.push((K::ProgramPlan, format!("post engine: {}", e.shown())));
            continue;
        }
        let own: Vec<&str> = ops.iter().filter(|(_, e)| member(world, e, &m.setups)).map(|(n, _)| n.as_str()).collect();
        if let Err(why) = crate::lathe_voice::at_post(world, own.iter().copied(), &cps, Some(&label)) {
            out.push((K::PostServes, why));
            continue;
        }
        match serves::refusal(world, &m.setups, &own, &m.machine, &cps, Some(&label)) {
            Ok(why) => out.extend(why.map(|w| (K::PostServes, w))),
            Err(why) => out.push((K::ProgramPlan, why)),
        }
        // A stored option that the script no longer declares. #8766: the
        // options of the script are read once per mount; the trunnion
        // index check below reads the same options, and the script is
        // parsed once for both.
        let setup = m.setups.first().map(String::as_str);
        let options = program_options_for_script(world, &cps, Some(&m.post), setup, None);
        if let Err(why) = &options {
            out.push((K::ProgramPlan, why.clone()));
        }
        // The default machine file of a mount that names no machine: one
        // cause, one finding (#8766). The gate's machine clause names an
        // unreadable file when it judges the mount's ops (#2321), and the
        // post refuses by the file's name at the post (#2319); this door
        // words it only where the gate is silent.
        if let Some(why) = default_machine_finding(world, &m.machine) {
            out.push((K::ProgramPlan, why));
        }
        // Over several files a post does not read the option (`post_each`).
        let indexed = one && options.as_ref().is_ok_and(|o| o.get("trunnionSetups").and_then(Value::as_str) == Some("index"));
        out.extend(wcs_slot::shared_word_problems_in(world, Some(&m.setups), indexed).into_iter().map(|w| (K::SharedOffsetWord, w)));
    }
    out
}

/// The first file of a split post whose program number is past the last one.
fn past_the_last_number(world: &World, indexes: impl IntoIterator<Item = usize>) -> Option<(K, String)> {
    let info = program_info(world);
    indexes.into_iter().find_map(|i| program::program_id(&info, i).err()).map(|why| (K::ProgramPlan, why))
}

/// The default machine finding for a mount that names no machine (#8766):
/// the post's refusal by the file's name (#2319), or `None` where the
/// gate's machine clause already words the same cause (#2321), so that
/// `verify` says one cause once.
fn default_machine_finding(world: &World, machine: &(String, Option<Machine>)) -> Option<String> {
    posted_machine_for(machine).err().filter(|why| {
        let raw = why.strip_prefix("post blocked - ").unwrap_or(why.as_str());
        !machine_problems(world).iter().any(|p| p.ends_with(raw))
    })
}
