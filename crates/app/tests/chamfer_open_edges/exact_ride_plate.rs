//! #6594 S3a: the interface plate of the repository, read from its STEP file.
//! It lands at reduced fidelity, and the measured gaps of its edges leave
//! room for a ride: the outline at Z15 posts as a 2D Chamfer and as a Trace,
//! and one rim of diameter 5.5 posts as a Chamfer.
//!
//! Provenance: `testdata/models/plate/interface_plate_y.step`, our own test
//! part; no vendor material.

use std::sync::{Arc, OnceLock};

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{feature, Mesh};
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::tools::catalog;
use camcraft_app::{model, model_fidelity, posting};
use camcraft_geometry::brep_faces::BrepFaces;

use super::exact_ride::{trace, Doc};
use super::{params, Side, StockShape, CONE};

const TOP: f64 = 15.0;

/// What the reader makes of the file: it takes half a minute, so the tests
/// share one reading.
type Read = (Mesh, Option<f64>, bool, Option<Arc<BrepFaces>>);
static READ: OnceLock<Read> = OnceLock::new();

fn plate() -> Doc {
    let (mesh, chord, file_tolerance, faces) = READ.get_or_init(|| {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
        let read = ImportModel::new(&file).expect("the plate reads");
        (read.mesh().clone(), read.coarse_mm(), read.file_tolerance(), read.brep_faces())
    });
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    let cmd = ImportModel::from_mesh("part", mesh.clone())
        .with_fidelity(*chord)
        .with_file_tolerance(*file_tolerance)
        .with_brep_faces(faces.clone());
    h.execute(&w, cmd);
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "part".into() }, Default::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == CONE).map(|(_, t)| t).expect("catalog cone");
    h.execute(&w, AddTool::new(&w, CONE, tool).expect("tool"));
    Doc { w, h }
}

/// The level chains at Z15: each with its box in plan view.
fn chains(d: &Doc) -> Vec<(GeoSel, bool, [f64; 4])> {
    let f = model::features_of(&d.w, &model::find_by_name(&d.w, "part").expect("part")).expect("features");
    feature::chains(&f)
        .iter()
        .map(|c| (c, feature::chain_points(&f, c)))
        .filter(|(_, p)| p.iter().all(|q| (q[2] - TOP).abs() < 1e-6))
        .map(|(c, p)| {
            let b = p.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |m, q| [m[0].min(q[0]), m[1].min(q[1]), m[2].max(q[0]), m[3].max(q[1])]);
            (GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) }, c.closed, b)
        })
        .collect()
}

fn chamfer() -> OpParams {
    let mut p = params();
    if let OpParams::Chamfer2D { top_z, side, width, clearance_z, retract_z, .. } = &mut p {
        (*top_z, *side, *width) = (Height::fixed(TOP), Side::Auto, 0.3);
        (*clearance_z, *retract_z) = (Height::fixed(40.0), Some(Height::fixed(30.0)));
    }
    p
}

fn ride() -> OpParams {
    let mut p = trace();
    if let OpParams::Trace { top_z, bottom_z, clearance_z, retract_z, .. } = &mut p {
        (*top_z, *bottom_z) = (Height::fixed(TOP), Height::fixed(TOP - 0.3));
        (*clearance_z, *retract_z) = (Height::fixed(40.0), Some(Height::fixed(30.0)));
    }
    p
}

/// The four lines of the outline.
fn outline(d: &Doc) -> Vec<GeoSel> {
    let on = |a: f64, b: f64, side: f64| (a.abs() < 1e-6 && b.abs() < 1e-6) || ((a - side).abs() < 1e-6 && (b - side).abs() < 1e-6);
    let out: Vec<GeoSel> = chains(d).into_iter().filter(|(_, closed, b)| !closed && (on(b[0], b[2], 44.0) || on(b[1], b[3], 179.0))).map(|(g, ..)| g).collect();
    assert_eq!(out.len(), 4, "the outline is four lines");
    out
}

/// Generates `p` on `picks` and posts it: the gate and the post take it.
fn posts(mut d: Doc, picks: Vec<GeoSel>, p: OpParams) {
    let part = model::find_by_name(&d.w, "part").expect("part");
    assert!(model_fidelity::chord_of(&d.w, &part).is_some_and(|c| c > 0.01), "the plate lands at reduced fidelity");
    d.h.execute(&d.w, CreateOperation::new(&d.w, "CHM", CONE, SrcRef::Selection(picks), p).expect("create"));
    d.h.execute(&d.w, GenerateOperation::new(&d.w, "CHM").expect("generate"));
    let ridden = d.why().expect("proved");
    assert!(ridden.within_mm < 0.003, "{ridden:?}");
    assert_eq!(d.refusal(), None);
    let posted = posting::post_setup_unwritten(&d.w).expect("posts");
    assert!(posted.program.to_uppercase().contains("EXACT EDGES: CHM RIDES"), "{}", posted.program);
}

#[test]
fn the_outline_of_the_interface_plate_posts_as_a_chamfer() {
    let d = plate();
    let picks = outline(&d);
    posts(d, picks, chamfer());
}

#[test]
fn the_outline_of_the_interface_plate_posts_as_a_trace() {
    let d = plate();
    let picks = outline(&d);
    posts(d, picks, ride());
}

#[test]
fn a_rim_of_diameter_5_5_of_the_interface_plate_posts_as_a_chamfer() {
    let d = plate();
    let round = |b: &[f64; 4]| (b[2] - b[0] - 5.5).abs() < 0.05 && (b[3] - b[1] - 5.5).abs() < 0.05;
    let rim = chains(&d).into_iter().find(|(_, closed, b)| *closed && round(b)).map(|(g, ..)| g).expect("a rim of diameter 5.5");
    posts(d, vec![rim], chamfer());
}
