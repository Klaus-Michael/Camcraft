//! #6582 review: what a click on a tangent source seam stores. Every tangent
//! seam of `filleted_block` (STEP and `.sc`), in every edge unit, stores a
//! selection that `check_pickable` accepts and that the names table names:
//! a unit that would run on into the facet seams of a fan falls back to
//! the next narrower one (Chain, Run, Segment). A unit that is already a
//! feature chain keeps its id, with a record or without one. Two coplanar
//! source faces (a split cap), or two a lattice step from coplanar, meet on
//! no edge, as the wire draws them.
//! Provenance: our own pins over our own fixtures; no vendor material.
//!
//! #6930: a shallow source line (its pieces joined on the source sides)
//! is one pick that an operation keeps and a re-import follows.
//!
//! Gate map (#6582): covers app::pick::feature_sel (edge_selection),
//! app::pick::names (feature_names_of), app::pick::feature_graph.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::feature::NameKind;
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::pick::{self, EdgeUnit, FeaturePick, PickTarget, check_pickable, selection_of};
use flecs_ecs::prelude::World;

use super::source_face_edges::{TOOL, contour_params, cylinder_with, graph, import, seams_of, world_with, z_span};

const UNITS: [EdgeUnit; 3] = [EdgeUnit::Chain, EdgeUnit::Run, EdgeUnit::Segment];

/// What a pick of topology edge `edge` stores in `unit`.
fn stored(world: &World, edge: u32, unit: EdgeUnit) -> Option<FeatureSel> {
    let pick = FeaturePick { entity: "part".into(), target: PickTarget::Edge { edge }, at: [0.0; 3], surface: None };
    selection_of(&graph(world), &pick, unit)
}

#[test]
fn every_tangent_seam_in_every_unit_stores_a_pickable_named_selection() {
    for file in ["filleted_block.step", "filleted_block.sc"] {
        let (world, _h) = world_with(import(file));
        let e = model::find_by_name(&world, "part").expect("part");
        let names = pick::feature_names_of(&world, &e).expect("names");
        let mut bad = Vec::new();
        for seam in seams_of(&world) {
            for unit in UNITS {
                let Some(FeatureSel::Chain(id)) = stored(&world, seam, unit) else {
                    bad.push(format!("{seam} {unit:?}: no chain"));
                    continue;
                };
                let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(id) };
                if let Err(why) = check_pickable(&world, &pick) {
                    bad.push(format!("{seam} {unit:?}: {why}"));
                }
                if names.get(NameKind::Chain, id).is_none() {
                    bad.push(format!("{seam} {unit:?}: unnamed"));
                }
            }
        }
        assert!(bad.is_empty(), "{file}: {} bad picks, first {:?}", bad.len(), bad.first());
    }
}

#[test]
fn a_unit_that_is_already_a_feature_chain_keeps_its_id() {
    let step = import("filleted_block.step");
    let bare = ImportModel::from_mesh("part", step.mesh().clone());
    for cmd in [step, import("filleted_block.sc"), bare] {
        let (world, _h) = world_with(cmd);
        let g = graph(&world);
        for &edge in &g.edges {
            for (unit, list) in [(EdgeUnit::Chain, g.chains()), (EdgeUnit::Run, g.runs())] {
                let Some(c) = list.iter().find(|c| c.edges.contains(&edge)) else { continue };
                if pick::is_feature_chain(&g, c) {
                    assert_eq!(stored(&world, edge, unit), Some(FeatureSel::Chain(c.id)), "edge {edge} {unit:?}");
                }
            }
        }
    }
}

#[test]
fn two_coplanar_source_faces_meet_on_no_edge() {
    let (world, _h) = world_with(cylinder_with(false, true));
    assert_eq!(graph(&world).edges.len(), 96, "a cap split in two coplanar halves adds no edge to the two rims");
}

/// A 100 mm square of two source faces, its far corner lifted by `lift` mm.
fn square(lift: f64) -> ImportModel {
    use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let tris = vec![
        Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 0.0, 0.0), p(100.0, 100.0, 0.0)),
        Triangle::new(p(0.0, 0.0, 0.0), p(100.0, 100.0, 0.0), p(0.0, 100.0, lift)),
    ];
    let names = (0..2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    ImportModel::from_mesh("part", Mesh::from_facets(tris))
        .with_source_faces(SourceFaces::from_tri_face(&[0, 1], names).map(std::sync::Arc::new))
}

#[test]
fn a_seam_between_two_near_coplanar_source_faces_is_no_edge_but_a_shallow_bend_is() {
    // One lattice step (1 um) over 141 mm: two planes to the topology, so a
    // topology edge, but coplanar to the split rule - as the wire draws it.
    let (flat, _h) = world_with(square(0.001));
    assert_eq!(graph(&flat).features.edges.len(), 5, "the topology has the seam");
    assert_eq!(graph(&flat).edges.len(), 4, "the outline only");
    let (bent, _h2) = world_with(square(5.0));
    assert_eq!(graph(&bent).edges.len(), 5, "a 3-degree bend between two source faces is an edge");
}

/// "part": a wall (z 0..5) under a strip that rises 3 mm over 1 mm in,
/// along a quarter circle of `n` chords - an 18.4 degree bend, so wall and
/// strip weld into one patch - with the wall and the strip two source faces.
fn shallow_band(n: usize) -> ImportModel {
    use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    let at = |i: usize, r: f64, z: f64| {
        let t = (i as f64) * std::f64::consts::FRAC_PI_2 / (n as f64);
        Point3::new(r * t.cos(), r * t.sin(), z)
    };
    let (mut tris, mut faces) = (Vec::new(), Vec::new());
    for i in 0..n {
        let (a0, a1, b0, b1) = (at(i, 20.0, 0.0), at(i + 1, 20.0, 0.0), at(i, 20.0, 5.0), at(i + 1, 20.0, 5.0));
        let (c0, c1) = (at(i, 19.0, 8.0), at(i + 1, 19.0, 8.0));
        tris.extend([Triangle::new(a0, a1, b1), Triangle::new(a0, b1, b0), Triangle::new(b0, b1, c1), Triangle::new(b0, c1, c0)]);
        faces.extend([0, 0, 1, 1]);
    }
    let names = (0..2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    let record = SourceFaces::from_tri_face(&faces, names).expect("every face is named");
    ImportModel::from_mesh("part", Mesh::from_facets(tris)).with_source_faces(Some(std::sync::Arc::new(record)))
}

/// #6930: the joined shallow source line is one pick; an operation takes
/// it, and a re-import 5% wider follows it by its face names.
#[test]
fn a_joined_shallow_source_line_pick_follows_a_reimport() {
    use camcraft_app::commands::{AddTool, CreateOperation, SetStock, UpdateModel};
    use camcraft_app::geometry::{Mesh, Point3, Triangle};
    use camcraft_app::operation::SrcRef;
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::catalog;
    let n = 12;
    let (world, mut h) = world_with(shallow_band(n));
    let g = graph(&world);
    let at_5 = |e: &u32| {
        let te = g.features.edges[*e as usize];
        [te.a, te.b].iter().all(|&v| (g.features.verts[v as usize][2] - 5.0).abs() < 1e-9)
    };
    let line = pick::feature_chains(&g).into_iter().find(|c| c.edges.iter().all(at_5)).expect("the source line picks");
    assert_eq!(line.edges.len(), n, "the source line is one chain");
    let sel = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(line.id) };
    assert_eq!(check_pickable(&world, &sel), Ok(()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let (lo, hi) = z_span(&world);
    let create = CreateOperation::new(&world, "C", TOOL, SrcRef::Selection(vec![sel]), contour_params(lo, hi));
    h.execute(&world, create.expect("the operation takes the joined pick"));
    let rec = model::find_by_name(&world, "part").and_then(|e| camcraft_app::source_faces::of(&world, &e)).expect("rec");
    // 5% wider: the line's shape and id change, its face names stay.
    let up = |p: Point3| Point3::new(p.x * 1.05, p.y * 1.05, p.z);
    let tris = model::find_by_name(&world, "part").and_then(|e| model::facets_of(&world, &e)).expect("facets");
    let moved = Mesh::from_facets(tris.iter().map(|t| Triangle::new(up(t.a), up(t.b), up(t.c))).collect());
    let upd = UpdateModel::new(&world, "part", moved).expect("an update").with_source_faces(Some(rec));
    let report = upd.follow_report().clone();
    assert!(report.lost.is_empty(), "{:?}", report.lost);
    assert_eq!(report.followed.len(), 1, "the joined pick follows: {:?}", report.followed);
}
