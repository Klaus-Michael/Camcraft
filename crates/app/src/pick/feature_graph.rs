//! The pick feature graph (#692): one mesh's welded faces, feature edges,
//! feature points and round-edge centres - the only things a click may
//! land on, for every picker in the app.
//!
//! Provenance: our own code over `geometry::feature`'s weld (this repo's
//! M1.5 dihedral-threshold clustering); edge-adjacency walks and turn-angle
//! corner detection from general mesh-processing practice; no vendor
//! material consulted.
//!
//! The weld is `geometry::feature`'s, not a second one: a welded face is
//! one `facet_patch` root (facets joined across seams under its 40-degree
//! dihedral rule), so the faces `list_features` (#180) reports and the
//! faces a click picks are the same faces. What this module adds is the
//! filter that topology does not: `Features::edges` also carries the
//! "tangent seams between distinct faces" its exact-plane split makes -
//! every facet edge of a tessellated cylinder - and those must never be
//! pickable. Here an edge is a feature edge only when it separates two
//! welded faces (or bends past the crease angle inside one), or bounds an
//! open sheet, or is a non-manifold fold.
//!
//! #6582: when the import knows each facet's source face (a STEP B-rep
//! face table, a SolidCraft face record: [`SourcePartition`]), an edge
//! between two different source faces is a feature edge too, also where
//! they are tangent (a fillet meeting its wall). Inside one source face the
//! rule above stays, so a faceted cylinder wall still shows no seam. The
//! welded faces do not change: a click on a face picks what it picked.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::geometry::Triangle;
use crate::geometry::feature::{self, Chain, EdgeKind, Features, SourceSides, VertexId};
use crate::model;
use crate::operation::FeatureSel;

use super::feature_arc::{ArcCentre, fit_arc};
use super::source_partition::SourcePartition;

pub use super::graph_cache::{feature_graph_cached, feature_graph_cached_in, feature_graph_shared, feature_graph_shared_in};

/// Dihedral angle past which an edge inside one welded face still counts
/// as a crease (degrees). Matches `geometry::feature`'s weld rule, so the
/// two can only disagree on an edge whose patch closed around it.
pub const CREASE_DEG: f64 = 40.0;

/// A degree-2 feature vertex is a feature point when its two feature
/// edges turn by more than this (degrees). Equals the tangent rule of
/// `feature::chains` (`CHAIN_TANGENT_DEG`): what splits a chain is a corner.
pub const TURN_DEG: f64 = 30.0;

/// Why a vertex is a feature point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    /// Three or more feature edges meet (a box corner).
    Corner,
    /// Two feature edges meet at a turn sharper than [`TURN_DEG`].
    Turn,
    /// The end of an open feature-edge chain (one edge).
    End,
}

/// One feature point, in the mesh's local frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeaturePoint {
    /// Index into `Features::verts`.
    pub vert: u32,
    /// Stable id - the `FeatureSel::Vertex` key.
    pub id: VertexId,
    pub kind: PointKind,
    pub at: [f64; 3],
}

/// One welded face: the facets a click anywhere on it selects.
#[derive(Clone, Debug)]
pub struct WeldedFace {
    /// Facet indices into the mesh's facet array.
    pub facets: Vec<u32>,
    /// The selection a plain click takes (#5890): a `Patch` for a curved
    /// face of several strips (a fillet, a cylinder wall), else the planar
    /// `Face`. `None` only for a face the topology could not name (a
    /// degenerate facet).
    pub sel: Option<FeatureSel>,
    /// What a double-click takes: the whole tangent band (the flat, its
    /// fillets and its walls) as one `Patch`; `None` when the face joins
    /// nothing tangent.
    pub tangent: Option<FeatureSel>,
}

/// The pickable structure of one mesh, local frame.
#[derive(Clone, Debug, Default)]
pub struct FeatureGraph {
    /// The shared topology this graph filters.
    pub features: Arc<Features>,
    /// facet index -> index into [`FeatureGraph::faces`].
    pub face_of_facet: Vec<u32>,
    pub faces: Vec<WeldedFace>,
    /// Indices into `features.edges` that are feature edges, ascending.
    pub edges: Vec<u32>,
    pub points: Vec<FeaturePoint>,
    /// Centres of round feature-edge runs (circles and arcs).
    pub arcs: Vec<ArcCentre>,
    /// With a source partition: the source faces of each pickable crease
    /// inside one welded patch, ascending by edge (#6930). The chains join
    /// on them, so every resolver of a picked chain needs the same list.
    pub sides: Option<Arc<[SourceSides]>>,
    /// `feature::chains` / `feature::edge_runs` of `features`, derived on
    /// first use and kept with the cached graph, so a per-frame edge
    /// hover never re-walks them.
    chains: OnceLock<Vec<Chain>>,
    runs: OnceLock<Vec<Chain>>,
}

impl FeatureGraph {
    /// The welded face a facet belongs to.
    #[must_use]
    pub fn face_of(&self, facet: usize) -> Option<&WeldedFace> {
        self.faces.get(*self.face_of_facet.get(facet)? as usize)
    }

    /// Every tangent chain of the topology (memoized `feature::chains`).
    #[must_use]
    pub fn chains(&self) -> &[Chain] {
        self.chains.get_or_init(|| feature::chains_in(&self.features, self.sides.as_deref()))
    }

    /// Every run of the topology (memoized `feature::edge_runs`).
    #[must_use]
    pub fn runs(&self) -> &[Chain] {
        self.runs.get_or_init(|| feature::edge_runs_in(&self.features, self.sides.as_deref()))
    }

    /// The local endpoints of feature edge `edge` (an index into
    /// `features.edges`).
    #[must_use]
    pub fn edge_ends(&self, edge: u32) -> Option<([f64; 3], [f64; 3])> {
        let e = self.features.edges.get(edge as usize)?;
        Some((*self.features.verts.get(e.a as usize)?, *self.features.verts.get(e.b as usize)?))
    }
}

/// Build the graph of a mesh from its facets (local frame). Total on any
/// input: empty or garbage facets give an empty or partial graph.
#[must_use]
pub fn feature_graph(tris: &[Triangle]) -> FeatureGraph {
    feature_graph_in(tris, None)
}

/// [`feature_graph`] with the facets' source faces (#6582): a partition
/// that does not tile `tris` is no partition.
#[must_use]
pub fn feature_graph_in(tris: &[Triangle], part: Option<&SourcePartition>) -> FeatureGraph {
    graph_of(model::features_of_local(tris), tris, tiling(part, tris))
}

/// `part` when it tiles `tris`, else none.
pub(super) fn tiling<'a>(part: Option<&'a SourcePartition>, tris: &[Triangle]) -> Option<&'a SourcePartition> {
    part.filter(|p| p.tiles(tris.len()))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Cosine of the angle between two vectors; `None` when either is null
/// or the math is not finite.
fn cos_between(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let m = (dot(a, a) * dot(b, b)).sqrt();
    let c = dot(a, b) / m;
    (m > 0.0 && c.is_finite()).then_some(c)
}

fn facet_normal(t: &Triangle) -> [f64; 3] {
    let (a, b, c) = ([t.a.x, t.a.y, t.a.z], [t.b.x, t.b.y, t.b.z], [t.c.x, t.c.y, t.c.z]);
    cross(sub(b, a), sub(c, a))
}

fn welded_faces(f: &Features) -> (Vec<u32>, Vec<WeldedFace>) {
    // Face id -> patch id, for the selection keys: the single curved faces
    // (a plain click) and the tangent bands (a double-click, #5890).
    let by_face = |ps: Vec<feature::Patch>| -> HashMap<u64, u64> {
        ps.into_iter().flat_map(|p| p.faces.into_iter().map(move |fid| (fid, p.id))).collect()
    };
    let single = by_face(feature::face_patches(f));
    let band = by_face(feature::tangent_patches(f));
    // A flat stands alone, the curved strips weld by connection.
    let keys = feature::weld_keys(f);
    let mut slot: HashMap<u32, u32> = HashMap::new();
    let mut faces: Vec<WeldedFace> = Vec::new();
    let mut face_of_facet = Vec::with_capacity(f.facet_patch.len());
    for t in 0..f.facet_patch.len() {
        let own = f.facet_face.get(t).and_then(|&fi| f.faces.get(fi as usize));
        let key = f.facet_face.get(t).and_then(|&fi| keys.get(fi as usize)).copied().unwrap_or(u32::MAX.wrapping_sub(t as u32));
        let k = *slot.entry(key).or_insert_with(|| {
            let sel = own.map(|fa| single.get(&fa.id).map_or(FeatureSel::Face(fa.id), |p| FeatureSel::Patch(*p)));
            let tangent = own.and_then(|fa| band.get(&fa.id)).map(|p| FeatureSel::Patch(*p));
            faces.push(WeldedFace { facets: Vec::new(), sel, tangent });
            (faces.len() - 1) as u32
        });
        if let Some(face) = faces.get_mut(k as usize) {
            face.facets.push(t as u32);
        }
        face_of_facet.push(k);
    }
    (face_of_facet, faces)
}

/// A facet with real area: finite corners and a non-null normal. Slivers
/// (zero-area STL facets, T-junction fillers) bound nothing and so make
/// no feature edge of their own.
fn has_area(tris: &[Triangle], t: u32) -> bool {
    tris.get(t as usize).is_some_and(|t| {
        let n = facet_normal(t);
        let nn = dot(n, n);
        nn.is_finite() && nn > 1e-18
    })
}

/// Is `features.edges[i]` a real model edge (see the module doc)?
fn is_feature_edge(f: &Features, tris: &[Triangle], part: Option<&SourcePartition>, i: usize) -> bool {
    let Some(e) = f.edges.get(i) else { return false };
    let incident = &e.facets[..(e.n_facets.min(3) as usize)];
    let real = incident.iter().filter(|&&t| has_area(tris, t)).count();
    match e.kind {
        EdgeKind::Boundary => real == 1,
        EdgeKind::NonManifold => real >= 2,
        EdgeKind::Degenerate => false, // a flaw, drawn but never a pick
        EdgeKind::Crease => {
            let [t0, t1, _] = e.facets;
            if real < 2 {
                return false; // a sliver's seam
            }
            let root = |t: u32| f.facet_patch.get(t as usize).copied();
            if root(t0) != root(t1) {
                return true; // two welded faces meet here
            }
            let (Some(a), Some(b)) = (tris.get(t0 as usize), tris.get(t1 as usize)) else {
                return false;
            };
            let Some(c) = cos_between(facet_normal(a), facet_normal(b)) else { return false };
            // Two source faces meet here, tangent or not - unless coplanar,
            // as the wire draws it (#6582).
            if c < feature::SOURCE_SPLIT_MAX_COS && part.is_some_and(|p| p.splits(t0 as usize, t1 as usize)) {
                return true;
            }
            // One welded face: a crease only if it really bends.
            c < CREASE_DEG.to_radians().cos()
        }
    }
}

/// The indexes into `features.edges` that are feature edges, ascending:
/// [`FeatureGraph::edges`] for features the caller built from `tris`
/// itself, as the re-import follow (#4215) does: the facets of `features`
/// must stand in the order of `tris`.
#[must_use]
pub fn feature_edges_of(features: &Features, tris: &[Triangle]) -> Vec<u32> {
    feature_edges_in(features, tris, None)
}

/// [`feature_edges_of`] with the facets' source faces (#6582); a partition
/// that does not tile `tris` is no partition.
#[must_use]
pub fn feature_edges_in(features: &Features, tris: &[Triangle], part: Option<&SourcePartition>) -> Vec<u32> {
    let part = tiling(part, tris);
    (0..features.edges.len())
        .filter(|&i| is_feature_edge(features, tris, part, i))
        .filter_map(|i| u32::try_from(i).ok())
        .collect()
}

fn graph_of(features: Arc<Features>, tris: &[Triangle], part: Option<&SourcePartition>) -> FeatureGraph {
    let f = &*features;
    let (face_of_facet, faces) = welded_faces(f);
    let edges: Vec<u32> = feature_edges_in(f, tris, part);
    let sides = tiling(part, tris).map(|p| source_sides(f, &edges, p));

    // Vertex -> incident feature edges.
    let mut incident: HashMap<u32, Vec<u32>> = HashMap::new();
    for &ei in &edges {
        if let Some(e) = f.edges.get(ei as usize) {
            incident.entry(e.a).or_default().push(ei);
            incident.entry(e.b).or_default().push(ei);
        }
    }
    let other_end = |ei: u32, v: u32| -> Option<u32> {
        let e = f.edges.get(ei as usize)?;
        Some(if e.a == v { e.b } else { e.a })
    };
    let vert = |v: u32| f.verts.get(v as usize).copied();

    let mut points: Vec<FeaturePoint> = Vec::new();
    let mut verts: Vec<&u32> = incident.keys().collect();
    verts.sort_unstable();
    for &v in verts {
        let Some(es) = incident.get(&v) else { continue };
        let kind = match es.len() {
            1 => Some(PointKind::End),
            2 => {
                let turn = (|| {
                    let (p, a, b) = (vert(v)?, vert(other_end(es[0], v)?)?, vert(other_end(es[1], v)?)?);
                    // Directions along the run: in from `a`, out to `b`.
                    cos_between(sub(p, a), sub(b, p))
                })();
                // A turn that refuses to measure is shown, not hidden.
                turn.is_none_or(|c| c < TURN_DEG.to_radians().cos()).then_some(PointKind::Turn)
            }
            _ => Some(PointKind::Corner),
        };
        if let (Some(kind), Some(at), Some(id)) = (kind, vert(v), feature::vertex_id(f, v)) {
            points.push(FeaturePoint { vert: v, id, kind, at });
        }
    }

    // Runs between feature points (or closed loops with none) -> arcs.
    let is_point = |v: u32| points.binary_search_by_key(&v, |p| p.vert).is_ok();
    let mut used = vec![false; f.edges.len()];
    let mut arcs = Vec::new();
    let walk = |start_v: u32, start_e: u32, used: &mut Vec<bool>| -> (Vec<u32>, Vec<[f64; 3]>, bool) {
        let mut run = Vec::new();
        let mut pts: Vec<[f64; 3]> = vert(start_v).into_iter().collect();
        let (mut v, mut e) = (start_v, start_e);
        while let Some(flag) = used.get_mut(e as usize) {
            if *flag {
                break;
            }
            *flag = true;
            run.push(e);
            let Some(n) = other_end(e, v) else { break };
            pts.extend(vert(n));
            if n == start_v {
                return (run, pts, true);
            }
            if is_point(n) {
                break;
            }
            let next = incident.get(&n).and_then(|es| es.iter().copied().find(|&x| x != e));
            match next {
                Some(x) => (v, e) = (n, x),
                None => break,
            }
        }
        (run, pts, false)
    };
    let mut starts: Vec<(u32, u32)> = Vec::new();
    for p in &points {
        for &ei in incident.get(&p.vert).map(Vec::as_slice).unwrap_or(&[]) {
            starts.push((p.vert, ei));
        }
    }
    for &ei in &edges {
        if let Some(e) = f.edges.get(ei as usize) {
            starts.push((e.a, ei)); // whatever is left is a closed loop
        }
    }
    for (v, ei) in starts {
        if used.get(ei as usize).copied().unwrap_or(true) {
            continue;
        }
        let (run, pts, closed) = walk(v, ei, &mut used);
        if let Some(arc) = fit_arc(&pts, closed, run) {
            arcs.push(arc);
        }
    }

    FeatureGraph { features, face_of_facet, faces, edges, points, arcs, sides, chains: OnceLock::new(), runs: OnceLock::new() }
}

/// The source faces of each pickable crease inside one welded patch
/// (#6930), ascending by edge as `edges` is (`feature::source_sides`).
fn source_sides(f: &Features, edges: &[u32], p: &SourcePartition) -> Arc<[SourceSides]> {
    feature::source_sides(f, edges, |t| p.face_of(t)).into()
}
