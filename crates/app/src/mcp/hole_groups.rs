//! `detect_holes` (#312, #6131): fill an existing Drill, Bore, or Thread
//! operation's hole list (with optional diameter/type filters), or scan a
//! model into `(diameter, hole_type)` groups and create one Drill, Tap, or
//! Thread operation per group in one undoable step.
//!
//! Provenance: our own MCP surface over `operation::detect_holes_filtered`,
//! `operation::detect_hole_groups`, and `operation::create_hole_group_batch`.

use super::edit::find_op;
use super::pick::req_model;
use super::setup_tools::cmd_err;
use super::tools::opt_str;
use crate::commands::EditOperationParams;
use crate::drilling::{floor_state, Hole, HoleGroup, HoleType};
use crate::geometry::Triangle;
use crate::model;
use crate::operation::{
    self, GroupOverride, HoleFilter, HoleOpKind, OpParams, PlannedHoleOp, SrcRef,
};
use crate::script::{fnum, Env};

use serde_json::{json, Map, Value};

fn opt_pos_f64(a: &Map<String, Value>, k: &str) -> Result<Option<f64>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(n) if n.is_finite() && n > 0.0 => Ok(Some(n)),
            _ => Err(format!("\"{k}\" must be a positive finite number")),
        },
    }
}

/// `floor` (#7032): `through`, `confirmed` (a floor closes the bore) or
/// `unresolved` (a local exit above the part bottom: no floor is seen
/// and no clearance past the wall end is proven).
fn hole_view(tris: &[Triangle], h: &Hole) -> Value {
    json!({
        "xy": [fnum(h.xy.x), fnum(h.xy.y)],
        "diameter": fnum(2.0 * h.radius),
        "radius": fnum(h.radius),
        "entry_z": fnum(h.entry_z),
        "floor_z": fnum(h.floor_z),
        "through": h.through,
        "stepped": h.stepped,
        "floor": floor_state(tris, h).label(),
    })
}

/// Where the centres of `holes` came from (#6594 S2): how many from the
/// model's B-rep cylinder faces, how many from the mesh fit, and why.
fn centre_view(world: &flecs_ecs::prelude::World, setup: Option<&str>, src: &SrcRef, holes: &[Hole]) -> Result<Value, String> {
    let sources = operation::hole_centre_sources(world, setup, src, holes).map_err(|e| e.to_string())?;
    let brep = sources.iter().filter(|s| matches!(s, operation::HoleCentreSource::Brep { .. })).count();
    let mut why: Vec<&str> = sources
        .iter()
        .filter_map(|s| match s {
            operation::HoleCentreSource::MeshFit { why } => Some(why.as_str()),
            operation::HoleCentreSource::Brep { .. } => None,
        })
        .collect();
    why.sort_unstable();
    why.dedup();
    Ok(json!({ "brep_face": brep, "mesh_fit": sources.len() - brep, "mesh_fit_reasons": why }))
}

fn group_view(env: &Env, tris: &[Triangle], idx: usize, g: &HoleGroup) -> Value {
    let suggested = HoleOpKind::default_for(env.session.world(), g);
    json!({
        "index": idx,
        "diameter": fnum(g.diameter),
        "hole_type": g.hole_type.label(),
        "count": g.holes.len(),
        "suggested_operation": suggested.label(),
        "holes": g.holes.iter().map(|h| hole_view(tris, h)).collect::<Vec<_>>(),
    })
}

fn checked_group_index(n: u64, count: usize) -> Result<usize, String> {
    let Ok(i) = usize::try_from(n) else {
        return Err(format!("\"create\" index {n} is out of range (found {count} group(s))"));
    };
    if i >= count {
        return Err(format!("\"create\" index {i} is out of range (found {count} group(s))"));
    }
    Ok(i)
}

fn parse_create_indices(a: &Map<String, Value>, count: usize) -> Result<Option<Vec<usize>>, String> {
    match a.get("create") {
        None | Some(Value::Null) | Some(Value::Bool(false)) => Ok(None),
        Some(Value::Bool(true)) => Ok(Some((0..count).collect())),
        Some(Value::Number(num)) => match num.as_u64() {
            Some(n) => Ok(Some(vec![checked_group_index(n, count)?])),
            None => Err(format!("\"create\" must be true, false, a group index, or an array of indices, got {num}")),
        },
        Some(Value::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let Some(n) = item.as_u64() else {
                    return Err(format!("\"create\" array elements must be group indices, got {item}"));
                };
                let i = checked_group_index(n, count)?;
                if !out.contains(&i) {
                    out.push(i);
                }
            }
            Ok(Some(out))
        }
        Some(v) => Err(format!("\"create\" must be true, false, a group index, or an array of indices, got {v}")),
    }
}

fn parse_override(v: &Value) -> Result<GroupOverride, String> {
    let Some(obj) = v.as_object() else {
        return Err(format!("operation override must be an object, got {v}"));
    };
    let op_kind = match obj.get("kind") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(
            HoleOpKind::from_word(s)
                .ok_or_else(|| format!("unknown hole operation kind '{s}' (use Drill, Tap, or Thread)"))?,
        ),
        Some(other) => return Err(format!("\"kind\" must be a string, got {other}")),
    };
    let tool = opt_str(obj, "tool")?.map(str::to_owned);
    let name = opt_str(obj, "name")?.map(str::to_owned);
    Ok(GroupOverride { op_kind, tool, name })
}

fn override_for(a: &Map<String, Value>, group_idx: usize, pos: usize) -> Result<GroupOverride, String> {
    match a.get("operations") {
        None | Some(Value::Null) => Ok(GroupOverride::default()),
        Some(Value::Array(arr)) => match arr.get(pos) {
            Some(v) if !v.is_null() => parse_override(v),
            _ => Ok(GroupOverride::default()),
        },
        Some(Value::Object(map)) => match map.get(&group_idx.to_string()) {
            Some(v) if !v.is_null() => parse_override(v),
            _ => Ok(GroupOverride::default()),
        },
        Some(other) => Err(format!("\"operations\" must be an array or object keyed by group index, got {other}")),
    }
}

fn detect_for_model(env: &mut Env, a: &Map<String, Value>, model_name: &str) -> Result<Value, String> {
    for k in ["min_diameter", "max_diameter", "hole_type"] {
        if a.get(k).is_some_and(|v| !v.is_null()) {
            return Err(format!("\"{k}\" applies only with \"name\" (existing operation), not \"model\""));
        }
    }
    req_model(env, model_name)?;
    let setup = crate::setup::active(env.session.world());
    let src = SrcRef::Entity(model_name.to_owned());
    let groups = operation::detect_hole_groups(env.session.world(), setup.as_deref(), &src)?;
    // The same facets recognition read, for the floor reading of each hole.
    let tris = operation::source_facets(env.session.world(), setup.as_deref(), &src)?;
    let hole_count: usize = groups.iter().map(|g| g.holes.len()).sum();
    let mut rows: Vec<Value> = groups.iter().enumerate().map(|(i, g)| group_view(env, &tris, i, g)).collect();
    let found: Vec<Hole> = groups.iter().flat_map(|g| g.holes.iter().copied()).collect();
    let centres = centre_view(env.session.world(), setup.as_deref(), &src, &found)?;
    let mut out = json!({
        "model": model_name,
        "frame": "world",
        "hole_count": hole_count,
        "group_count": groups.len(),
        "centre_source": centres,
    });
    // #6374 S4: name the modeled threads. Nothing leaves its group.
    if let Some(entity) = model::find_by_name(env.session.world(), model_name) {
        let named = crate::thread_holes::named(env.session.world(), &entity, setup.as_deref());
        super::hole_thread_view::add(&mut out, &mut rows, &groups, &named);
    }
    out["groups"] = Value::Array(rows);
    let Some(indices) = parse_create_indices(a, groups.len())? else {
        if a.get("operations").is_some_and(|v| !v.is_null()) {
            return Err("\"operations\" goes with \"create\"".into());
        }
        return Ok(out);
    };
    if groups.is_empty() {
        return Err(format!("no holes found on '{model_name}' to create operations for"));
    }
    if indices.is_empty() {
        return Err("\"create\" must select at least one group index".into());
    }
    let mut reserved = Vec::new();
    let mut plans: Vec<(usize, PlannedHoleOp)> = Vec::with_capacity(indices.len());
    for (pos, &gi) in indices.iter().enumerate() {
        let ov = override_for(a, gi, pos)?;
        let plan = operation::plan_hole_group_operation(env.session.world(), &src, &groups[gi], &ov, &mut reserved)?;
        plans.push((gi, plan));
    }
    let only_plans: Vec<PlannedHoleOp> = plans.iter().map(|(_, p)| p.clone()).collect();
    let batch = operation::create_hole_group_batch(env.session.world(), &only_plans)?;
    env.session.execute(batch);
    let created: Vec<Value> = plans
        .iter()
        .map(|(gi, p)| {
            json!({
                "group": gi,
                "operation": p.name,
                "kind": p.op_kind.label(),
                "tool": p.tool,
                "diameter": fnum(p.diameter),
                "hole_type": p.hole_type.label(),
                "holes": p.hole_count,
                "status": "never",
            })
        })
        .collect();
    out["created"] = Value::Array(created);
    Ok(out)
}

fn detect_for_op(env: &mut Env, a: &Map<String, Value>, op_name: &str) -> Result<Value, String> {
    for k in ["create", "operations"] {
        if a.get(k).is_some_and(|v| !v.is_null()) {
            return Err(format!("\"{k}\" applies only with \"model\" (grouped detection), not \"name\""));
        }
    }
    let key = find_op(env, op_name)?;
    let e = model::find_by_name(env.session.world(), &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let op = model::operation_of(env.session.world(), &e).ok_or_else(|| format!("'{key}' is not an operation"))?;
    let hole_type = match opt_str(a, "hole_type")? {
        None => None,
        Some(w) => Some(
            HoleType::from_word(w)
                .ok_or_else(|| format!("unknown hole_type '{w}' (use through, blind, counterbored, or tapped)"))?,
        ),
    };
    let filter = HoleFilter {
        min_diameter: opt_pos_f64(a, "min_diameter")?,
        max_diameter: opt_pos_f64(a, "max_diameter")?,
        hole_type,
    };
    let operation::DetectedHoles { params: next, skipped, undersize, counterbores } =
        operation::detect_holes_filtered(env.session.world(), &key, &op.params, op.setup.as_deref(), &op.src, &filter)?;
    // An external thread lists bosses, which no hole face answers.
    let stored: &[Hole] = match &next {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => holes,
        _ => &[],
    };
    let centres = centre_view(env.session.world(), op.setup.as_deref(), &op.src, stored)?;
    let (holes, radial) = match &next {
        OpParams::Drill { holes, cross, .. } => (holes.len(), cross.len()),
        OpParams::Bore { holes, .. } | OpParams::Thread { holes, .. } => (holes.len(), 0),
        _ => (0, 0),
    };
    let cmd = EditOperationParams::new(env.session.world(), &key, next).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(json!({
        "operation": key,
        "holes": holes,
        "radial_holes": radial,
        "skipped": skipped,
        "undersize": undersize,
        "counterbores": counterbores,
        "centre_source": centres,
        "status": "stale"
    }))
}

/// MCP handler for `detect_holes` (#312, #6131).
pub(super) fn detect_holes(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = opt_str(a, "name")?;
    let model = opt_str(a, "model")?;
    match (name, model) {
        (Some(op_name), None) => detect_for_op(env, a, op_name),
        (None, Some(model_name)) => detect_for_model(env, a, model_name),
        (Some(_), Some(_)) => Err("provide either \"name\" (existing operation) or \"model\" (grouped detection), not both".into()),
        (None, None) => Err("provide \"name\" (existing operation) or \"model\" (grouped detection)".into()),
    }
}

pub(super) fn s_detect_holes() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": { "type": "string", "description": "Existing Drill, Bore, or Thread operation name to fill (key or label)." },
            "min_diameter": { "type": "number", "description": "Optional minimum hole diameter (mm) when filling an existing operation." },
            "max_diameter": { "type": "number", "description": "Optional maximum hole diameter (mm) when filling an existing operation." },
            "hole_type": { "type": "string", "enum": ["through", "blind", "counterbored", "tapped"], "description": "Optional hole type filter when filling an existing operation." },
            "model": { "type": "string", "description": "Model name for grouped hole detection by diameter and hole type (through, blind, counterbored, tapped)." },
            "create": { "description": "With model: true creates one Drill, Tap, or Thread operation for each group; an index or array of indices creates only those groups (one undo step)." },
            "operations": { "description": "Optional per-group overrides {kind, tool, name} (array aligned with create, or object keyed by group index)." }
        },
        "additionalProperties": false
    })
}
