//! #6930: a shallow crease that only the source-face partition (#6582)
//! makes a pick - its bend stays under the weld's 40 degrees, so both sides
//! weld into one patch - still picks as ONE edge, and a pick of it
//! resolves whole through the world. Refusals: a seam inside one source
//! face, a third source line (a branch), a real corner and a degenerate
//! band never join.
//!
//! Gate map: covers geometry::feature::chains_in (the source arm of
//! `feature/g1_seam.rs`), app::pick::feature_graph (`FeatureGraph::sides`)
//! and app::pick::sided_chain, through the parent test binary.

use std::collections::HashSet;
use std::sync::Arc;

use camcraft_app::commands::{History, ImportModel};
use camcraft_app::geometry::Mesh;
use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{self, SourcePartition, feature_chains, feature_graph_in};
use camcraft_app::world::new_world;

use super::gentle_ring::ring_faces;
use super::*;

/// The chains of `g` that hold one of `edges`.
fn chains_holding(g: &FeatureGraph, edges: &[u32]) -> HashSet<usize> {
    edges.iter().filter_map(|e| g.chains().iter().position(|c| c.edges.contains(e))).collect()
}

/// The reviewer's first probe: a 24-sided ring whose corner bend stays
/// under 40 degrees everywhere, one source face a side.
#[test]
fn a_shallow_source_face_ring_picks_each_corner_whole() {
    let n = 24;
    let tris = gentle_ring(n, 0.5);
    assert_eq!(tris.len(), n * 126);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&ring_faces(n))));
    let corners = corner_pieces(&g);
    assert_eq!(corners.len(), 6 * n, "all six chords of each corner pick");
    assert!(corners.iter().all(|&i| !g.features.edges[i as usize].sharp), "every corner bend stays under 40 degrees");
    let pieces = split_pieces(&g);
    assert!(pieces.is_empty(), "tangent pieces of one corner pick apart: {} pairs", pieces.len());
    assert_eq!(chains_holding(&g, &corners).len(), n, "one pick per corner");
    let picks: Vec<_> = feature_chains(&g).into_iter().filter(|c| c.edges.iter().any(|e| corners.contains(e))).collect();
    assert_eq!(picks.len(), n, "each corner chain is a pickable feature chain");
    assert!(picks.iter().all(|c| c.edges.len() == 6), "each keeps its six chords");
    // Without the source faces none of these creases is a pick.
    assert!(corner_pieces(&feature_graph(&tris)).is_empty());
}

/// Facet -> source face of [`band_rising`]: the wall facets (the first two
/// of each segment) face 0, the upper ones `upper(segment)`.
fn band_faces(segments: usize, upper: impl Fn(usize) -> u32) -> Vec<u32> {
    (0..segments * 4).map(|t| if t % 4 < 2 { 0 } else { upper(t / 4) }).collect()
}

/// The rim pieces (z = 5) of each chain of `g` that holds one.
fn rim_chains(g: &FeatureGraph) -> Vec<Vec<u32>> {
    let rim = rim_at(g, 5.0);
    let mut out: Vec<Vec<u32>> = g
        .chains()
        .iter()
        .map(|c| c.edges.iter().copied().filter(|e| rim.contains(e)).collect::<Vec<u32>>())
        .filter(|c| !c.is_empty())
        .collect();
    out.sort();
    out
}

/// A quarter circle of radius 20 in 12 chords.
fn quarter() -> Vec<[f64; 2]> {
    (0..=12)
        .map(|i| {
            let t = (i as f64) * std::f64::consts::FRAC_PI_2 / 12.0;
            [20.0 * t.cos(), 20.0 * t.sin()]
        })
        .collect()
}

/// The reviewer's second probe: an 18.4 degree band of two source faces.
#[test]
fn a_shallow_source_face_band_chains_as_one_edge() {
    let tris = band_rising(&quarter(), 3.0);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&band_faces(12, |_| 1))));
    let rim = rim_at(&g, 5.0);
    assert_eq!(rim.len(), 12, "each chord of the source line picks");
    assert!(rim.iter().all(|&i| !g.features.edges[i as usize].sharp), "the bend stays under 40 degrees");
    let chains = rim_chains(&g);
    assert_eq!(chains.len(), 1, "one edge, not {} pieces: {chains:?}", chains.len());
    assert_eq!(chains[0].len(), 12, "the joined edge keeps every chord");
    assert!(split_pieces(&g).is_empty());
}

#[test]
fn a_shallow_seam_inside_one_source_face_is_no_pick() {
    let tris = band_rising(&quarter(), 3.0);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&band_faces(12, |_| 0))));
    assert!(rim_at(&g, 5.0).is_empty(), "a smooth seam inside one source face never picks");
    let rim: Vec<u32> = (0..g.features.edges.len() as u32)
        .filter(|&i| {
            let e = g.features.edges[i as usize];
            (g.features.verts[e.a as usize][2] - 5.0).abs() < 1e-9 && (g.features.verts[e.b as usize][2] - 5.0).abs() < 1e-9
        })
        .collect();
    assert!(
        feature_chains(&g).iter().all(|c| !c.edges.iter().any(|e| rim.contains(e))),
        "no pickable chain runs along the seam"
    );
}

#[test]
fn a_third_source_face_makes_a_corner_on_the_shallow_line() {
    // The upper strip is two source faces from segment 6 on: three source
    // lines meet at that rim point, and the two rim halves bound other
    // source faces.
    let tris = band_rising(&quarter(), 3.0);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&band_faces(12, |s| if s < 6 { 1 } else { 2 }))));
    let chains = rim_chains(&g);
    assert_eq!(chains.len(), 2, "the branch splits the line: {chains:?}");
    assert!(chains.iter().all(|c| c.len() == 6), "each half is one edge of six pieces: {chains:?}");
}

#[test]
fn a_sharp_corner_of_a_shallow_source_line_still_splits() {
    let path = [[0.0, 30.0], [0.0, 20.0], [0.0, 10.0], [0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [30.0, 0.0]];
    let tris = band_rising(&path, 3.0);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&band_faces(6, |_| 1))));
    let chains = rim_chains(&g);
    assert_eq!(chains.len(), 2, "the corner splits the line: {chains:?}");
    assert!(chains.iter().all(|c| c.len() == 3), "each leg is one edge of three pieces: {chains:?}");
}

#[test]
fn a_degenerate_shallow_band_with_source_faces_never_panics() {
    let path = [[0.0, 0.0], [0.0, 0.0], [10.0, 0.0], [10.0, f64::NAN], [20.0, 0.0]];
    let tris = band_rising(&path, 3.0);
    let g = feature_graph_in(&tris, Some(&SourcePartition::of_tri_face(&band_faces(4, |_| 1))));
    let _ = g.chains();
    let _ = g.runs();
}

/// The pick a click stores on the ring is the joined corner's id: every
/// resolver with the world finds it whole, and a page accepts it.
#[test]
fn a_joined_source_corner_pick_resolves_whole_through_the_world() {
    let n = 24;
    let names = (0..n + 2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    let record = SourceFaces::from_tri_face(&ring_faces(n), names).expect("every face is named");
    let mesh = Mesh { facets: gentle_ring(n, 0.5).into(), solids: Arc::from(Vec::new()) };
    let cmd = ImportModel::from_mesh("part", mesh).with_source_faces(Some(Arc::new(record)));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, cmd);
    let g = pick::graph_of(&world, "part").expect("the part has a graph");
    let corner = corner_pieces(&g).first().copied().expect("a corner picks");
    let chain = g.chains().iter().find(|c| c.edges.contains(&corner)).expect("its chain").clone();
    assert_eq!(chain.edges.len(), 6, "the corner is one chain of six chords");
    let e = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &e).expect("features");
    let got = pick::resolve_chain_of(&world, &e, &features, chain.id).expect("the pick resolves");
    assert_eq!(got.edges, chain.edges, "it resolves to the whole corner");
    let sel = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(chain.id) };
    assert_eq!(pick::check_pickable(&world, &sel), Ok(()));
    // The id needs the source sides: the features alone never hold it.
    assert!(model::resolve_chain(&features, chain.id).is_none());
}
