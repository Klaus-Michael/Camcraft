//! #8522: selecting all edge chains on a model walks the model's edge chains
//! at most once, never once per pick, and keeps exact validation and refusal
//! parity across valid and invalid picks.
//!
//! Gate map: covers geometry::feature::runs (chain_index_in),
//! app::model::chain_memo (chain_index_in, resolve_chain_in), and
//! app::commands::operation::geometry (SetOperationGeometry batch validation).

use camcraft_app::commands::{CommandError, CreateGeometry};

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
    let edges = pick::all_pickable(&world, PickKinds::EDGES, |_| false);
    assert!(edges.len() >= 20);

    // Valid picks succeed in both SetOperationGeometry (batch BodyPicks::check)
    // and CreateGeometry (single valid_pick).
    assert!(SetOperationGeometry::new(&world, "Grid1", edges.clone()).is_ok());
    assert!(CreateGeometry::new(&world, None, &edges).is_ok());

    type Check = fn(&CommandError) -> bool;
    let cases: [(&str, GeoSel, Check); 5] = [
        (
            "unknown chain id",
            GeoSel { entity: "grid".into(), feature: FeatureSel::Chain(u64::MAX) },
            |e| matches!(e, CommandError::Invalid(msg) if msg.contains("not in the model")),
        ),
        (
            "unknown entity",
            GeoSel { entity: "no_such_body".into(), feature: FeatureSel::Chain(1) },
            |e| matches!(e, CommandError::NotFound(name) if name == "no_such_body"),
        ),
        (
            "empty entity name",
            GeoSel { entity: String::new(), feature: FeatureSel::Chain(1) },
            |e| matches!(e, CommandError::Invalid(msg) if msg.contains("names no entity")),
        ),
        (
            "entity with no geometry",
            GeoSel { entity: "Grid1".into(), feature: FeatureSel::Chain(1) },
            |e| matches!(e, CommandError::Invalid(msg) if msg.contains("has no geometry to select from")),
        ),
        (
            "sketch feature on solid model",
            GeoSel { entity: "grid".into(), feature: FeatureSel::SketchLayer("0".into()) },
            |e| matches!(e, CommandError::Invalid(msg) if msg.contains("not a DXF profile")),
        ),
    ];

    for (label, bad, check) in cases {
        let mut batch = edges.clone();
        batch.push(bad.clone());
        let batch_err = SetOperationGeometry::new(&world, "Grid1", batch)
            .err()
            .unwrap_or_else(|| panic!("{label}: batch command must refuse"));
        let single_err = CreateGeometry::new(&world, None, &[bad])
            .err()
            .unwrap_or_else(|| panic!("{label}: shared geometry command must refuse"));
        assert!(check(&batch_err), "{label}: unexpected batch error: {batch_err:?}");
        assert!(check(&single_err), "{label}: unexpected single error: {single_err:?}");
        assert_eq!(
            batch_err.to_string(),
            single_err.to_string(),
            "{label}: batch and single pick validation must produce identical refusal text"
        );
    }
}
