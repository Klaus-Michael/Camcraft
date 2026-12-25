//! #6582: the viewport wire draws the boundary between two source faces of
//! an import, also where they are tangent, and exactly the seams the pick
//! graph adds for them, never one between coplanar source faces; a model
//! with no record, or a record of other facets, draws today's wire.
//! Gate map: ui::viewport::upload (feature_edges), ui::egui_app::world
//! (collect_parts).
//! Provenance: our own pins over `testdata/models/filleted_block.step`.

use std::path::Path;

use camcraft_app::commands::ImportModel;
use camcraft_app::pick;

use super::feature_edges;
use crate::egui_app::world;
use crate::state::State;

fn imported(cmd: ImportModel) -> State {
    let mut state = State::new();
    state.history.execute(&state.world, cmd.renamed("part"));
    state
}

fn step() -> ImportModel {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/filleted_block.step");
    ImportModel::new(&path).expect("filleted_block.step imports")
}

/// Wire edges of the scene's one model part: with its source faces, and
/// without them.
fn wire(state: &State) -> (usize, usize, bool) {
    let scene = world::collect(state);
    let part = scene.parts.iter().find(|p| !p.stock && !p.fill && !p.verts.is_empty()).expect("the model part");
    let with = feature_edges(&part.verts, part.source.as_ref()).len() / 2;
    let bare = feature_edges(&part.verts, None).len() / 2;
    (with, bare, part.source.is_some())
}

#[test]
fn a_step_model_draws_the_tangent_seams_its_pick_graph_adds() {
    let state = imported(step());
    let (with, bare, sourced) = wire(&state);
    assert!(sourced, "the model part carries its B-rep faces");
    let g = pick::graph_of(&state.world, "part").expect("graph");
    let e = camcraft_app::model::find_by_name(&state.world, "part").expect("part");
    let tris = camcraft_app::model::facets_of(&state.world, &e).expect("facets");
    let plain = pick::feature_graph(&tris);
    assert!(with > bare, "the fillet's tangent boundaries draw: {with} vs {bare}");
    assert_eq!(with - bare, g.edges.len() - plain.edges.len(), "the wire adds the seams the pick adds, no more");
}

#[test]
fn the_same_mesh_with_no_record_draws_todays_wire() {
    let mesh = step().mesh().clone();
    let state = imported(ImportModel::from_mesh("part", mesh));
    let (with, bare, sourced) = wire(&state);
    assert!(!sourced, "a mesh handed in has no source faces");
    assert_eq!(with, bare);
}

/// Two triangles over the unit square, the second lifted at its far
/// corner by `lift` (0: coplanar), each its own source face.
fn two_faces(lift: f32) -> (Vec<[f32; 3]>, pick::SourcePartition) {
    let verts = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, lift]];
    (verts, pick::SourcePartition::of_tri_face(&[0, 1]))
}

#[test]
fn the_wire_skips_a_seam_between_coplanar_source_faces() {
    let (flat, part) = two_faces(0.0);
    assert_eq!(feature_edges(&flat, Some(&part)).len() / 2, 4, "the outline only, as the pick graph has no edge there");
    let (bent, part) = two_faces(0.1);
    assert_eq!(feature_edges(&bent, Some(&part)).len() / 2, 5, "a shallow bend between two source faces draws");
    assert_eq!(feature_edges(&bent, None).len() / 2, 4, "and stays hidden without the record");
}

#[test]
fn a_record_that_does_not_tile_the_part_draws_todays_wire() {
    let state = imported(step());
    let scene = world::collect(&state);
    let part = scene.parts.iter().find(|p| p.source.is_some()).expect("the model part");
    // One facet short, and a new face for every facet: it would split each seam.
    let n = u32::try_from(part.verts.len() / 3 - 1).expect("facet count");
    let other = pick::SourcePartition::of_tri_face(&(0..n).collect::<Vec<u32>>());
    assert_eq!(feature_edges(&part.verts, Some(&other)), feature_edges(&part.verts, None));
}
