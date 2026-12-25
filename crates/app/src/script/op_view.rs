//! One operation as the scripts and MCP see it: the tree row, its
//! status word and its failure (#4480, #5172). Moved out of `api.rs`;
//! callers keep `api::op_view`. Provenance: our own JSON views.

use super::{inventory, Env};
use crate::model;
use crate::operation::OpStatus;
use flecs_ecs::prelude::Entity;
use serde_json::{json, Value};

/// Every operation of the document, in program order.
pub(crate) fn ops_view(env: &Env) -> Value {
    Value::Array(
        inventory(env)
            .iter()
            .map(|(n, e, _)| op_view(env, n, e, false))
            .collect(),
    )
}

/// One operation as the script sees it: the tree row with its warning
/// counts, plus the warnings themselves when the caller is asking for a
/// verdict. #6123: a current path with a blocking warning is "unsafe".
pub(crate) fn op_view(env: &Env, name: &str, entity: &Entity, warnings: bool) -> Value {
    let op = model::operation_of(env.session.world(), entity);
    let status = crate::operation::status_of(env.session.world(), entity);
    let hold = crate::operation::post_hold(env.session.world(), entity);
    let mut row = json!({
        "name": model::operation_label(env.session.world(), name, entity),
        "key": name,
        "kind": op.as_ref().map(|o| o.params.kind().info().label).unwrap_or("?"),
        "setup": op.as_ref().and_then(|o| o.setup.clone()),
        "status": crate::operation::status_word(status, &hold),
        "warning_count": hold.warnings,
        "blocking": hold.blocking,
    });
    if let Some(rpm) = op.as_ref().and_then(|o| o.spindle_rpm) {
        row["spindle_rpm"] = json!(rpm);
    }
    let tp = model::toolpath_of(env.session.world(), entity);
    if warnings {
        // #6716: the report's warnings row is the operation pane's fold -
        // one named line per group of the same kind (the spot and the
        // cause where the law read them), the group's size spelled after
        // it - not one bare line per convicted move.
        let warns: Vec<String> = crate::warned_moves::fold_warnings_located(&crate::operation::first_traverse_entity_warnings(env.session.world(), entity))
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        row["warnings"] = json!(warns);
        let review = crate::commands::turn_places::review_notes(env.session.world(), entity);
        if !review.is_empty() {
            row["needs_review"] = json!(review);
        }
    }
    if let Some(notes) = tp.filter(|t| !t.path.notes.is_empty()).map(|t| t.path.notes) {
        row["notes"] = json!(notes);
    }
    crate::posting::planner_fields(env.session.world(), entity, &mut row);
    if let Some(f) = failure_view(env.session.world(), entity, status) {
        row["failure"] = f;
    }
    mark_incomplete(env.session.world(), entity, status, &mut row);
    row
}

/// #4480: why a failed operation failed (`message`, and the spot `at` or
/// null), for every operation row of MCP and the scripts; `None` unless
/// the status is Failed, so the key is absent otherwise.
pub(crate) fn failure_view(world: &flecs_ecs::prelude::World, entity: &Entity, status: OpStatus) -> Option<Value> {
    if status != OpStatus::Failed {
        return None;
    }
    crate::operation::failure_of(world, entity).map(|f| json!({ "message": f.message, "at": f.at }))
}

/// A current path reports its skipped edge count (#5942) and its
/// lost-coverage notes in `lost_coverage` (#7072). Either one changes `ok`
/// to `incomplete`. A post refusal keeps its own status word (#6123). Each
/// other row stays as it is (both keys absent).
pub(crate) fn mark_incomplete(world: &flecs_ecs::prelude::World, entity: &Entity, status: OpStatus, row: &mut Value) {
    if status != OpStatus::Ok {
        return;
    }
    let skipped = crate::operation::skipped_of(world, entity);
    let lost = crate::operation::lost_of(world, entity);
    if skipped > 0 {
        row["skipped"] = json!(skipped);
    }
    if !lost.is_empty() {
        row["lost_coverage"] = json!(lost);
    }
    if (skipped > 0 || !lost.is_empty()) && row["status"].as_str() == Some("ok") {
        row["status"] = json!("incomplete");
    }
}
