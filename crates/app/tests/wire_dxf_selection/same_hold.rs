//! #8360: a selected DXF cut needs fresh stock. A cut of an earlier setup
//! in the same hold stands in the block, so it refuses by name.
//! Provenance: our own fixtures.

use super::*;
use camcraft_app::commands::CreateSetup;

#[test]
fn an_earlier_cut_in_a_setup_of_the_same_hold_is_not_fresh_stock() {
    let (world, mut h) = document(DXF);
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    let at = Location { pos: Point3::new(2.0, 3.0, 1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 12.0 }, at).expect("stock"));
    h.execute(
        &world,
        ImportDxf::from_bytes(&world, None, "second.dxf", DXF.as_bytes(), &DxfOptions::default()).expect("DXF"),
    );
    h.execute(&world, MoveSketch::new(&world, "second", 4.0, 2.0, 90.0).expect("place"));
    h.execute(
        &world,
        CreateOperation::new(&world, "Cut2", "Wire", SrcRef::Entity("second".into()), OpParams::WireContour(wire_op()))
            .expect("operation"),
    );
    let (_, drawing) = sketch::find(&world, "second").expect("second");
    let id = drawing.data.chains().by_layer("outline")[0].id();
    let chain = GeoSel { entity: "second".into(), feature: FeatureSel::SketchChain(id) };
    h.execute(&world, SetOperationGeometry::new(&world, "Cut2", vec![chain]).expect("pick"));

    let err = GenerateOperation::new(&world, "Cut2").err().expect("Setup1 cuts this block first").to_string();
    assert!(err.contains("require fresh stock"), "{err}");

    // Control: a suppressed first cut leaves the block fresh.
    let e = model::find_by_name(&world, "Cut").expect("Cut");
    let mut op = model::operation_of(&world, &e).expect("operation");
    op.suppressed = true;
    e.entity_view(&world).set(op);
    GenerateOperation::new(&world, "Cut2").expect("fresh stock generates");
}
