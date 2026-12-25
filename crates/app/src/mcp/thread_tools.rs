//! The MCP `list_threads` tool (#6374, slice S3): a read-only readout of the
//! modeled internal threads that a STEP import found in a model, each
//! matched to the thread tables, with the state of the scan. It changes
//! nothing. A model whose scan did not run to its end, or that has STEP
//! text and no record, answers "not_checked", never an empty list that
//! reads as "no threads".
//!
//! Provenance: our own read-only tool surface over `modeled_threads`; no
//! vendor material consulted.

use camcraft_geometry::thread_scan::ScanHand;
use camcraft_tools::thread_table::{Fit, ThreadSpec};
use serde_json::{Map, Value, json};

use super::setup_tools::obj;
use super::tools::{Tool, req_str};
use crate::model;
use crate::modeled_threads::{ModeledThread, Read};
use crate::script::{Env, fnum};
use crate::thread_callouts::World;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "list_threads",
    description: "Read-only list of the modeled internal threads that the import of a STEP model found in its B-rep, each matched to the standard thread tables (ISO metric, UNC and UNF). Per thread: id, axis (origin and unit direction), the measured major and minor diameter, pitch, starts, hand, flank angle and full turns, the extent along the axis (bottom, top, depth) and whether it goes through, the two ends, the match (recognized, left_hand, ambiguous or no_standard, with the name or the candidates), a label, a state (ready, not_recognized, left_hand, not_verified, not_replaceable or replaced), the cause, what could not be checked, whether replace_threads takes it (replaceable; when false, not_replaceable_reason says why, for example a fixture, or a record with no thread profile: run detect_threads), and how many facets its thread faces and its end faces hold. \"replaced\" is null, or the thread callout of a thread that replace_threads replaced: the thread, the diameter of its bore (tap_drill_mm) and the operations that cut it (cut_by: empty when no operation cuts the thread, null when that is not known because an operation is not generated or not current; cut_by_unknown then names it). \"checked\" says whether the scan ran to its end: \"complete\", or \"not_checked\" with the reason (an open mesh, a sheet, the face budget, a cancel, or a STEP model with no record, for example a project saved before the scan existed): a model that is not checked is never \"no threads\". \"not_applicable\" is a model with no STEP text. \"ranges_valid\" is false when other facets landed since the scan: the zones stand, the facet ranges are void and no thread is replaceable. The import never changes the facets; a find is a record only. Changes nothing, not an undo step. Refused by name: an unknown model, a name that is not a model.",
    schema: s_list_threads,
    run: list_threads,
}];

fn s_list_threads() -> Value {
    obj(json!({ "model": { "type": "string", "description": "The model to read." } }), &["model"])
}

fn hand_name(h: Option<ScanHand>) -> Value {
    match h {
        Some(ScanHand::Right) => json!("right"),
        Some(ScanHand::Left) => json!("left"),
        None => Value::Null,
    }
}

fn spec_json(spec: &ThreadSpec) -> Value {
    json!({
        "name": camcraft_tools::thread_table::label(spec),
        "major_mm": spec.major_mm,
        "pitch_mm": spec.pitch_mm,
        "hand": if spec.hand.is_right() { "right" } else { "left" },
    })
}

fn fit_json(fit: &Fit) -> Value {
    match fit {
        Fit::Recognized(spec) => json!({ "kind": "recognized", "thread": spec_json(spec) }),
        Fit::LeftHand(spec) => json!({ "kind": "left_hand", "thread": spec_json(spec) }),
        Fit::Ambiguous(names) => json!({ "kind": "ambiguous", "candidates": names.iter().map(|n| n.designation()).collect::<Vec<_>>() }),
        Fit::NoStandard => json!({ "kind": "no_standard" }),
    }
}

fn count(ranges: &[std::ops::Range<usize>]) -> usize {
    ranges.iter().map(|r| r.end.saturating_sub(r.start)).sum()
}

fn thread_json(t: &ModeledThread, ranges_valid: bool, incomplete: Option<&str>, replaced: Option<Value>, fixture: bool) -> Value {
    let f = &t.found;
    let blocker = if replaced.is_some() { None } else { crate::thread_callouts::replace_blocker(t, ranges_valid, incomplete, fixture) };
    let (state, cause) = if replaced.is_some() { ("replaced", String::new()) } else { t.state_cause(ranges_valid, incomplete) };
    json!({
        "id": t.id,
        "solid": f.solid,
        "axis_origin": f.axis_origin,
        "axis_dir": f.axis_dir,
        "major_mm": f.major_mm,
        "minor_mm": f.minor_mm,
        "pitch_mm": f.pitch_mm,
        "starts": f.starts,
        "hand": hand_name(f.hand),
        "flank_deg": f.flank_deg,
        "turns": f.turns,
        "bottom": f.bottom,
        "top": f.top,
        "depth_mm": f.top - f.bottom,
        "through": f.through,
        "ends": f.ends,
        "label": t.label,
        "fit": fit_json(&t.fit),
        "state": state,
        "cause": cause,
        "unverified": f.unverified,
        "replaceable": replaced.is_none() && blocker.is_none(),
        "not_replaceable_reason": blocker,
        "replaced": replaced,
        "thread_facets": count(&f.thread_facets),
        "end_facets": count(&f.end_facets),
    })
}

fn list_threads(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let entity = model::find_by_name(env.session.world(), name).ok_or_else(|| format!("list_threads: no model named {name:?}"))?;
    if !model::is_model(env.session.world(), &entity) {
        return Err(format!("list_threads: {name:?} is not a model"));
    }
    Ok(readout(env.session.world(), name, &crate::modeled_threads::read(env.session.world(), &entity)))
}

/// The readout of one model's threads (shared with `detect_threads`).
pub(super) fn readout(world: &World, name: &str, read: &Read) -> Value {
    match read {
        Read::NotStep => json!({
            "model": name, "checked": "not_applicable", "threads": [],
            "reason": "the model has no STEP text: only a STEP import is scanned for modeled threads",
        }),
        Read::Missing => json!({
            "model": name, "checked": "not_checked", "threads": [],
            "reason": "threads not checked: the model has STEP text and no scan record (a project saved before the scan existed, or an update that did not scan)",
        }),
        Read::Record { record, ranges_valid, replaced } => {
            let (record, ranges_valid) = (record, *ranges_valid);
            let fixture = model::find_by_name(world, name).is_some_and(|e| crate::fixture::def_of(world, &e).is_some());
            let cut_by = if replaced.is_some() { crate::thread_callout_ops::cut_by(world, name) } else { Ok(Default::default()) };
            let callout = |id: u32| {
                // Not known is null, never an empty list.
                let cut_by = cut_by.as_ref().ok().map(|by| by.get(&id).cloned().unwrap_or_default());
                let c = replaced.as_ref()?.callout(id)?;
                Some(json!({ "thread": spec_json(&c.spec), "tap_drill_mm": fnum(c.tap_drill_mm), "cut_by": cut_by }))
            };
            let threads: Vec<Value> =
                record.threads.iter().map(|t| thread_json(t, ranges_valid, record.not_checked(), callout(t.id), fixture)).collect();
            let mut out = json!({
                "model": name,
                "checked": if record.not_checked().is_some() { "not_checked" } else { "complete" },
                "ranges_valid": ranges_valid,
                "assumed_mm": record.assumed_mm,
                "threads": threads,
            });
            if let Err(why) = &cut_by {
                out["cut_by_unknown"] = json!(format!("the operations that cut the threads are not known until the program is generated: {why}"));
            }
            if replaced.is_some() && !ranges_valid {
                out["callouts_stale"] = json!("the replaced threads do not match the facets of the model and the post is held: restore all of them, or import the file again");
            }
            if let (Some(why), Some(map)) = (record.not_checked(), out.as_object_mut()) {
                map.insert("reason".to_owned(), json!(format!("threads not checked: {why}")));
            }
            out
        }
    }
}
