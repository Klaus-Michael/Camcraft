//! #7859: the heights of a `FromPrevious` setup stand on the carried
//! origin box, not on an unused saved stock block of the same setup.
//! Split out of the roots file to keep it under the 400-line law.
//! Provenance: our own fixtures (a faced block) over plain re-clamp
//! practice; no vendor material consulted.

use super::*;

#[path = "sheet_block.rs"]
mod sheet_block;

/// #7859: the same class one hop earlier - a `FromPrevious` setup that still
/// holds an unused saved stock block must not read its own block for its
/// heights: the sim ignores that block, so the carried origin box is the
/// truth. A `BottomOfStock` height on Setup2 stands on the carried bottom,
/// as the incoming body does.
#[test]
fn from_previous_setup_with_unused_saved_stock_reads_the_carried_origin_box() {
    use camcraft_app::cl::MoveKind;
    use camcraft_app::operation::HeightReference;

    let (world, mut h) = document(17.5);
    // Setup2 carries from Setup1 (Z -2..18) but keeps an unused saved block Z -1..18.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let unused = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, unused).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);
    assert!(camcraft_app::model::stock_world_aabb_for(&world, Some("Setup2")).is_some());

    // The effective box is the carried origin box (bottom -2.0), not the
    // unused own block (bottom -1.0).
    let eff = setup_stock::effective_stock_aabb(&world, Some("Setup2")).expect("carried bounds");
    assert!(near(eff.min.z, -2.0, 1e-6), "must read Setup1 bottom -2.0, not Setup2 unused -1.0: {eff:?}");

    // A BottomOfStock height stands on the carried bottom: -2 + 18.5 = 16.5.
    let mut op2 = face(0.0);
    if let OpParams::Face { cut_z, .. } = &mut op2 {
        *cut_z = Height { reference: HeightReference::BottomOfStock, offset: 18.5 };
    }
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, op2).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));
    let op_e = camcraft_app::model::find_by_name(&world, "Face2").expect("Face2 entity");
    let tp = camcraft_app::model::toolpath_of(&world, &op_e).expect("Face2 toolpath");
    let cut_z = tp.path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!(near(cut_z, 16.5, 1e-6), "expected cut at Z 16.5 (-2 + 18.5), got {cut_z}");
    let body = incoming_body(&world, "Setup2").expect("incoming body");
    let (lo, _) = body.bounds().expect("material");
    assert!(near(lo.z, -2.0, 1e-6), "simulator incoming bottom is -2.0: {lo:?}");
}

/// #7859 review fix (SHOULD-FIX 1, the stamp): the stock-sourced stamp
/// term mirrors the resolution - a resolved carry digests the carried
/// stock, own block or not. Editing the unused own block therefore does
/// not move the stamp: the heights stand on the carried box, and moving
/// the carried stock does move it. Without the mirror the own-block
/// digest moves the stamp and the first assertion reads `!fresh`.
#[test]
fn an_unused_own_block_edit_does_not_move_a_carried_stock_op() {
    let (world, mut h) = document(17.5);
    // Setup2 carries from Setup1 (Z -2..18) but keeps an unused saved block Z -1..18.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    let unused = Location { pos: Point3::new(0.0, 0.0, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 19.0 }, unused).expect("Setup2 stock"));
    pick(&world, &mut h, StockSource::FromPrevious);

    let mut op2 = face(0.0);
    if let OpParams::Face { cut_z, .. } = &mut op2 {
        *cut_z = Height { reference: camcraft_app::operation::HeightReference::BottomOfStock, offset: 18.5 };
    }
    h.execute(&world, CreateOperation::new(&world, "Face2", TOOL, SrcRef::Stock, op2).expect("create Face2"));
    h.execute(&world, GenerateOperation::new(&world, "Face2").expect("generate Face2"));
    assert!(fresh(&world, "Face2"), "the generated op reads fresh");

    // The unused own block is not an input of the op: editing it must not
    // move the stamp.
    let moved = Location { pos: Point3::new(0.0, 0.0, -3.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 25.0 }, moved).expect("move the unused block"));
    assert!(fresh(&world, "Face2"),
        "an unused own block edit must not move a carried stock op: the heights stand on the carried box");

    // The carried stock is an input: moving Setup1's stock reads Stale.
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("activate Setup1"));
    let at1 = Location { pos: Point3::new(0.0, 0.0, -4.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, at1).expect("Setup1 stock"));
    assert!(!fresh(&world, "Face2"), "the carried stock moves the stamp: the op stands on the carried box");
}
