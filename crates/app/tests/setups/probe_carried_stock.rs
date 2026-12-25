//! #8618: the setup-managed "Probe work offset" on a setup that carries
//! stock from an earlier one. The target is the centre of the carried
//! stock box at the carried (dexel) top, not the declared stock top, and
//! the clearance rises to that Z plus 25. The carried refusals of
//! `operation/job.rs` (declared stock beyond the carried block, a carried
//! body that cannot be read, no solid top at the probe centre) name the
//! probe operation.
//! Provenance: our own fixtures (docs/decisions/6645-setup-probe-work-offset.md).

use super::{
    add_tool, at, catalog_tool, create_face, model, new_world, CreateSetup, GenerateOperation,
    History, SetStock, StockShape, World,
};
use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, EditOperationParams, ImportModel, SetSetupProbeWorkOffset,
    SetSetupStockSource,
};
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::StockSource;

/// Part X 10..70, Y -10..50, Z 0..16 in a 60 x 60 box stock from Z -2
/// to 18 (centre X 40, Y 20). Setup1 faces the top to `cut1`. Setup2 is
/// made from Setup1's datum.
fn setup2_doc(cut1: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(10.0, -10.0, 0.0), Point3::new(70.0, 50.0, 16.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, at(40.0, 20.0, -2.0));
    h.execute(&world, stock.expect("stock"));
    add_tool(&world, &mut h, "EM-0400-2FL");
    h.execute(&world, AddTool::new(&world, "PRB-0400", catalog_tool("PRB-0400")).expect("probe tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    create_face(&world, &mut h, "Face1", cut1);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    (world, h)
}

/// [`setup2_doc`] with Setup2 flipped about X: it carries Setup1's cut
/// stock upside down, so Setup1's untouched bottom (-2) stands on top at Z 18.
fn carried_doc(cut1: f64) -> (World, History) {
    let (world, mut h) = setup2_doc(cut1);
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    (world, h)
}

/// Setup2 (active) declares its own box stock, `dx` x `dy` x `dz`,
/// centred on the part in X/Y, from Z `z0`.
fn declare_setup2_stock(world: &World, h: &mut History, dx: f64, dy: f64, dz: f64, z0: f64) {
    h.execute(world, ActivateSetup::new(world, Some("Setup2")).expect("activate Setup2"));
    let stock = SetStock::new(world, StockShape::Box { dx, dy, dz }, at(40.0, 20.0, z0));
    h.execute(world, stock.expect("Setup2 stock"));
}

fn enable_setup2_probe(world: &World, h: &mut History) {
    h.execute(world, SetSetupProbeWorkOffset::new(world, Some("Setup2"), true).expect("enable on Setup2"));
}

fn generate_err(world: &World, name: &str) -> String {
    match GenerateOperation::new(world, name) {
        Ok(_) => panic!("{name}: generation must refuse"),
        Err(e) => e.to_string(),
    }
}

/// The generated probe path's (X, Y) of its first move, its highest Z
/// (the clearance) and its lowest Z (the expected contact, the target).
fn probe_path(world: &World, name: &str) -> (f64, f64, f64, f64) {
    let cmd = GenerateOperation::new(world, name).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut h = History::default();
    h.execute(world, cmd);
    let e = model::find_by_name(world, name).expect("probe op");
    let tp = model::toolpath_of(world, &e).expect("generated probe path");
    let first = tp.path.moves.first().expect("a move").from;
    let zs = tp.path.moves.iter().flat_map(|m| [m.from.z, m.to.z]);
    let (lo, hi) = zs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    for m in &tp.path.moves {
        assert!((m.from.x, m.from.y) == (first.x, first.y) && (m.to.x, m.to.y) == (first.x, first.y), "{m:?}");
    }
    (first.x, first.y, hi, lo)
}

#[test]
fn carried_setup_probe_targets_the_carried_top_not_the_declared_stock() {
    // Setup2 declares a 10 mm box (top Z 10) inside the carried block's
    // X/Y: the declared top is not what Setup2 meets - the carried top is
    // Setup1's uncut bottom, flipped up to Z 18.
    let (world, mut h) = carried_doc(16.0);
    declare_setup2_stock(&world, &mut h, 60.0, 60.0, 10.0, 0.0);
    enable_setup2_probe(&world, &mut h);
    let (x, y, clearance, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((x, y), (40.0, 20.0), "X/Y at the carried box centre");
    assert_eq!(target_z, 18.0, "Z at the carried top, not the declared top 10");
    assert_eq!(clearance, 18.0 + 25.0, "clearance at the carried top plus 25");

    // A clearance set below the carried top is raised to that top plus 25.
    let e = model::find_by_name(&world, "ProbeWCS1").expect("probe op");
    let mut low = model::operation_of(&world, &e).expect("operation").params;
    if let OpParams::Probe { clearance_z, .. } = &mut low {
        *clearance_z = Height::fixed(5.0);
    }
    h.execute(&world, EditOperationParams::new(&world, "ProbeWCS1", low).expect("lower clearance"));
    let (_, _, clearance, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((clearance, target_z), (18.0 + 25.0, 18.0), "clearance raised to the carried top plus 25");
}

#[test]
fn carried_setup_probe_targets_the_top_that_setup1_cut() {
    // #8779 review: unflipped, Setup2 takes the stock Setup1 leaves - its
    // top is the face Setup1 cut at Z 16, not the uncut block top 18.
    let (world, mut h) = setup2_doc(16.0);
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    enable_setup2_probe(&world, &mut h);
    let (x, y, _, target_z) = probe_path(&world, "ProbeWCS1");
    assert_eq!((x, y, target_z), (40.0, 20.0, 16.0), "the top that Setup1 cut");
}

#[test]
fn carried_setup_probe_refuses_declared_stock_beyond_the_carried_block() {
    let (world, mut h) = carried_doc(16.0);
    declare_setup2_stock(&world, &mut h, 70.0, 70.0, 20.0, -2.0);
    enable_setup2_probe(&world, &mut h);
    let err = generate_err(&world, "ProbeWCS1");
    assert!(
        err.contains("ProbeWCS1: setup-managed 'Probe work offset' cannot use declared stock beyond carried stock from 'Setup1'"),
        "{err}"
    );
}

#[test]
fn carried_setup_probe_refuses_a_carried_stock_it_cannot_read() {
    // Enabled on the solid carried block, then Setup1's stock becomes a
    // bare vertical wall (no area seen from above): Setup2 still carries
    // from Setup1, and reading the carried body refuses - named by the
    // probe operation.
    let (world, mut h) = carried_doc(16.0);
    enable_setup2_probe(&world, &mut h);
    let a = |x: f64, z: f64| Point3::new(x, 20.0, z);
    let wall = Mesh::from_facets(vec![
        Triangle::new(a(10.0, -2.0), a(70.0, -2.0), a(70.0, 18.0)),
        Triangle::new(a(10.0, -2.0), a(70.0, 18.0), a(10.0, 18.0)),
    ]);
    h.execute(&world, ImportModel::from_mesh("wall", wall));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "wall".into() }, Location::default());
    h.execute(&world, stock.expect("wall Setup1 stock"));
    let err = generate_err(&world, "ProbeWCS1");
    assert!(err.contains("ProbeWCS1: invalid stock simulation setup: stock mesh is empty or flat in XY"), "{err}");
}

fn concat(boxes: Vec<Mesh>) -> Mesh {
    let tris: Vec<Triangle> = boxes.iter().flat_map(|m| m.facets.iter().copied()).collect();
    Mesh::from_facets(tris)
}

/// The 60 x 60 x 20 stock block of `carried_doc` with a 20 x 20 mm
/// through-hole at its centre (X 40, Y 20).
fn holed_stock() -> Mesh {
    let b = |x0: f64, y0: f64, x1: f64, y1: f64| cube(Point3::new(x0, y0, -2.0), Point3::new(x1, y1, 18.0));
    concat(vec![b(10.0, -10.0, 30.0, 50.0), b(50.0, -10.0, 70.0, 50.0), b(30.0, -10.0, 50.0, 10.0), b(30.0, 30.0, 50.0, 50.0)])
}

#[test]
fn carried_setup_probe_refuses_a_hole_at_the_carried_centre() {
    // Enabled on the solid carried block, then Setup1's stock becomes a
    // block with a through-hole at the centre: the carried stock has no
    // top under the probe, and generation refuses by name.
    let (world, mut h) = carried_doc(16.0);
    enable_setup2_probe(&world, &mut h);
    h.execute(&world, ImportModel::from_mesh("holed", holed_stock()));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let stock = SetStock::new(&world, StockShape::FromModel { source: "holed".into() }, Location::default());
    h.execute(&world, stock.expect("holed Setup1 stock"));
    let err = generate_err(&world, "ProbeWCS1");
    assert!(
        err.contains("ProbeWCS1: incoming carried stock has no solid top surface at probe center (40.00, 20.00)"),
        "{err}"
    );
}

