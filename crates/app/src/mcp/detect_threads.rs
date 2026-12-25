//! The MCP `detect_threads` tool (#6374, slice S4): scan the STEP text of a
//! model for modeled threads again and land the record, as one undo step.
//! It is the way to a record for a model that has none (a project saved
//! before the scan existed). It changes no facet and replaces nothing.
//! The scan reads the STEP text at the facet budget of the model; the
//! record lands only when the facets of that read are the facets of the
//! model, else the tool refuses by name (a repaired or changed model).
//!
//! Provenance: our own tool surface over the import scan and `modeled_threads`.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, req_str};
use crate::detect_threads_cmd::DetectThreads;
use crate::geometry::import::{self, Format, step_budget};
use crate::model;
use crate::modeled_threads::{self, ThreadRecord};
use crate::script::Env;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "detect_threads",
    description: "Scan the STEP text of a model for modeled internal threads again, and store the result as the record that list_threads and detect_holes read. Use it for a STEP model with no record (a project saved before the scan existed). The scan reads the model's own STEP text at the facet budget of the model. The record lands only when the facets of that read are exactly the facets of the model. It changes no facet and replaces nothing. The answer is the list_threads readout. One undo step; undo puts the earlier record, or none, back. Refused by name: an unknown model, a name that is not a model, a model with no STEP text. Also refused: a STEP text that no longer reads (for example a file with no length unit, which an import took from a units setting). Also refused: a model whose facets differ from its STEP text (it was repaired or changed: import the file again), and a model with replaced threads (restore_threads first).",
    schema: s_detect_threads,
    run: detect_threads,
}];

fn s_detect_threads() -> Value {
    obj(json!({ "model": { "type": "string", "description": "The STEP model to scan." } }), &["model"])
}

/// The record of a new scan of the STEP text of `name`, when it stands on
/// the facets that the model holds.
fn rescan(env: &Env, name: &str) -> Result<Arc<ThreadRecord>, String> {
    let entity = model::find_by_name(env.session.world(), name).ok_or_else(|| format!("detect_threads: no model named {name:?}"))?;
    if !model::is_model(env.session.world(), &entity) {
        return Err(format!("detect_threads: {name:?} is not a model"));
    }
    if modeled_threads::raw(env.session.world(), &entity).is_some_and(|t| t.replaced.is_some()) {
        return Err(format!("detect_threads: {name:?} has replaced modeled threads: put them back with restore_threads before a new scan"));
    }
    let text = crate::step_source::of(env.session.world(), &entity)
        .ok_or_else(|| format!("detect_threads: {name:?} has no STEP text: only a STEP model is scanned for modeled threads"))?;
    let budget = crate::model_fidelity::budget_of(env.session.world(), &entity).unwrap_or(step_budget::DEFAULT);
    let budget = usize::try_from(budget).map_err(|_| "detect_threads: the facet budget of the model does not fit".to_owned())?;
    let graded = import::parse_model_open_in(text.as_bytes(), Format::Step, budget, None)
        .map_err(|e| format!("detect_threads: the STEP text of {name:?} does not read again ({e}); import the file again"))?;
    let now = model::facets_of(env.session.world(), &entity).ok_or_else(|| format!("detect_threads: {name:?} has no facets"))?;
    if graded.mesh.facets[..] != now[..] {
        return Err(format!(
            "detect_threads: the facets of {name:?} differ from its STEP text (the model was repaired or changed, or imported with other settings): a scan of the text would not stand on these facets; import the file again"
        ));
    }
    let scan = graded.threads.ok_or_else(|| format!("detect_threads: the STEP text of {name:?} gave no scan"))?;
    Ok(Arc::new(ThreadRecord::of_scan(&scan)))
}

fn detect_threads(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let record = rescan(env, name)?;
    let cmd = DetectThreads::new(env.session.world(), name, record).map_err(cmd_err)?;
    let (world, history) = env.session.parts();
    cmd.run(history, world);
    let entity = model::find_by_name(env.session.world(), name).ok_or_else(|| format!("detect_threads: no model named {name:?}"))?;
    Ok(super::thread_tools::readout(env.session.world(), name, &modeled_threads::read(env.session.world(), &entity)))
}
