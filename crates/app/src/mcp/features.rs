//! `list_features` (#180): a model's pickable features - faces with their
//! boundary loops, tangent edge chains, welded smooth faces and corner
//! vertices - each under the stable geometry-hash id the pick tools take.
//! #692: chains and vertices are the one pick rule's (`pick::feature_sel`):
//! feature edges and feature points only, never a smooth wall's facet
//! seams or the vertices along a round rim.
//!
//! Provenance: our own read-only view over `geometry::feature`'s topology
//! (this repo's M1.5 / M13.4 design); no vendor material consulted.

#[path = "features_brep.rs"]
mod features_brep;
#[path = "features_sketch.rs"]
mod features_sketch;

use super::pick::{feature_id, req_model};
use super::tools::req_str;
use crate::geometry::feature::{self, FaceKind, Features, LoopKind};
use crate::geometry::{transform_point, Point3};
use crate::model;
use crate::operation::{FeatureSel, GeoSel};
use crate::pick::align::outward_normal;
use crate::pick::{FeatureGraph, feature_chains, feature_graph_shared_in, source_partition};
use crate::schema::Location;
use crate::script::{fnum, Env};

use flecs_ecs::prelude::World;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// Rows per feature kind unless `limit` says otherwise: enough for any
/// machined part an agent reasons about, small enough for one reply.
const DEFAULT_LIMIT: usize = 500;
/// The ceiling `limit` may ask for.
const MAX_LIMIT: usize = 20_000;

const KINDS: [&str; 4] = ["faces", "chains", "patches", "vertices"];
const ALL_KINDS: [&str; 5] = ["faces", "chains", "patches", "vertices", "layers"];

fn world_pt(loc: &Location, p: [f64; 3]) -> Point3 {
    transform_point(Point3::new(p[0], p[1], p[2]), loc.pos, loc.rot)
}

fn pt(p: Point3) -> Value {
    json!([fnum(p.x), fnum(p.y), fnum(p.z)])
}

/// World bounds of local points; `null` for none.
fn bounds(loc: &Location, pts: impl IntoIterator<Item = [f64; 3]>) -> Value {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for p in pts {
        let w = world_pt(loc, p);
        for (i, v) in [w.x, w.y, w.z].into_iter().enumerate() {
            if v.is_finite() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
                any = true;
            }
        }
    }
    if !any || lo.iter().chain(hi.iter()).any(|v| !v.is_finite()) {
        return Value::Null;
    }
    json!({ "min": [fnum(lo[0]), fnum(lo[1]), fnum(lo[2])], "max": [fnum(hi[0]), fnum(hi[1]), fnum(hi[2])] })
}

/// Which way a face looks, in the words a 2.5D pick is chosen by.
fn facing(n: [f64; 3]) -> &'static str {
    const LEVEL: f64 = 0.999_999;
    if n[2] >= LEVEL {
        "up"
    } else if n[2] <= -LEVEL {
        "down"
    } else if n[2].abs() < 1e-6 {
        "side"
    } else {
        "inclined"
    }
}

/// Feature edge -> tangent chain id, keyed by its welded end pair, so a
/// face's boundary ring can name the chains that run it.
fn edge_chains(g: &FeatureGraph) -> HashMap<(u32, u32), u64> {
    let f = &*g.features;
    let mut out = HashMap::new();
    for c in feature_chains(g) {
        for &ei in &c.edges {
            if let Some(e) = f.edges.get(ei as usize) {
                out.insert((e.a.min(e.b), e.a.max(e.b)), c.id);
            }
        }
    }
    out
}

fn loop_view(lp: &feature::Loop, by_edge: &HashMap<(u32, u32), u64>, loc: &Location, f: &Features) -> Value {
    let closed = !matches!(lp.kind, LoopKind::Open);
    let n = lp.verts.len();
    let spans = if closed { n } else { n.saturating_sub(1) };
    let mut ids: Vec<u64> = Vec::new();
    let mut complete = n >= 2;
    for k in 0..spans {
        let (Some(&a), Some(&b)) = (lp.verts.get(k), lp.verts.get((k + 1) % n.max(1))) else {
            complete = false;
            continue;
        };
        match by_edge.get(&(a.min(b), a.max(b))) {
            Some(id) if !ids.contains(id) => ids.push(*id),
            Some(_) => {}
            None => complete = false,
        }
    }
    let chains: Vec<String> = ids.into_iter().map(|id| feature_id(&FeatureSel::Chain(id))).collect();
    json!({
        "kind": match lp.kind { LoopKind::Outer => "outer", LoopKind::Hole => "hole", LoopKind::Open => "open" },
        "vertices": n,
        "bounds": bounds(loc, lp.verts.iter().filter_map(|&v| f.verts.get(v as usize).copied())),
        // Picking every chain listed picks this ring; `complete` is false
        // when some span of it is no feature edge (then pick the face).
        "chains": chains,
        "complete": complete,
    })
}

/// #884, #956, #2186: the face's outward unit normal where the part sits. The
/// plane normal is sign-canonical (winding-free), so a bottom cap and a top
/// cap share one; `pick::align::outward_normal` (the WCS picks' helper)
/// flips it to the facets' outside and turns it by the part's placement.
/// Where it refuses (an open or inside-out shell, no usable plane) the row
/// says so: `Err` carries the reason. The row never guesses a side, and a
/// listing does not fail on one face.
fn outward(w: &World, model: &str, fa: &feature::Face) -> Result<[f64; 3], String> {
    let sel = GeoSel { entity: model.to_owned(), feature: FeatureSel::Face(fa.id) };
    match outward_normal(w, &sel, model::transform_of) {
        Ok(Some(n)) => Ok(n),
        Ok(None) => Err(format!("{} is not a flat face", crate::pick::geo_label(w, &sel))),
        Err(why) => Err(why),
    }
}

fn faces_view(
    w: &World,
    name: &str,
    names: Option<&feature::FeatureNames>,
    g: &FeatureGraph,
    loc: &Location,
    limit: usize,
) -> (Vec<Value>, usize) {
    let f = &*g.features;
    let by_edge = edge_chains(g);
    // Strip -> welded smooth face, so a strip names the logical face too.
    let mut patch_of: HashMap<u64, u64> = HashMap::new();
    // A strip names its tangent band (the long-standing meaning), so the
    // bands go in last and win over the single curved faces (#5890).
    for p in feature::face_patches(f).into_iter().chain(feature::tangent_patches(f)) {
        for fid in p.faces {
            patch_of.insert(fid, p.id);
        }
    }
    let planar: Vec<&feature::Face> = f.faces.iter().filter(|fa| matches!(fa.kind, FaceKind::Planar)).collect();
    let rows = planar
        .iter()
        .take(limit)
        .map(|fa| {
            let side = match outward(w, name, fa) {
                Ok(n) => json!({ "normal": [fnum(n[0]), fnum(n[1]), fnum(n[2])], "facing": facing(n) }),
                // #2186: the outside cannot be told; say so, never guess.
                Err(why) => json!({ "normal": null, "facing": null, "outside_unknown": why }),
            };
            let verts = fa.loops.iter().flat_map(|l| l.verts.iter()).filter_map(|&v| f.verts.get(v as usize).copied());
            json!({
                "id": feature_id(&FeatureSel::Face(fa.id)),
                "name": crate::pick::label_in_table(names, name, &FeatureSel::Face(fa.id)),
                "normal": side["normal"],
                "facing": side["facing"],
                "outside_unknown": side["outside_unknown"],
                "area": fnum(fa.area),
                "bounds": bounds(loc, verts),
                "patch": patch_of.get(&fa.id).map(|p| feature_id(&FeatureSel::Patch(*p))),
                "loops": fa.loops.iter().map(|l| loop_view(l, &by_edge, loc, f)).collect::<Vec<_>>(),
            })
        })
        .collect();
    (rows, planar.len())
}

fn chains_view(
    name: &str,
    names: Option<&feature::FeatureNames>,
    g: &FeatureGraph,
    loc: &Location,
    limit: usize,
    table: Option<&crate::geometry::brep_faces::BrepFaces>,
) -> (Vec<Value>, usize) {
    let f = &*g.features;
    let all = feature_chains(g);
    let mut sources = features_brep::Sources::new(table, camcraft_geometry::brep_edge_match::WORK_MAX);
    let rows = all
        .iter()
        .take(limit)
        .map(|c| {
            let pts = feature::chain_points(f, c);
            let distance = |a: &[f64; 3], b: &[f64; 3]| {
                let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            };
            let length: f64 = pts
                .windows(2)
                .map(|w| distance(&w[0], &w[1]))
                .filter(|l| l.is_finite())
                .sum::<f64>()
                + if c.closed {
                    pts.first().zip(pts.last()).map_or(0.0, |(first, last)| {
                        let closing = distance(last, first);
                        if closing.is_finite() { closing } else { 0.0 }
                    })
                } else {
                    0.0
                };
            json!({
                "id": feature_id(&FeatureSel::Chain(c.id)),
                "name": crate::pick::label_in_table(names, name, &FeatureSel::Chain(c.id)),
                "closed": c.closed,
                "edges": c.edges.len(),
                "length": fnum(length),
                "start": pts.first().map(|p| pt(world_pt(loc, *p))),
                "end": pts.last().map(|p| pt(world_pt(loc, *p))),
                "bounds": bounds(loc, pts.iter().copied()),
                "edge_source": sources.view(&pts, c.closed),
            })
        })
        .collect();
    (rows, all.len())
}

fn patches_view(
    name: &str,
    names: Option<&feature::FeatureNames>,
    f: &Features,
    limit: usize,
) -> (Vec<Value>, usize) {
    let all = feature::patches(f);
    let rows = all
        .iter()
        .take(limit)
        .map(|p| {
            let faces: Vec<String> = p.faces.iter().map(|id| feature_id(&FeatureSel::Face(*id))).collect();
            json!({
                "id": feature_id(&FeatureSel::Patch(p.id)),
                "name": crate::pick::label_in_table(names, name, &FeatureSel::Patch(p.id)),
                "faces": faces,
            })
        })
        .collect();
    (rows, all.len())
}

fn vertices_view(
    name: &str,
    names: Option<&feature::FeatureNames>,
    g: &FeatureGraph,
    loc: &Location,
    limit: usize,
) -> (Vec<Value>, usize) {
    let all: Vec<Value> = g
        .points
        .iter()
        .map(|p| {
            json!({
                "id": feature_id(&FeatureSel::Vertex(p.id)),
                "name": crate::pick::label_in_table(names, name, &FeatureSel::Vertex(p.id)),
                "at": pt(world_pt(loc, p.at)),
            })
        })
        .collect();
    let total = all.len();
    (all.into_iter().take(limit).collect(), total)
}

fn wanted_kinds(a: &Map<String, Value>, default: &[&'static str]) -> Result<Vec<&'static str>, String> {
    match a.get("kinds") {
        None | Some(Value::Null) => Ok(default.to_vec()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| {
                v.as_str()
                    .and_then(|s| ALL_KINDS.iter().find(|k| **k == s).copied())
                    .ok_or_else(|| format!("\"kinds\" entries are {}; got {v}", ALL_KINDS.join(", ")))
            })
            .collect(),
        Some(other) => Err(format!("\"kinds\" must be an array, got {other}")),
    }
}

fn limit_of(a: &Map<String, Value>) -> Result<usize, String> {
    match a.get("limit") {
        None | Some(Value::Null) => Ok(DEFAULT_LIMIT),
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=MAX_LIMIT as u64).contains(n))
            .map(|n| n as usize)
            .ok_or_else(|| format!("\"limit\" must be a whole number from 1 to {MAX_LIMIT}, got {v}")),
    }
}

pub(super) fn list_features(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let w = env.session.world();
    if let Some((e, sketch)) = crate::sketch::find(w, name) {
        return features_sketch::list_features(env, name, e, sketch, a);
    }
    let kinds = wanted_kinds(a, &KINDS)?;
    // #1944: compact rows, and a chat-sized page unless `limit` says otherwise.
    let compact = super::compact::flag(a, "compact")?;
    let limit = match a.get("limit") {
        None | Some(Value::Null) if compact => super::compact::COMPACT_LIMIT,
        _ => limit_of(a)?,
    };
    // #561: a fixture's faces are pickable too - `locate_part` mates them.
    let e = match model::find_by_name(w, name) {
        Some(e) if model::is_fixture(w, &e) => e,
        // #2173: so is a stock's - `locate_part` with body "stock" mates them.
        Some(e) if model::is_stock(w, &e) => e,
        _ => req_model(env, name)?,
    };
    let tris = model::facets_of(w, &e).ok_or_else(|| format!("'{name}' has no geometry to pick from"))?;
    let g = feature_graph_shared_in(&tris, source_partition(w, &e).as_ref());
    let names = crate::pick::feature_names_of(w, &e);
    let f = &*g.features;
    let loc = model::transform_of(w, &e).unwrap_or_default();
    // #6594 S3a: the table is in the frame of the model's own facets, as the chains are.
    let table = crate::brep_faces::of(w, &e);
    let mut out = json!({ "model": name, "frame": "world", "truncated": false });
    let mut truncated = false;
    // #3915: SolidCraft names on the face and patch rows of a `.sc` model.
    let source = super::source_names::Listing::of(w, &e, &kinds);
    for k in kinds {
        let (rows, total) = match k {
            "faces" => faces_view(w, name, names.as_deref(), &g, &loc, limit),
            "chains" => chains_view(name, names.as_deref(), &g, &loc, limit, table.as_deref()),
            "patches" => patches_view(name, names.as_deref(), f, limit),
            "vertices" => vertices_view(name, names.as_deref(), &g, &loc, limit),
            _ => (Vec::new(), 0),
        };
        truncated |= rows.len() < total;
        if k == "chains" {
            out["chains_edge_source"] = features_brep::tally(&rows);
        }
        let rows = if compact { super::compact::compact_rows(k, rows) } else { rows };
        let rows = source.annotate(k, rows);
        out[k] = Value::Array(rows);
        out[format!("{k}_total")] = json!(total);
    }
    out["truncated"] = json!(truncated);
    // #6539: `faces_total` counts mesh planes, not the faces of the solid:
    // a curved face of the model is one entry for each of its facets. Say
    // so, and give the facet count and the smooth-face count beside it.
    out["facets_total"] = json!(tris.len());
    out["faces_basis"] = json!("mesh planes: a flat region counts once, a curved face once per facet; patches_total counts smooth faces");
    if compact {
        out["compact"] = json!(true);
    }
    Ok(out)
}
