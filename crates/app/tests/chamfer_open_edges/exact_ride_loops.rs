//! #6594 S3a: which picks an exact ride may take. Every picked edge must get
//! its feed, a ride must close, and the proof of one model says nothing of
//! another one that is the stock.
//!
//! Provenance: our own made-up prisms; no vendor material.

use std::sync::Arc;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, feature, Mesh, Point3, Triangle};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::tools::catalog;
use camcraft_app::{model, model_fidelity};
use camcraft_geometry::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFace, BrepFaces, EdgeCurve, FaceSurface};
use camcraft_geometry::face_ranges::FacetRange;
use flecs_ecs::prelude::World;

use super::exact_ride::{chamfered, trace, Doc, H, REFUSAL};
use super::{params, Side, StockShape, CONE};

const CHORD: f64 = 0.012;

/// An upright prism on the anticlockwise convex polygon `rim`, as facets and
/// as its exact face table.
fn prism(rim: &[[f64; 2]]) -> (Mesh, BrepFaces) {
    let n = rim.len();
    let p = |i: usize, z: f64| Point3::new(rim[i % n][0], rim[i % n][1], z);
    let mut faces: Vec<Vec<Triangle>> = vec![
        (1..n - 1).map(|i| Triangle::new(p(0, H), p(i, H), p(i + 1, H))).collect(),
        (1..n - 1).map(|i| Triangle::new(p(0, 0.0), p(i + 1, 0.0), p(i, 0.0))).collect(),
    ];
    faces.extend((0..n).map(|i| vec![Triangle::new(p(i, 0.0), p(i + 1, 0.0), p(i + 1, H)), Triangle::new(p(i, 0.0), p(i + 1, H), p(i, H))]));
    let mut ranges = Vec::new();
    let mut facets = Vec::new();
    for (f, t) in faces.iter().enumerate() {
        let start = facets.len();
        facets.extend(t.iter().copied());
        ranges.push(FacetRange { start, end: facets.len(), face: f as u32 });
    }
    let edges: Vec<BrepEdge> = [(H, 0_u32), (0.0, 1)]
        .into_iter()
        .flat_map(|(z, cap)| (0..n).map(move |i| (z, cap, i)))
        .map(|(z, cap, i)| {
            let ends = [p(i, z), p(i + 1, z)].map(|q| [q.x, q.y, q.z]);
            BrepEdge { curve: EdgeCurve::Line { a: ends[0], b: ends[1] }, faces: vec![cap, 2 + i as u32], seam: false, tolerance: 0.01, gap_mm: Some(0.001), ends }
        })
        .collect();
    let rows = (0..faces.len() as u32)
        .map(|f| BrepFace { surface: FaceSurface::Other, forward: true, edges: (0..edges.len() as u32).filter(|e| edges[*e as usize].faces.contains(&f)).collect(), body: 0 })
        .collect();
    let bodies = vec![BodySpan { kind: BodyKind::Solid, facets: 0..facets.len(), faces: 0..faces.len(), edges: 0..edges.len() }];
    (Mesh::from_facets(facets), BrepFaces { ranges, faces: rows, edges, bodies, chord_mm: CHORD })
}

/// A document with one prism for each polygon ("part", "part2"), in stock of
/// the first one's shape.
fn doc(rims: &[&[[f64; 2]]]) -> Doc {
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    for (i, rim) in rims.iter().enumerate() {
        let (mesh, table) = prism(rim);
        let cmd = ImportModel::from_mesh(if i == 0 { "part" } else { "part2" }, mesh)
            .with_fidelity(Some(CHORD))
            .with_brep_faces(Some(Arc::new(table)));
        h.execute(&w, cmd);
    }
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "part".into() }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog cone");
    h.execute(&w, AddTool::new(&w, CONE, tool).expect("tool"));
    Doc { w, h }
}

/// The chains of the top rim of `model`.
fn top(w: &World, model: &str) -> Vec<GeoSel> {
    let f = model::features_of(w, &model::find_by_name(w, model).expect("model")).expect("features");
    feature::chains(&f)
        .iter()
        .filter(|c| feature::chain_points(&f, c).iter().all(|p| (p[2] - H).abs() < 1e-6))
        .map(|c| GeoSel { entity: model.into(), feature: FeatureSel::Chain(c.id) })
        .collect()
}

fn make(d: &mut Doc, picks: Vec<GeoSel>, p: OpParams) {
    d.h.execute(&d.w, CreateOperation::new(&d.w, "CHM", CONE, SrcRef::Selection(picks), p).expect("create"));
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "CHM").expect("generate"));
}

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];

/// A chamfer 0.004 mm wide: its way through the air is nearer to the edge
/// than the budget, so only the open ride tells it from a good one.
fn hair() -> OpParams {
    let mut p = params();
    if let OpParams::Chamfer2D { width, side, .. } = &mut p {
        (*width, *side) = (0.004, Side::Auto);
    }
    p
}

#[test]
fn open_picks_that_close_into_one_ring_pass_and_an_open_run_never() {
    let mut d = doc(&[&SQUARE]);
    let rim = top(&d.w, "part");
    assert_eq!(rim.len(), 4, "a square rim is four open chains");
    make(&mut d, rim.clone(), hair());
    assert_eq!(d.why().map(|r| r.edges), Ok(4));
    assert_eq!(d.refusal(), None);
    for n in [1, 3] {
        let mut d = doc(&[&SQUARE]);
        make(&mut d, rim[..n].to_vec(), hair());
        assert_eq!(d.why(), Err("a ride does not close on its own start"), "{n} of 4 sides");
        d.keeps("an open run");
    }
}

#[test]
fn an_edge_that_two_picked_loops_share_is_missed_by_name() {
    let (up, down) = ([[0.0, 0.0], [10.0, 0.0], [5.0, 5.0]], [[0.0, 0.0], [5.0, -5.0], [10.0, 0.0]]);
    let apart = down.map(|p| [p[0], p[1] - 10.0]);
    for (second, shared) in [(apart, false), (down, true)] {
        let mut d = doc(&[&up, &second]);
        let picks = [top(&d.w, "part"), top(&d.w, "part2")].concat();
        assert_eq!(picks.len(), 6);
        make(&mut d, picks, trace());
        if shared {
            // The trace merges the loops, and no feed runs along (0, 0) to (10, 0).
            assert_eq!(d.why(), Err("a part of a picked edge has no feed"));
            // Both models are as coarse; the text names the last of them.
            assert_eq!(d.refusal(), Some(REFUSAL.replace("'part'", "'part2'")));
        } else {
            let ridden = d.why().expect("two loops of their own");
            assert_eq!((ridden.edges, ridden.models), (6, vec!["part".to_owned(), "part2".to_owned()]));
            assert_eq!(d.refusal(), None);
        }
    }
}

#[test]
fn the_proof_of_the_picked_model_does_not_speak_for_a_stock_of_another_model() {
    for (chord, refused) in [(None, false), (Some(0.013), true), (Some(0.011), true)] {
        let mut d = chamfered(|_| ());
        let block = cube(Point3::new(-30.0, -10.0, 0.0), Point3::new(30.0, 10.0, H));
        d.h.execute(&d.w, ImportModel::from_mesh("block", block).with_fidelity(chord));
        d.h.execute(&d.w, SetStock::new(&d.w, StockShape::FromModel { source: "block".into() }, Default::default()).expect("stock"));
        d.generate();
        d.why().expect("the ride itself is still proved");
        // Word for word, with the name and the chord of the stock's model.
        let said = chord.map(|c| REFUSAL.replace("'part'", "'block'").replace("0.012", &c.to_string()));
        assert_eq!(d.refusal(), said, "stock chord {chord:?}");
        assert_eq!(d.refusal().is_some(), refused);
    }
}

#[test]
fn a_model_with_the_same_facets_in_another_order_never_reads_a_wrong_face() {
    let mut d = chamfered(|_| ());
    assert_eq!(d.refusal(), None);
    // The same part again, with the walls first: the features can come from a
    // cache that does not look at the order.
    let (mesh, table) = super::exact_ride::plate();
    let caps = table.ranges[2].start;
    let old = mesh.facets.to_vec();
    let facets: Vec<Triangle> = old[caps..].iter().chain(&old[..caps]).copied().collect();
    let shift = |r: &FacetRange| {
        let by = |v: usize| if r.start >= caps { v - caps } else { v + old.len() - caps };
        FacetRange { start: by(r.start), end: by(r.end), face: r.face }
    };
    let ranges: Vec<FacetRange> = table.ranges[2..].iter().chain(&table.ranges[..2]).map(shift).collect();
    let next = camcraft_app::commands::UpdateModel::new(&d.w, "part", Mesh::from_facets(facets)).expect("update").with_brep_faces(Some(Arc::new(BrepFaces { ranges, ..table })));
    d.h.execute(&d.w, next);
    let part = model::find_by_name(&d.w, "part").expect("part");
    model_fidelity::set_with_reason(&d.w, &part, Some(CHORD), false, camcraft_app::schema::CoarseCause::General);
    d.generate();
    // Either the right features (it passes) or the named reason, never a face
    // read from an old number.
    let why = d.why();
    assert!(why.is_ok() || why == Err("the facets beside the chain are in another order than the face table"), "{why:?}");
}

#[test]
fn a_trace_that_stops_over_its_bottom_is_not_whole() {
    let mut d = doc(&[&SQUARE]);
    let rim = top(&d.w, "part");
    let mut p = trace();
    if let OpParams::Trace { bottom_z, .. } = &mut p {
        *bottom_z = Height::fixed(H - 1.0);
    }
    make(&mut d, rim, p);
    d.why().expect("two levels");
    let op = model::find_by_name(&d.w, "CHM").expect("op");
    let t = model::toolpath_of(&d.w, &op).expect("path");
    let mut path = t.path;
    // Only the moves down to the first level.
    let last = path.moves.iter().rposition(|m| m.feed.is_some() && (m.to.z - (H - 0.5)).abs() < 1e-9).expect("a first level");
    path.moves.truncate(last + 1);
    op.entity_view(&d.w).set(camcraft_app::schema::Toolpath::new(path, t.warnings));
    assert_eq!(d.why(), Err("the last level of the operation has no ride"));
    d.keeps("a level is gone");
}
