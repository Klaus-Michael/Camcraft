//! #8522: selecting all edge chains on a model walks the model's edge chains
//! at most once, never once per pick, and keeps exact validation and refusal
//! parity across valid and invalid picks.
//!
//! Gate map: covers geometry::feature::runs (chain_index_in),
//! app::model::chain_memo (chain_index_in, resolve_chain_in), and
//! app::commands::operation::geometry (SetOperationGeometry batch validation).

use camcraft_app::commands::CommandError;

use super::*;

#[test]
fn select_all_edges_walks_the_model_chains_once() {
    let (world, mut h) = grid_doc(4, OpType::Contour);
    let edges = pick::all_pickable(&world, PickKinds::EDGES, |_| false);
    assert!(edges.len() >= 100, "a 4x4 pocket grid has many edge picks: {}", edges.len());

    let before = model::chain_walks();
    let cmd = SetOperationGeometry::new(&world, "Grid1", edges.clone())
        .expect("all grid edges are valid contour picks");
    let first_walks = model::chain_walks() - before;
    assert_eq!(first_walks, 1, "one walk indexes every edge chain of the model");

    // Apply, undo, and redo preserve the selection cleanly.
    h.execute(&world, cmd);
    let op = model::find_by_name(&world, "Grid1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("Grid1");
    assert_eq!(op.src, SrcRef::Selection(edges.clone()));
    assert!(h.undo(&world));
    assert!(h.redo(&world));
    let op = model::find_by_name(&world, "Grid1")
        .and_then(|e| model::operation_of(&world, &e))
        .expect("Grid1");
    assert_eq!(op.src, SrcRef::Selection(edges.clone()));

    // A second command build and a PickFilter pass over all edges reuse the
    // memoized index with zero additional walks.
    let before = model::chain_walks();
    assert!(SetOperationGeometry::new(&world, "Grid1", edges.clone()).is_ok());
    let filter = SetOperationGeometry::pick_filter(&world, "Grid1").expect("filter");
    assert!(edges.iter().all(|g| filter.accepts(&world, g)));
    assert_eq!(model::chain_walks() - before, 0, "subsequent passes reuse the chain index");
}

#[test]
fn select_all_source_face_edges_walks_once() {
    let world = ring_doc(OpType::Contour);
    let edges = pick::all_pickable(&world, PickKinds::EDGES, |_| false);
    assert!(edges.len() >= SIDES, "ring has at least {SIDES} edges: {}", edges.len());

    let before = model::chain_walks();
    assert!(SetOperationGeometry::new(&world, "Op1", edges).is_ok());
    assert_eq!(model::chain_walks() - before, 1, "source-sided edges walk once");
}

#[test]
fn batch_validation_keeps_refusal_parity() {
    let (world, _h) = grid_doc(2, OpType::Contour);
    let mut edges = pick::all_pickable(&world, PickKinds::EDGES, |_| false);
    assert!(edges.len() >= 20);

    // An unknown chain id among valid picks is refused as Invalid.
    edges.push(GeoSel { entity: "grid".into(), feature: FeatureSel::Chain(u64::MAX) });
    assert!(matches!(
        SetOperationGeometry::new(&world, "Grid1", edges.clone()),
        Err(CommandError::Invalid(ref msg)) if msg.contains("not in the model")
    ));

    // An unknown entity is refused as NotFound.
    edges.pop();
    edges.push(GeoSel { entity: "no_such_body".into(), feature: FeatureSel::Chain(1) });
    assert!(matches!(
        SetOperationGeometry::new(&world, "Grid1", edges.clone()),
        Err(CommandError::NotFound(ref name)) if name == "no_such_body"
    ));

    // An empty entity name is refused as Invalid.
    edges.pop();
    edges.push(GeoSel { entity: String::new(), feature: FeatureSel::Chain(1) });
    assert!(matches!(
        SetOperationGeometry::new(&world, "Grid1", edges.clone()),
        Err(CommandError::Invalid(ref msg)) if msg.contains("names no entity")
    ));

    // A sketch feature on a solid model is refused as Invalid.
    edges.pop();
    edges.push(GeoSel { entity: "grid".into(), feature: FeatureSel::SketchLayer("0".into()) });
    assert!(matches!(
        SetOperationGeometry::new(&world, "Grid1", edges),
        Err(CommandError::Invalid(ref msg)) if msg.contains("not a DXF profile")
    ));
}
