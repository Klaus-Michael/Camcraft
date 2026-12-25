//! Provenance: adversarial predecessor and stock-strip cases from the #6555 design.

use crate::rest::prior_state;
use flecs_ecs::prelude::World;

use super::{TOOL_RADIUS, add_op, assert_grid_bits, batch, blank, feed, op_name, pass, verify_plan};
use crate::geometry::Point3;
use crate::stock_sim::{self, Backend, Dexel, SimOp};
use crate::tools::ToolKind;

#[test]
fn stock_chain_preserves_chunk_local_and_whole_list_refusals() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        let drill = feed(Point3::new(0.0, 0.0, 4.0), Point3::new(0.0, 0.0, 1.0));
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
        add_op(&world, 1, ToolKind::Drill, TOOL_RADIUS, vec![drill]);
        add_op(&world, 2, ToolKind::Drill, TOOL_RADIUS, vec![drill.with_axis([1.0, 0.0, 0.0])]);
        add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let plan = verify_plan(&world, 3, TOOL_RADIUS);
        let left = plan.simulate().unwrap_err();
        let sure = plan.simulate_sure().unwrap_err();
        let mask = prior_state(&world, &op_name(3), None, TOOL_RADIUS).err().unwrap().to_string();
        let local = format!("op 1 move 0: {}", stock_sim::POSED_REFUSAL);
        let whole = format!("op 2 move 0: {}", stock_sim::POSED_REFUSAL);
        assert!(left.contains(&local), "{left}");
        assert!(sure.contains(&whole), "{sure}");
        assert!(mask.contains(&local), "{mask}");
    });
}

fn assert_bore_batch(cutting: bool) {
    let world = blank();
    add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 1.0)]);
    let bore = if cutting { vec![pass(1.0, 2.0)] } else { Vec::new() };
    // A boring bar rides its nose centre only in a turning operation (#7452): an axial cycle has no nose.
    // A facing is the one turning pass that the column grid reads.
    let e = add_op(&world, 1, ToolKind::Bore, TOOL_RADIUS, bore);
    let mut op = crate::model::operation_of(&world, &e).expect("the bore operation");
    op.params = crate::operation::OpParams::Facing {
        tolerance: 0.05,
        clearance_z: crate::operation::Height::fixed(5.0),
        top_z: crate::operation::Height::fixed(3.0),
        bottom_z: crate::operation::Height::fixed(0.0),
        stepdown: 0.5,
        feed: 120.0,
        plunge_feed: 80.0,
        picks: Default::default(),
    };
    e.entity_view(&world).set(op);
    add_op(&world, 2, ToolKind::EndMill, TOOL_RADIUS, vec![pass(0.0, 1.5)]);
    add_op(&world, 3, ToolKind::EndMill, TOOL_RADIUS, vec![]);
    let name = op_name(3);
    let (left, sure) = batch(&world, &name, TOOL_RADIUS, false);
    let (mask, _) = batch(&world, &name, TOOL_RADIUS, true);
    let store = super::super::store::of(&world);
    let before = (store.stats(), store.usage());
    let verify = verify_plan(&world, 3, TOOL_RADIUS);
    assert!(matches!(verify.source, super::super::Source::Batch(_)));
    assert_grid_bits(&verify.simulate().unwrap(), &left);
    assert_grid_bits(&verify.simulate_sure().unwrap(), &sure);
    assert_eq!((store.stats(), store.usage()), before, "verify must use batch with a Bore ahead");
    let actual_mask = prior_state(&world, &name, None, TOOL_RADIUS).unwrap().grid.unwrap();
    assert_grid_bits(&actual_mask, &mask);
    assert_eq!((store.stats(), store.usage()), before, "the mask must use batch with a Bore ahead");
    if cutting {
        assert!(left.cell < mask.cell, "only verify uses the cutting Bore nose for its lattice");
    }
}

#[test]
fn stock_chain_cutting_bore_before_later_mill_uses_batch_for_both_reads() {
    stock_sim::with_carry_engine(Backend::Column, || assert_bore_batch(true));
}

#[test]
fn stock_chain_empty_bore_before_later_mill_uses_batch_for_both_reads() {
    stock_sim::with_carry_engine(Backend::Column, || assert_bore_batch(false));
}

fn assert_box_cap_order(world: &World, vertical: bool, verify_first: bool) {
    const RADIUS: f64 = 1.05;
    let strip = |q| {
        if vertical { feed(Point3::new(q, -2.0, 1.0), Point3::new(q, 2.0, 1.0)) }
        else { pass(q, 1.0) }
    };
    add_op(world, 0, ToolKind::EndMill, RADIUS, vec![strip(-0.95)]);
    add_op(world, 1, ToolKind::EndMill, RADIUS, vec![strip(0.95)]);
    add_op(world, 2, ToolKind::EndMill, RADIUS, vec![]);

    let read_verify = || {
        let plan = verify_plan(world, 2, RADIUS);
        (plan.simulate().unwrap(), plan.simulate_sure().unwrap())
    };
    let read_mask = || prior_state(world, &op_name(2), None, RADIUS).unwrap().grid.unwrap();
    let ((left, sure), mask) = if verify_first {
        (read_verify(), read_mask())
    } else {
        let mask = read_mask();
        (read_verify(), mask)
    };
    let (ix, iy) = if vertical { (mask.nx - 1, mask.ny / 2) } else { (mask.nx / 2, mask.ny - 1) };
    let center = mask.center(ix, iy);
    assert!(if vertical { center.x > 2.0 } else { center.y > 2.0 });
    for (grid, top) in [(&left, 1.0_f64), (&sure, 1.0), (&mask, 3.0)] {
        let k = grid.col(center).unwrap();
        assert_eq!(grid.top_at(k).to_bits(), top.to_bits(), "vertical={vertical} verify_first={verify_first}");
    }
    assert_grid_bits(&read_mask(), &mask);
}

#[test]
fn stock_chain_box_cap_stays_out_of_the_rest_mask() {
    stock_sim::with_carry_engine(Backend::Column, || {
        for vertical in [false, true] {
            for verify_first in [false, true] {
                assert_box_cap_order(&blank(), vertical, verify_first);
            }
        }
    });
}

#[test]
fn stock_chain_box_strip_tolerance_pins_span_and_gap() {
    const TOL: f64 = 1e-9;
    for vertical in [false, true] {
        let point = |along, across| {
            if vertical { Point3::new(across, along, 1.0) }
            else { Point3::new(along, across, 1.0) }
        };
        let bounds = |low, high| {
            if vertical { (low, high, 0.0, 2.0) } else { (0.0, 2.0, low, high) }
        };
        for (start, proved) in [(TOL.next_down(), true), (TOL, true), (TOL.next_up(), false)] {
            let moves = [feed(point(start, 0.0), point(2.0, 0.0))];
            let xy = bounds(-0.5, 0.5);
            let op = SimOp { moves: &moves, radius: 1.0, ball: false, cone: None, corner: None };
            assert_eq!(Dexel::is_box_strip_candidate(&moves[0], xy), proved);
            assert_eq!(stock_sim::sure_box_top(&[op], xy, 3.0), proved.then_some(1.0));
        }
        // The first strip ends at zero. The second begins at its centre minus
        // TOL, so its gap is below, equal to or above TOL in these three cases.
        let tangent = 2.0 * TOL;
        for (center, proved) in [(tangent.next_down(), true), (tangent, true), (tangent.next_up(), false)] {
            let moves = [
                feed(point(0.0, -TOL), point(2.0, -TOL)),
                feed(point(0.0, center), point(2.0, center)),
            ];
            let op = SimOp { moves: &moves, radius: TOL, ball: false, cone: None, corner: None };
            assert_eq!(stock_sim::sure_box_top(&[op], bounds(-TOL, tangent), 3.0), proved.then_some(1.0));
        }
    }
}

#[test]
fn a_same_setup_rest_mask_keeps_no_cut_records() {
    stock_sim::with_carry_engine(Backend::Column, || {
        let world = blank();
        add_op(&world, 0, ToolKind::EndMill, TOOL_RADIUS, vec![pass(-1.0, 0.5), pass(0.0, 0.5)]);
        add_op(&world, 1, ToolKind::EndMill, TOOL_RADIUS, vec![]);
        let name = op_name(1);
        let mask = prior_state(&world, &name, None, TOOL_RADIUS).unwrap().grid.expect("a cutting op ahead gives a mask");
        // #8212: the mask is a same-setup prior. Its tiles carry the
        // result of each cut ahead; the receipts of those cuts have no
        // reader and are dropped. The batch reading of the same world
        // keeps them, so its charge is strictly the larger. The two
        // passes are not a box strip, so no box cap strips either grid.
        let (batched, _) = batch(&world, &name, TOOL_RADIUS, false);
        assert!(mask.prior_cache_bytes() < batched.prior_cache_bytes(),
            "the rest mask kept cut records");
    });
}
