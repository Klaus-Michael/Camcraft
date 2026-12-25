//! The exact loop of a picked edge chain (#6594 S3a part 2): on a model of
//! reduced fidelity whose face table was read in this session, a 2D Chamfer
//! with an ideal tip and a plain Trace take the points of their picked chains
//! from the exact line and circle edges, not from the mesh. All or nothing:
//! one pick that is no chain, or one chain that does not lie whole on level,
//! measured, shared edges, keeps every mesh point of the operation, and the
//! program gate then refuses the operation as before. The loop proves
//! nothing: `exact_ride` judges the moves that were made from it.
//! Provenance: our own design (#6594); sampling by sagitta is plain circle
//! geometry. No HSMWorks material consulted.

use std::collections::HashMap;
use std::sync::Arc;

use camcraft_geometry::brep_edge_match::{ChainEdges, EdgeMatcher, WORK_MAX};
use camcraft_geometry::brep_faces::BrepFaces;
use camcraft_geometry::level_edge::{LevelEdge, P2};
use flecs_ecs::prelude::World;

use super::{FeatureSel, GeoSel, OpParams, SrcRef};
use crate::geometry::feature::{self, Chain, Features};
use crate::geometry::{transform_point, Point3, Triangle};
use crate::model;

/// The chord error of the points on a circle edge, mm: far under the budget
/// of a ride, so a Trace may cut the chords.
const SAG_MM: f64 = 0.000_25;
/// The arc fit of an exact loop, mm, whatever coarser tolerance the
/// operation states: a fitted arc must not run on into the next edge.
const FIT_MM: f64 = 0.000_5;
/// The vertex two edges share, mm: the weld lattice of the stitcher.
const JOIN_MM: f64 = super::stitch::WELD_TOL;

/// A corner of a facet and its welded vertex, mm.
const CORNER_MM: f64 = 1e-5;

/// One picked chain on exact edges.
pub(super) struct ExactChain {
    /// The edges in the setup's frame.
    pub(super) edges: Vec<LevelEdge>,
    /// The loop's points in the model's own frame, in the order of
    /// `feature::chain_points` (a closed chain without its closing point).
    points: Vec<[f64; 3]>,
}

/// The exact chains of one selection, by model and chain id. Empty: every
/// chain keeps its mesh points.
#[derive(Default)]
pub(super) struct ExactChains(HashMap<(String, u64), ExactChain>);

impl ExactChains {
    /// The points of chain `c`: its exact ones, or the mesh's.
    pub(super) fn points(&self, entity: &str, features: &Features, c: &Chain) -> Vec<[f64; 3]> {
        match self.0.get(&(entity.to_owned(), c.id)) {
            Some(e) => e.points.clone(),
            None => feature::chain_points(features, c),
        }
    }

    /// Every edge the selection rides.
    pub(super) fn edges(&self) -> impl Iterator<Item = &LevelEdge> {
        self.0.values().flat_map(|c| c.edges.iter())
    }
}

/// Whether the kind and its parameters can ride exact edges: a 2D Chamfer
/// whose cone starts at its ideal tip, or a planar Trace, upright, with no
/// start or exit point of its own. Engrave never (its picks are text), and a
/// Deburr finds its edges on the mesh (S3b).
pub(super) fn kind_can(params: &OpParams) -> bool {
    match params {
        OpParams::Chamfer2D { minimum_cone_radius, tilt: None, picks, .. } => *minimum_cone_radius == 0.0 && picks.is_empty(),
        OpParams::Trace { tilt: None, edge: None, picks, .. } => picks.is_empty(),
        _ => false,
    }
}

/// The models whose exact edges the operation may take, each with its table
/// and the table's digest; `None` when it takes none. Cheap (it reads no
/// mesh), so the stamp asks it too.
pub(super) fn tables(world: &World, items: &[GeoSel], params: &OpParams) -> Option<Vec<(String, Arc<BrepFaces>, u64)>> {
    if !kind_can(params) || items.is_empty() {
        return None;
    }
    let mut out: Vec<(String, Arc<BrepFaces>, u64)> = Vec::new();
    for g in items {
        if !matches!(g.feature, FeatureSel::Chain(_)) {
            return None;
        }
        if out.iter().any(|(n, ..)| *n == g.entity) {
            continue;
        }
        let e = model::find_by_name(world, &g.entity)?;
        // A model at full fidelity keeps its mesh loop, byte for byte, and a
        // model with a hole has no edge to trust.
        crate::model_fidelity::chord_of(world, &e).filter(|c| !crate::model_fidelity::is_unknown(*c))?;
        let (table, digest) = crate::brep_faces::read_of(world, &e)?;
        out.push((g.entity.clone(), table, digest));
    }
    Some(out)
}

/// The exact chains of `items` in `setup`, or why the operation keeps the mesh.
pub(super) fn chains(world: &World, setup: Option<&str>, items: &[GeoSel], params: &OpParams) -> Result<ExactChains, &'static str> {
    let tables = tables(world, items, params).ok_or("the operation, a pick or its model takes no exact edge")?;
    let mut out = HashMap::new();
    for (name, table, _) in &tables {
        let e = model::find_by_name(world, name).ok_or("a picked model is gone")?;
        let features = model::features_of(world, &e).ok_or("a picked model has no geometry")?;
        let facets = model::facets_of(world, &e).ok_or("a picked model has no geometry")?;
        let pose = crate::setup_align::pose_in(world, &e, setup).unwrap_or_default();
        let mut matcher = EdgeMatcher::new(table, WORK_MAX);
        for g in items.iter().filter(|g| g.entity == *name) {
            let FeatureSel::Chain(id) = g.feature else { return Err("a pick is not an edge chain") };
            if out.contains_key(&(name.clone(), id)) {
                continue;
            }
            let c = model::resolve_chain(&features, id).ok_or("a picked chain is no longer in the model")?;
            let edges = match matcher.chain(&feature::chain_points(&features, &c), c.closed) {
                ChainEdges::Exact { edges } => edges,
                ChainEdges::Mesh { why } => return Err(why),
            };
            out.insert((name.clone(), id), exact_chain(table, (&features, &facets), &c, &edges, pose)?);
        }
    }
    Ok(ExactChains(out))
}

/// [`chains`] for a generator: an operation that takes no exact edge rides
/// the mesh.
pub(super) fn of_items(world: &World, setup: Option<&str>, items: &[GeoSel], params: &OpParams) -> ExactChains {
    chains(world, setup, items, params).unwrap_or_default()
}

/// `params` for the generator: a 2D Chamfer on exact loops fits its arcs at
/// [`FIT_MM`] when its own tolerance is coarser.
pub(super) fn fitted(world: &World, op: &crate::schema::Operation, mut params: OpParams) -> OpParams {
    if let (OpParams::Chamfer2D { tolerance, .. }, SrcRef::Selection(items)) = (&mut params, &op.src)
        && *tolerance > FIT_MM
        && chains(world, op.setup.as_deref(), items, &op.params).is_ok()
    {
        *tolerance = FIT_MM;
    }
    params
}

/// One chain on the table rows `ids`, in walk order.
fn exact_chain(table: &BrepFaces, mesh: (&Features, &[Triangle]), c: &Chain, ids: &[u32], pose: crate::schema::Location) -> Result<ExactChain, &'static str> {
    let level = |id: &u32| table.edge(*id).ok_or("the face table has no such edge").and_then(|e| Ok((e, LevelEdge::of(e, pose.pos, pose.rot)?)));
    let edges = ids.iter().map(level).collect::<Result<Vec<_>, _>>()?;
    let way = directions(table, mesh, c, &edges, pose)?;
    let back = crate::setup_align::inverse(pose);
    let near = |p: P2, q: P2| (p[0] - q[0]).hypot(p[1] - q[1]) <= JOIN_MM;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let (mut first, mut last): (Option<P2>, Option<P2>) = (None, None);
    for ((_, edge), forward) in edges.iter().zip(&way) {
        let walk = edge.walk(*forward, SAG_MM);
        let (Some(&start), Some(&end)) = (walk.first(), walk.last()) else { return Err("an exact edge has no points") };
        if last.is_some_and(|l| !near(l, start)) {
            return Err("two exact edges of the chain do not share a vertex");
        }
        for p in walk.iter().skip(usize::from(last.is_some())) {
            let q = transform_point(Point3::new(p[0], p[1], edge.z), back.pos, back.rot);
            points.push([q.x, q.y, q.z]);
        }
        first = first.or(Some(start));
        last = Some(end);
    }
    if c.closed {
        if !first.zip(last).is_some_and(|(a, b)| near(a, b)) {
            return Err("the exact edges of a closed chain do not close");
        }
        points.pop();
    }
    Ok(ExactChain { edges: edges.into_iter().map(|(_, e)| e).collect(), points })
}

/// Which way the chain runs along each of its edges, read from every mesh
/// segment. Each segment must also lie between two facets that the table
/// gives to the two faces of its edge: a place is not enough, because the
/// chain must be the crease of that edge and of no other surface. The table
/// names facets by number, so each number must also be a facet on that
/// segment.
fn directions(
    table: &BrepFaces,
    (features, facets): (&Features, &[Triangle]),
    c: &Chain,
    edges: &[(&camcraft_geometry::brep_faces::BrepEdge, LevelEdge)],
    pose: crate::schema::Location,
) -> Result<Vec<bool>, &'static str> {
    let mesh: Vec<P2> = feature::chain_points(features, c)
        .iter()
        .map(|p| transform_point(Point3::new(p[0], p[1], p[2]), pose.pos, pose.rot))
        .map(|p| [p.x, p.y])
        .collect();
    let segments = if c.closed { mesh.len() } else { mesh.len().saturating_sub(1) };
    if segments != c.edges.len() {
        return Err("the chain and its points do not agree");
    }
    let mut way: Vec<Option<bool>> = vec![None; edges.len()];
    for (i, top) in c.edges.iter().enumerate() {
        let top = features.edges.get(*top as usize).ok_or("the chain names an edge that is gone")?;
        let (Some(&p), Some(&q)) = (mesh.get(i), mesh.get((i + 1) % mesh.len())) else {
            return Err("the chain and its points do not agree");
        };
        if top.n_facets != 2 {
            return Err("a segment of the chain does not lie between two facets");
        }
        let corner = |v: u32| features.verts.get(v as usize).copied();
        let (Some(u), Some(v)) = (corner(top.a), corner(top.b)) else { return Err("the chain names a vertex that is gone") };
        let holds = |f: u32| facets.get(f as usize).is_some_and(|t| [u, v].iter().all(|w| [t.a, t.b, t.c].iter().any(|p| (p.x - w[0]).hypot(p.y - w[1]).hypot(p.z - w[2]) <= CORNER_MM)));
        if !top.facets.iter().take(2).all(|f| holds(*f)) {
            return Err("the facets beside the chain are in another order than the face table");
        }
        let face = |k: usize| usize::try_from(top.facets[k]).ok().and_then(|f| table.face_of(f)).ok_or("a facet beside the chain has no exact face");
        let (a, b) = (face(0)?, face(1)?);
        let sides = [a.min(b), a.max(b)];
        let reach = |e: &LevelEdge, at: P2, more: f64| e.dist(at) <= e.gap + camcraft_geometry::VERTEX_SLACK_MM + more;
        let mid = [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5];
        let mut on = edges.iter().enumerate().filter(|(_, (_, e))| reach(e, p, 0.0) && reach(e, q, 0.0) && reach(e, mid, table.chord_mm));
        let (Some((k, (row, edge))), None) = (on.next(), on.next()) else {
            return Err("a segment of the chain lies on no edge, or on two, in plan view");
        };
        if row.faces != sides {
            return Err("a segment of the chain is not the crease of its exact edge");
        }
        let forward = edge.forward(p, q).ok_or("a segment does not say which way the chain runs")?;
        if way[k].is_some_and(|w| w != forward) {
            return Err("the chain runs both ways on one exact edge");
        }
        way[k] = Some(forward);
    }
    way.into_iter().collect::<Option<Vec<bool>>>().ok_or("an exact edge has no segment of the chain")
}
