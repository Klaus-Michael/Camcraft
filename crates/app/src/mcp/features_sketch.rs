//! DXF chain and layer rows for `list_features`, including drawn endpoints (#4717).
//! Provenance: existing sketch sampling and world-pose views, split from `features.rs`.

use super::{bounds, feature_id, limit_of, pt, wanted_kinds, world_pt};
use crate::operation::{FeatureSel, GeoSel};
use crate::schema::Location;
use crate::script::{fnum, Env};
use flecs_ecs::prelude::{Entity, World};
use serde_json::{json, Map, Value};

const SKETCH_KINDS: [&str; 2] = ["chains", "layers"];

fn sketch_chains_view(
    w: &World,
    name: &str,
    sketch: &crate::schema::Sketch,
    pose: &Location,
    limit: usize,
) -> (Vec<Value>, usize) {
    let all: Vec<_> = sketch.data.chains().all().collect();
    let rows = all
        .iter()
        .take(limit)
        .map(|c| {
            let local = c.sample(0.05);
            let pts_3d: Vec<[f64; 3]> = local.iter().map(|p| [p.x, p.y, 0.0]).collect();
            let sel = FeatureSel::SketchChain(c.id());
            let (nesting, nesting_error) = match c.nesting() {
                Some(Ok(n)) => (
                    json!(match n.role {
                        crate::geometry::sketch_chains::LoopRole::Outer => "outer",
                        crate::geometry::sketch_chains::LoopRole::Hole => "hole",
                    }),
                    Value::Null,
                ),
                Some(Err(e)) => (Value::Null, json!(e.to_string())),
                None => (Value::Null, Value::Null),
            };
            let start = pts_3d.first().map(|p| pt(world_pt(pose, *p)));
            let end = pts_3d.last().map(|p| pt(world_pt(pose, *p)));
            let (drawn_start, drawn_end) = if c.is_closed() { (None, None) }
                else if c.authored_reversed() { (end.clone(), start.clone()) }
                else { (start.clone(), end.clone()) };
            json!({
                "id": feature_id(&sel),
                "name": crate::pick::geo_label(w, &GeoSel { entity: name.to_owned(), feature: sel }),
                "layer": c.layer(),
                "closed": c.is_closed(),
                "nesting": nesting,
                "nesting_error": nesting_error,
                "primitives": c.segments().len(),
                "length": fnum(c.length()),
                "start": start,
                "end": end,
                "drawn_start": drawn_start,
                "drawn_end": drawn_end,
                "bounds": bounds(pose, pts_3d),
            })
        })
        .collect();
    (rows, all.len())
}

fn sketch_layers_view(w: &World, name: &str, sketch: &crate::schema::Sketch, limit: usize) -> (Vec<Value>, usize) {
    let layers = sketch.data.layers();
    let chains = sketch.data.chains();
    let rows = layers
        .iter()
        .take(limit)
        .map(|layer| {
            let member = chains.by_layer(layer);
            let closed_count = member.iter().filter(|c| c.is_closed()).count();
            let open_count = member.len() - closed_count;
            let chain_ids: Vec<String> = member
                .iter()
                .map(|c| feature_id(&FeatureSel::SketchChain(c.id())))
                .collect();
            let sel = FeatureSel::SketchLayer(layer.clone());
            json!({
                "id": feature_id(&sel),
                "name": crate::pick::geo_label(w, &GeoSel { entity: name.to_owned(), feature: sel }),
                "layer": layer,
                "closed_count": closed_count,
                "open_count": open_count,
                "chains": chain_ids,
            })
        })
        .collect();
    (rows, layers.len())
}

pub(super) fn list_features(
    env: &Env,
    name: &str,
    e: Entity,
    sketch: crate::schema::Sketch,
    a: &Map<String, Value>,
) -> Result<Value, String> {
    let w = env.session.world();
    let pose = crate::sketch::world_pose(w, &e)
        .ok_or_else(|| format!("DXF profile '{name}' has no stock to lie on - set up stock first"))?;
    let kinds = wanted_kinds(a, &SKETCH_KINDS)?;
    let limit = limit_of(a)?;
    let mut out = json!({ "model": name, "kind": "sketch", "frame": "world", "truncated": false });
    let mut truncated = false;
    for k in kinds {
        let (rows, total) = match k {
            "chains" => sketch_chains_view(w, name, &sketch, &pose, limit),
            "layers" => sketch_layers_view(w, name, &sketch, limit),
            _ => (Vec::new(), 0),
        };
        truncated |= rows.len() < total;
        out[k] = Value::Array(rows);
        out[format!("{k}_total")] = json!(total);
    }
    out["truncated"] = json!(truncated);
    Ok(out)
}
