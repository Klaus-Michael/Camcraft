//! The MCP `model_brep` tool (#6594): a read-only readout of the B-rep face
//! table that a STEP model holds beside its facets (`crate::brep_faces`):
//! the bodies, the faces by surface kind, the edges by curve kind, the
//! edge tolerances the file states, the edge gaps the import measured, whether the table tiles the facets, and
//! the vertex check against each face's surface. It changes nothing; a model
//! without a table says why it has none.
//!
//! Provenance: our own read-only tool surface over `geometry::brep_faces`;
//! no vendor material consulted.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::super::setup_tools::obj;
use super::super::tools::{Tool, req_str};
use crate::geometry::brep_faces::{BodyKind, BrepFaces, EdgeCurve, FaceSurface};
use crate::model;
use crate::script::Env;

pub(super) const TOOL: Tool = Tool {
    name: "model_brep",
    description: "Read-only readout of the B-rep face table of a STEP model: its bodies, its faces by surface kind (plane, cylinder, cone, spline, other), its edges by curve kind (line, circle, other, unread), the seams, the chord the mesh was made at, the edge tolerances that the file states (smallest, largest, and a count by band), the edge gaps that the import measured (the edges measured and not measured, and the largest gap, over all edges and for each curve kind), whether the table tiles the model's facets, and whether every vertex of the facets lies on its face within the chord and 0.001 mm (the vertex check). A model with no table (an STL, an OBJ, a Solidcraft design, a project opened from disk, a STEP file whose table could not be built, or facets landed since) answers has_table false with the reason. Changes nothing, not an undo step. Refused by name: an unknown model, a name that is not a model.",
    schema: s_model_brep,
    run: model_brep,
};

fn s_model_brep() -> Value {
    obj(json!({ "model": { "type": "string", "description": "The model to read." } }), &["model"])
}

/// The tolerance bands of the readout: each edge counts in the first band
/// that holds it (mm).
const BANDS: [f64; 6] = [1e-6, 1e-5, 1e-4, 1e-3, 5e-3, 1e-2];

const NO_TABLE: &str = "no B-rep face table is held for this model: it is not a STEP import in this session, or its table could not be built, or facets landed since";

fn model_brep(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "model")?;
    let entity = model::find_by_name(env.session.world(), name).ok_or_else(|| format!("model_brep: no model named {name:?}"))?;
    if !model::is_model(env.session.world(), &entity) {
        return Err(format!("model_brep: {name:?} is not a model"));
    }
    let facets = model::facets_of(env.session.world(), &entity);
    let facet_count = facets.as_ref().map_or(0, |f| f.len());
    let Some(table) = crate::brep_faces::of(env.session.world(), &entity) else {
        return Ok(json!({ "model": name, "facets": facet_count, "has_table": false, "reason": NO_TABLE }));
    };
    let vertex_check = match facets.as_ref().map(|f| table.vertex_check(f)) {
        Some(Ok(())) => json!("ok"),
        Some(Err(why)) => json!(why),
        None => json!("no facets"),
    };
    Ok(json!({
        "model": name,
        "facets": facet_count,
        "has_table": true,
        "tiles": table.tiles(facet_count),
        "chord_mm": table.chord_mm,
        "bodies": bodies(&table),
        "faces": table.faces.len(),
        "faces_by_surface": faces_by_surface(&table),
        "edges": table.edges.len(),
        "edges_by_curve": edges_by_curve(&table),
        "seams": table.edges.iter().filter(|e| e.seam).count(),
        "edge_tolerance_mm": tolerances(&table),
        "edge_gap_mm": gaps(&table),
        "vertex_check": vertex_check,
    }))
}

fn bodies(table: &BrepFaces) -> Vec<Value> {
    table
        .bodies
        .iter()
        .map(|b| {
            let kind = match b.kind {
                BodyKind::Solid => "solid",
                BodyKind::Sheet => "sheet",
                BodyKind::Partial => "partial",
            };
            json!({ "kind": kind, "facets": b.facets.len(), "faces": b.faces.len(), "edges": b.edges.len() })
        })
        .collect()
}

fn faces_by_surface(table: &BrepFaces) -> Value {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for f in &table.faces {
        let kind = match f.surface {
            FaceSurface::Plane { .. } => "plane",
            FaceSurface::Cylinder { .. } => "cylinder",
            FaceSurface::Cone { .. } => "cone",
            FaceSurface::Spline => "spline",
            FaceSurface::Other => "other",
        };
        *count.entry(kind).or_default() += 1;
    }
    json!(count)
}

fn curve_kind(curve: &EdgeCurve) -> &'static str {
    match curve {
        EdgeCurve::Line { .. } => "line",
        EdgeCurve::Circle { .. } => "circle",
        EdgeCurve::Other => "other",
        EdgeCurve::Unread => "unread",
    }
}

fn edges_by_curve(table: &BrepFaces) -> Value {
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for e in &table.edges {
        *count.entry(curve_kind(&e.curve)).or_default() += 1;
    }
    json!(count)
}

/// The smallest and largest stated tolerance over all edges and over each
/// curve kind, and the number of edges in each band.
fn tolerances(table: &BrepFaces) -> Value {
    let mut by_curve: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    let mut bands = [0_usize; BANDS.len() + 1];
    let mut all: Option<(f64, f64)> = None;
    for e in &table.edges {
        let t = e.tolerance;
        let widen = |r: &mut (f64, f64)| *r = (r.0.min(t), r.1.max(t));
        by_curve.entry(curve_kind(&e.curve)).and_modify(widen).or_insert((t, t));
        all = Some(all.map_or((t, t), |r| (r.0.min(t), r.1.max(t))));
        let band = BANDS.iter().position(|&b| t <= b).unwrap_or(BANDS.len());
        if let Some(n) = bands.get_mut(band) {
            *n += 1;
        }
    }
    let rows: Vec<Value> = bands
        .iter()
        .enumerate()
        .map(|(i, n)| match BANDS.get(i) {
            Some(up_to) => json!({ "up_to_mm": up_to, "edges": n }),
            None => json!({ "over_mm": BANDS[BANDS.len() - 1], "edges": n }),
        })
        .collect();
    let range = |r: (f64, f64)| json!({ "min": r.0, "max": r.1 });
    json!({
        "all": all.map(range),
        "by_curve": by_curve.into_iter().map(|(k, r)| (k, range(r))).collect::<BTreeMap<_, _>>(),
        "bands": rows,
    })
}

/// The edges with a measured gap and without one, and the largest measured
/// gap, over all edges and for each curve kind (#6594).
fn gaps(table: &BrepFaces) -> Value {
    let mut by_curve: BTreeMap<&str, (usize, usize, Option<f64>)> = BTreeMap::new();
    let mut all = (0_usize, 0_usize, None::<f64>);
    for e in &table.edges {
        for row in [&mut all, by_curve.entry(curve_kind(&e.curve)).or_insert((0, 0, None))] {
            match e.gap_mm {
                Some(g) => {
                    row.0 += 1;
                    row.2 = Some(row.2.map_or(g, |m| m.max(g)));
                }
                None => row.1 += 1,
            }
        }
    }
    let row = |r: (usize, usize, Option<f64>)| json!({ "measured": r.0, "not_measured": r.1, "max": r.2 });
    json!({
        "all": row(all),
        "by_curve": by_curve.into_iter().map(|(k, r)| (k, row(r))).collect::<BTreeMap<_, _>>(),
    })
}
