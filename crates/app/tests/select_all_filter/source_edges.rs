//! #7693 with #6930: an edge that only the source faces join into one chain
//! gets the verdict of a build too. The build resolves such a chain with the
//! source sides of the body; a filter that reads the mesh alone never finds
//! its id and drops an edge that the build takes.
//!
//! Gate map: covers app::commands::operation::pick_filter (the source sides
//! of a body) and app::operation::pick_door (the chain arm), through the
//! parent test binary.

use std::sync::Arc;

use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};

use super::*;

#[path = "edge_chain_walks.rs"]
mod edge_chain_walks;

#[path = "../feature_edge_g1_join/gentle_ring.rs"]
mod gentle_ring;

/// The sides of the ring. Each of its corners bends by less than the weld
/// angle, so the mesh alone makes a corner no edge.
const SIDES: usize = 24;

/// A document with the ring, its face record and `kind`'s operation.
fn ring_doc(kind: OpType) -> World {
    let names = (0..SIDES + 2).map(|f| FaceName { name: format!("F{f}"), verified: true, former: None }).collect();
    let record = SourceFaces::from_tri_face(&gentle_ring::ring_faces(SIDES), names).expect("each face has a name");
    let part = ImportModel::from_mesh("ring", Mesh::from_facets(gentle_ring::gentle_ring(SIDES, 0.5)))
        .with_source_faces(Some(Arc::new(record)));
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, part);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let stock = StockShape::Box { dx: 220.0, dy: 220.0, dz: 90.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    let op = CreateOperation::new(&world, "Op1", TOOL, SrcRef::Stock, params_of(kind));
    h.execute(&world, op.expect("create the operation"));
    world
}

/// How many of `picks` the mesh alone does not resolve.
fn joined(world: &World, picks: &[GeoSel]) -> usize {
    let entity = model::find_by_name(world, "ring").expect("the body");
    let features = model::features_of(world, &entity).expect("its features");
    picks
        .iter()
        .filter(|g| matches!(g.feature, FeatureSel::Chain(id) if model::resolve_chain(&features, id).is_none()))
        .count()
}

/// Select all keeps each corner of the ring, as a build of that corner does.
/// 2D Pocket has a pick door, which resolves the chain one more time; 2D
/// Contour has none.
#[test]
fn a_source_face_edge_gets_the_verdict_a_build_gives_it() {
    for kind in [OpType::Contour, OpType::Pocket] {
        let world = ring_doc(kind);
        let (kept, dropped) = agreed(&world, PickKinds::EDGES, &format!("{kind}"));
        assert_eq!((joined(&world, &kept), joined(&world, &dropped)), (SIDES, 0), "{kind}: one pick for each corner");
    }
}
