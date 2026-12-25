//! From a resolved pick to the selection the pages store (#692 step 2):
//! a feature point is a `Vertex`, a welded face its `Face`/`Patch` key,
//! and a feature edge the `Chain` the asking page takes - the tangent
//! chain, the run (one straight stretch or one arc) or the one segment.
//! Plus the one rule read backwards, for picks made by id (MCP): a stored
//! vertex or chain is pickable only if a click could have landed on it.
//!
//! Provenance: our own code over this repo's `geometry::feature` chains
//! and runs (M1.5 / M11.5 design); no vendor material consulted.

use std::collections::HashSet;
use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::geometry::feature::{self, Chain};
use crate::model;
use crate::operation::{FeatureSel, GeoSel};

use super::feature_graph::{FeatureGraph, feature_graph_shared_in};
use super::feature_pick::{FeaturePick, PickKinds, PickQuery, PickTarget, pick_bodies_of, pick_feature};

/// What an edge pick selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeUnit {
    /// The tangent-continuous chain the edge lies on (operation geometry).
    #[default]
    Chain,
    /// The run: one straight stretch or one arc (a boundary, an axis).
    Run,
    /// That one segment alone (the Alt pick).
    Segment,
}

/// The feature graph of the named entity's mounted facets, with their
/// source faces when the import knows them (#6582; shared cache: a pointer
/// compare on a hit).
#[must_use]
pub fn graph_of(world: &World, entity: &str) -> Option<Arc<FeatureGraph>> {
    let e = model::find_by_name(world, entity)?;
    let tris = model::facets_of(world, &e)?;
    Some(feature_graph_shared_in(&tris, super::source_partition(world, &e).as_ref()))
}

/// The chain an edge pick stores: the unit asked for when it runs along
/// feature edges only, else the next narrower unit that does (#6582: a
/// tangent source seam whose topology chain or run wanders on into the
/// facet seams of a fan) - Chain, then Run, then the one Segment. A unit
/// that is already a feature chain keeps its id, so no stored pick moves.
fn edge_selection(g: &FeatureGraph, edge: u32, unit: EdgeUnit) -> Option<FeatureSel> {
    let has = |c: &&Chain| c.edges.contains(&edge);
    let clean = |cs: &[Chain]| cs.iter().find(has).filter(|c| is_feature_chain(g, c)).map(|c| c.id);
    let segment = || feature::singleton_chain_id(&g.features, edge);
    let id = match unit {
        EdgeUnit::Segment => segment()?,
        EdgeUnit::Run => clean(g.runs()).or_else(segment)?,
        EdgeUnit::Chain => clean(g.chains()).or_else(|| clean(g.runs())).or_else(segment)?,
    };
    Some(FeatureSel::Chain(id))
}

/// The selection a pick stands for on `graph` (the picked entity's).
/// A centre (#692) stores the round run it is derived from; `None` for a
/// centre whose run no longer reads as a circle, or a face the topology
/// could not name.
#[must_use]
pub fn selection_of(graph: &FeatureGraph, pick: &FeaturePick, unit: EdgeUnit) -> Option<FeatureSel> {
    match &pick.target {
        PickTarget::Point(p) => Some(FeatureSel::Vertex(p.id)),
        PickTarget::Face { sel, .. } => sel.clone(),
        PickTarget::Edge { edge } => edge_selection(graph, *edge, unit),
        PickTarget::Centre { arc } => super::centre::centre_selection(graph, *arc),
        PickTarget::SketchChain { id } => Some(FeatureSel::SketchChain(*id)),
    }
}

/// The one pick over the world, resolved to its stored selection: the
/// pick (for the highlight) and what a page would store for it.
#[must_use]
pub fn pick_selection(
    world: &World,
    q: &PickQuery,
    unit: EdgeUnit,
    skip: impl Fn(&str) -> bool,
) -> Option<(FeaturePick, Option<FeatureSel>)> {
    let pick = pick_feature(world, q, skip)?;
    let sel = match &pick.target {
        PickTarget::SketchChain { id } => Some(FeatureSel::SketchChain(*id)),
        _ => graph_of(world, &pick.entity).and_then(|g| selection_of(&g, &pick, unit)),
    };
    Some((pick, sel))
}

/// Does every edge of `chain` lie on a feature edge of `graph`?
#[must_use]
pub fn is_feature_chain(graph: &FeatureGraph, chain: &Chain) -> bool {
    !chain.edges.is_empty() && chain.edges.iter().all(|e| graph.edges.binary_search(e).is_ok())
}

/// The model's tangent chains a click can land on: those made of feature
/// edges only (never the facet seams of a smooth wall).
#[must_use]
pub fn feature_chains(graph: &FeatureGraph) -> Vec<Chain> {
    graph.chains().iter().filter(|c| is_feature_chain(graph, c)).cloned().collect()
}

/// The one rule read backwards, for a pick made by id: a vertex must be a
/// feature point and a chain must run along feature edges. Faces and
/// welded walls always qualify. An id the model no longer holds is left
/// to the command's own stale-pick check. Err is a reason the user (or
/// agent) can act on.
pub fn check_pickable(world: &World, g: &GeoSel) -> Result<(), String> {
    if let Some((_, sketch)) = crate::sketch::find(world, &g.entity) {
        return match &g.feature {
            FeatureSel::SketchChain(id) => {
                if sketch.data.chains().find(*id).is_some() {
                    Ok(())
                } else {
                    Err(format!(
                        "{} is no longer in DXF profile '{}'",
                        super::geo_label(world, g),
                        g.entity
                    ))
                }
            }
            FeatureSel::SketchLayer(layer) => {
                if sketch.data.layers().iter().any(|l| l == layer) {
                    Ok(())
                } else {
                    Err(format!("layer '{layer}' is not in DXF profile '{}'", g.entity))
                }
            }
            _ => Err(format!(
                "'{}' is a DXF profile - pick a sketch chain or layer, not a {}",
                g.entity, g.feature
            )),
        };
    }
    let Some(graph) = graph_of(world, &g.entity) else { return Ok(()) };
    match &g.feature {
        FeatureSel::Vertex(id) => {
            let known = feature::resolve_vertex(&graph.features, *id).is_some();
            if !known || graph.points.iter().any(|p| p.id == *id) {
                return Ok(());
            }
            Err(format!(
                "{} is not a feature point - a point is a corner where model edges meet or the end \
                 of an open edge, never a vertex along a smooth edge or inside a face",
                super::geo_label(world, g)
            ))
        }
        FeatureSel::Chain(id) => match crate::model::resolve_chain_in(&graph.features, graph.sides.as_ref(), *id) {
            Some(c) if !is_feature_chain(&graph, &c) => Err(format!(
                "{} runs along the mesh's own triangles, not a model edge - pick an edge where two \
                 faces meet",
                super::geo_label(world, g)
            )),
            _ => Ok(()),
        },
        FeatureSel::Face(_) | FeatureSel::Patch(_) => Ok(()),
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => Err(format!(
            "'{}' is a solid model, not a DXF profile",
            g.entity
        )),
    }
}

/// What a double-click on a face takes (#5890): the tangent band the face
/// belongs to, else what a plain click takes. A plain click picks the one
/// face - a flat or one curved wall - never the band.
#[must_use]
pub fn tangent_selection(graph: &FeatureGraph, pick: &FeaturePick) -> Option<FeatureSel> {
    let PickTarget::Face { face, sel, .. } = &pick.target else { return None };
    graph.faces.get(*face as usize).and_then(|w| w.tangent.clone()).or_else(|| sel.clone())
}

/// Every pickable feature of the requested `kinds` across the visible part
/// bodies (never stock, never fixtures, respecting `skip`), in body order,
/// each once (#6099). Edge picks use individual runs (`EdgeUnit::Run`) so a
/// modifier-click on one edge removes only that edge.
#[must_use]
pub fn all_pickable(world: &World, kinds: PickKinds, skip: impl Fn(&str) -> bool) -> Vec<GeoSel> {
    let bodies = pick_bodies_of(world, skip);
    let mut out: Vec<GeoSel> = Vec::new();
    // One set, not a scan of what was collected so far (#7693): a part
    // with thousands of faces made Select all pay a walk of its own list
    // for every candidate it offered.
    let mut seen: HashSet<(String, FeatureSel)> = HashSet::new();
    let mut push = |entity: &str, feature: FeatureSel| {
        if seen.insert((entity.to_string(), feature.clone())) {
            out.push(GeoSel { entity: entity.to_string(), feature });
        }
    };
    for b in &bodies {
        let is_part = !b.stock
            && model::find_by_name(world, &b.name)
                .is_some_and(|e| model::is_model(world, &e) && !model::is_fixture(world, &e));
        if !is_part {
            continue;
        }
        let g = &b.graph;
        if kinds.faces {
            for f in &g.faces {
                if let Some(ref sel) = f.sel {
                    push(&b.name, sel.clone());
                }
            }
        }
        if kinds.edges {
            for c in g.runs().iter().filter(|c| is_feature_chain(g, c)) {
                push(&b.name, FeatureSel::Chain(c.id));
            }
        }
        if kinds.points {
            for p in &g.points {
                push(&b.name, FeatureSel::Vertex(p.id));
            }
        }
    }
    out
}
