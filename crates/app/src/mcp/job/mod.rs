//! The read side of the MCP tools (#128): the job as JSON, the kind and
//! tool catalogs, and the verifier's findings as data. Nothing here
//! writes the world; every number is read from the seams the app's own
//! views read (the operation order, the file DTOs, the post gate).
//!
//! Provenance: our own views over this repo's document model.

use crate::geometry::Aabb;
use crate::model;
use crate::operation::{self, SrcRef};
use crate::project;
use crate::script::{api, fnum, inventory, Env};
use crate::setup;

use serde_json::{json, Map, Value};

fn aabb(b: &Aabb) -> Value {
    json!({
        "min": [fnum(b.min.x), fnum(b.min.y), fnum(b.min.z)],
        "max": [fnum(b.max.x), fnum(b.max.y), fnum(b.max.z)],
    })
}

fn src_view(src: &SrcRef) -> Value {
    match src {
        SrcRef::Stock => json!("stock"),
        SrcRef::Entity(n) => json!({ "model": n }),
        SrcRef::Selection(items) => json!({ "selection": items.len() }),
    }
}

/// The setup slice of the job: the implicit first setup (`null`) when
/// none is declared, else every declared one, each with its stock and
/// its one WCS (#342) with the word the post writes for it.
fn setups_view(env: &Env) -> Vec<Value> {
    let w = env.session.world();
    let mut declared: Vec<Option<String>> = setup::names(w).into_iter().map(Some).collect();
    if declared.is_empty() {
        declared.push(None);
    }
    declared
        .iter()
        .map(|s| {
            let d = s.as_deref();
            let stock = setup::stock_entity(w, d).and_then(|e| model::stock_def_of(w, &e));
            // #342: one WCS per setup; the word is only its post label.
            let wcs = setup::wcs_entity(w, d).and_then(|e| model::transform_of(w, &e).map(|loc| (e, loc)));
            let wcs = json!({
                "label": setup::wcs_label(w, d),
                "index": crate::setup_offsets::index(w, d),
                "name": setup::wcs_name(w, d),
                // #931: kept as an alias of `name` for older callers.
                "word": setup::wcs_name(w, d),
                "placed": wcs.is_some(),
                "entity": setup::wcs_entity_name(w, d),
                "origin": wcs.as_ref().map(|(_, loc)| vec![fnum(loc.pos.x), fnum(loc.pos.y), fnum(loc.pos.z)]),
                "rotation": wcs.as_ref().map(|(_, loc)| loc.rot.iter().map(|v| fnum(*v)).collect::<Vec<_>>()),
                // #1720: the reversed axes (all false: no flip).
                "flip": super::wcs_flip_tools::flip_view(crate::setup_wcs_flip::of_setup(w, d)),
            });
            json!({
                "name": s,
                "stock": stock.as_ref().map(project::stock_to_json),
                // #8143: the material this setup's operations read: its stock's, else the document's.
                "material_in_force": crate::stock_material::in_force(w, d).map(|m| m.word()),
                "stock_bounds": crate::setup_stock::effective_stock_aabb(w, d).as_ref().map(aabb),
                "stock_source": d.and_then(|n| crate::setup_stock::effective(w, n)).map(|src| src.word()),
                "stock_source_description": d.and_then(|n| crate::setup_stock::describe(w, n)),
                "wcs": wcs,
                // #1233: the setup's own post (null: follows the document's) and what it posts with.
                "post": crate::setup_mount::own_post(w, d).as_ref().map(crate::posting::post_ref_label),
                "posts_with": crate::posting::post_ref_label(&crate::setup_mount::post_of(w, d)), "post_source": crate::post_source::view(w, d),
                // #2374: the post its machine asks for, until the agent takes it.
                "post_offer": super::post_offer_view::offer_view(w, d),
                // #1031: the chuck's or collet's rated maximum rpm.
                "workholding_max_rpm": s.as_deref().and_then(|n| crate::setup_workholding::of(w, Some(n))).map(fnum),
                // #3070: the guided sheet job (allowance always shown).
                "sheet_job": s.as_deref().and_then(|n| crate::sheet_job::of(w, n)).as_ref().map(super::sheet_job_tools::job_view),
                // #3406: the part-in-spindle mode and its table stations.
                "part_in_spindle": s.as_deref().map_or(serde_json::Value::Null, |n| super::part_in_spindle_tools::view(w, Some(n))),
                // #2410: the router options the setup's machine offers (the UI reads the same list).
                "router_options": crate::router_offer::router_options(w, d).iter().map(|o| o.word()).collect::<Vec<_>>(),
                // #1862: what stands for the setup's model - a part, or the
                // virtual reference of its placed DXF profiles (no solid).
                "model_reference": super::sketch_tools::model_reference(env, d),
            })
        })
        .collect()
}

/// One operation with its whole definition: what `edit_operation`
/// patches is `params[<kind key>]`.
fn op_full(env: &Env, key: &str, e: &flecs_ecs::prelude::Entity, status: operation::OpStatus) -> Value {
    let w = env.session.world();
    let op = model::operation_of(w, e);
    let hold = operation::post_hold(w, e);
    let needs_review = crate::commands::turn_places::review_notes(w, e);
    let mut v = json!({
        "name": model::operation_label(w, key, e),
        "key": key,
        "kind": op.as_ref().map(|o| o.params.kind().info().label),
        "setup": op.as_ref().and_then(|o| o.setup.clone()),
        "tool": op.as_ref().map(|o| o.tool.clone()),
        "source": op.as_ref().map(|o| src_view(&o.src)),
        "coolant": op.as_ref().and_then(|o| serde_json::to_value(o.coolant).ok()),
        "spindle_rpm": op.as_ref().and_then(|o| o.spindle_rpm),
        "after": op.as_ref().map(|o| o.after),
        // #6133: out of the program (set_operation_suppressed, the GUI's Suppress).
        "suppressed": op.as_ref().is_some_and(|o| o.suppressed),
        "status": operation::status_word(status, &hold),
        "warnings": hold.warnings, "blocking": hold.blocking,
        "needs_review": needs_review,
        "params": op.as_ref().map(|o| project::params_to_json(&o.params)),
        // #1862: an operation on a DXF profile says what it is checked against.
        "checks_against": op.as_ref().and_then(|o| crate::sketch_model::checked_against(w, o)),
    });
    // #4480: why a failed operation failed; the key is absent otherwise.
    if let Some(f) = api::failure_view(w, e, status) {
        v["failure"] = f;
    }
    // #7051: the cached path's notes (refused entries, uncut flanks), as
    // `generate` answers them; the key is absent when there is none.
    let notes = model::with_toolpath(w, e, |t| (!t.path.notes.is_empty()).then(|| t.path.notes.clone()));
    if let Some(notes) = notes.flatten() {
        v["notes"] = json!(notes);
    }
    crate::posting::planner_fields(w, e, &mut v);
    api::mark_incomplete(w, e, status, &mut v);
    v
}

/// #1162: the document's mounted machine, its whole definition, so an
/// agent reads back what `edit_machine` changed.
fn machine_view(w: &flecs_ecs::prelude::World) -> Value {
    let (path, m) = crate::machine::document_of(w);
    json!({
        "path": (!path.is_empty()).then_some(path),
        "definition": m.as_ref().and_then(|m| super::machine_tools::definition(m).ok()),
    })
}

pub(super) fn get_job(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    // #1944: the short form for a model's context window.
    let summary = super::compact::flag(a, "summary")?;
    let w = env.session.world();
    let models: Vec<Value> = model::model_entities(w)
        .iter()
        .filter(|(_, e)| !model::is_stock(w, e))
        .map(|(n, e)| {
            let mut m = json!({
                "name": n,
                "facets": model::facets_of(w, e).map_or(0, |f| f.len()),
                "bounds": model::entity_world_aabb(w, e).as_ref().map(aabb),
                "fixture": model::is_fixture(w, e),
            });
            // Whether a fixture stands still while a rotary turns the work
            // (set_fixture_fixed); only a fixture says.
            if let Some(def) = crate::fixture::def_of(w, e).filter(|_| model::is_fixture(w, e)) {
                m["fixed"] = json!(def.fixed);
            }
            // #864: only a model imported coarser than promised says so.
            if let Some(chord) = crate::model_fidelity::chord_of(w, e) {
                m["reduced_fidelity"] = crate::mesh_open::facts(w, e, chord);
            }
            // #1339: a mesh a person vouched for says who.
            if let Some(by) = crate::model_vouch::by_of(w, e) {
                m["fidelity_vouched"] = crate::model_vouch::facts(&by);
            }
            // #1054: and one imported under a non-default STEP facet budget.
            if let Some(b) = crate::model_fidelity::budget_of(w, e) {
                m["facet_budget"] = json!(b);
            }
            // #2463: a linked model names its source file and digest.
            if let Some(s) = crate::model_source::of(w, e) {
                m["source"] = json!({ "path": s.path, "sha256": s.sha256 });
            }
            m
        })
        .collect();
    let tools: Vec<Value> = model::named_entities(w)
        .iter()
        .filter_map(|(n, e)| model::tool_of(w, e).map(|t| {
            let mut row = super::tool_number_tools::number_view(env, n);
            row["definition"] = project::tool_to_json(&t);
            row["name"] = json!(n);
            if let Some(o) = row.as_object_mut() {
                o.remove("tool");
            }
            row["holder"] = super::holders::holder_view(w, n);
            row
        }))
        .collect();
    let ops: Vec<Value> = inventory(env).iter().map(|(k, e, s)| crate::op_time::with_json(op_full(env, k, e, *s), w, e)).collect();
    let program_entries: Vec<Value> = crate::program_entry::sequence(w)
        .into_iter()
        .filter_map(|(k, e)| {
            crate::program_entry::entry_of(w, &e).map(|pe| {
                json!({
                    "key": k,
                    "action": pe.action,
                    "setup": pe.setup,
                    "suppressed": pe.suppressed,
                    "order": model::operation_meta_of(w, &e).order,
                })
            })
        })
        .collect();
    let mut job = json!({
        "document": env.session.path().map(|p| p.display().to_string()),
        // #902: the document's unit - display and posted program.
        "units": super::units_tools::word(w),
        "active_setup": setup::active(w),
        "work_material": super::cutting_tools::material_view(env),
        "setups": setups_view(env),
        "models": models,
        "model_groups": super::model_group_tools::groups_view(env),
        // #1862: DXF profiles placed on a setup's stock - not models.
        "profiles": super::sketch_tools::profiles_view(env),
        "tools": tools,
        "operations": ops,
        // #7222: cutting, rapid and tool-change time by operation.
        "program_time": crate::program_time::program(w).to_json(),
        "program_entries": program_entries,
        "machine": machine_view(w),
        "can_undo": env.session.history().can_undo(),
        "can_redo": env.session.history().can_redo(),
    });
    // #3012: pattern folders, only when the document has one (a document
    // without folders reads exactly as before).
    let folders = super::pattern_tools::folders_view(w);
    if !folders.is_empty() {
        job["pattern_folders"] = json!(folders);
    }
    if summary {
        super::compact::summarize_job(&mut job);
    }
    Ok(job)
}

mod op_types;
pub(super) use op_types::{kind_defaults, list_operation_types};

mod finding;

pub(super) use finding::finding;

pub(super) fn verify(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = super::tools::opt_str(a, "name")?;
    let args = name.map(|n| vec![json!(n)]).unwrap_or_default();
    let mut report = api::v_verify(env, args)?;
    // #6374 S4: a note on an operation whose holes hold a modeled thread.
    super::op_thread_notes::annotate(env, &mut report["operations"]);
    let scope: Vec<String> = report["operations"]
        .as_array()
        .map(|ops| ops.iter().filter_map(|o| o["key"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    let mut findings = Vec::new();
    for key in &scope {
        let Some(e) = model::find_by_name(env.session.world(), key) else { continue };
        let label = model::operation_label(env.session.world(), key, &e);
        // #5855: a suppressed operation is not in the program, so its
        // warnings are shown and block no post.
        let absent = crate::active_program::is_suppressed(env.session.world(), &e);
        findings.extend(
            operation::first_traverse_entity_warnings(env.session.world(), &e)
                .iter()
                .map(|w| {
                    let mut f = finding(&label, w);
                    if absent {
                        f["blocks_post"] = json!(false);
                    }
                    f
                }),
        );
    }
    // #3456: a program law's warning (a plasma tip-up, a kerf crossing)
    // names its op but no move; the law decides it holds nothing.
    if let Some(warnings) = report["gate"]["warnings"].as_array() {
        for w in warnings {
            findings.push(json!({ "op": w["op"], "move": null, "kind": w["kind"], "message": w["message"], "blocks_post": false }));
        }
    }
    // The program gate's problems speak of the whole program, not one
    // move: they ride as findings with no move index. #4812: a problem
    // that names its ops lists them in `ops`, and `op` is that op only
    // when it is the one op named - never a guess among several. #5859:
    // `gate_kind` names the clause; none when the two lists disagree.
    if let Some(problems) = report["gate"]["problems"].as_array() {
        let kinds = report["gate"]["problem_kinds"].as_array().filter(|k| k.len() == problems.len());
        for (i, p) in problems.iter().enumerate() {
            let kind = kinds.and_then(|k| k.get(i)).and_then(Value::as_str);
            let named = report["gate"]["problem_ops"][i].as_array().into_iter().flatten();
            let ops: Vec<String> = named.filter_map(|op| op.as_str().map(str::to_owned)).collect();
            findings.push(crate::posting::gate_finding_of(kind, p.as_str().unwrap_or_default(), &ops));
        }
    }
    report["findings"] = Value::Array(findings);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::finding;
    use crate::verify::{FallbackCause, Warning};

    #[test]
    fn part_and_stock_rapids_keep_their_kind_message_and_blocking_state() {
        for (warning, kind, message) in [
            (Warning::RapidInPart { at: 7 }, "rapid_in_part", "tool meets the part on rapid move 7"),
            (Warning::RapidInStock { at: 7 }, "rapid_in_stock", "rapid move 7 travels through stock (below the clearance plane, or at it below the stock top)"),
            // #5681: law (d4), a face mill's plunge into stock.
            (Warning::CenterCutPlunge { at: 7 }, "center_cut_plunge", "move 7: a tool that is not centre-cutting plunges into stock that the cuts before it left standing - use a ramp or helix entry, or a centre-cutting tool"),
        ] {
            let f = finding("op", &warning);
            assert_eq!(f["kind"], kind, "{f}");
            assert_eq!(f["message"], message, "{f}");
            assert_eq!(f["move"], 7, "{f}");
            assert_eq!(f["blocks_post"], true, "{f}");
        }
    }

    /// #3542: the pass-start cause keeps the MCP kind `strategy_fallback`
    /// and stays advisory; only its message names the other cause.
    #[test]
    fn a_pass_start_fallback_keeps_the_strategy_fallback_kind() {
        for cause in [FallbackCause::Adaptive, FallbackCause::PassStart] {
            let f = finding("op", &Warning::StrategyFallback { at: 3, areas: 1, cause });
            assert_eq!(f["kind"], "strategy_fallback", "{f}");
            assert_eq!(f["move"], 3, "{f}");
            assert_eq!(f["blocks_post"], false, "{f}");
        }
    }
}
