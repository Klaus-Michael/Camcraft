//! #7223 with #1973: the fixture clearance report on an AC table-table
//! trunnion. The post gate judges an op that turns the work along the
//! turning chain; the report reads one rotary line at most, so it says
//! `NotChecked` for such an op, never `Pass`, and still measures an
//! upright op on the same machine.
//! Provenance: our own tests over our own commands and the invented
//! trunnion of `ac_trunnion_swing` (round numbers, vendor "Camcraft").
//!
//! Gate map (M4.4): covers app::fixture_clearance, app::fixture (turning_chain_at), app::posting (verification_gate).

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{History, ImportModel, SetFixtureFixed, TagFixture};
use camcraft_app::fixture_clearance::{for_setup, program, ClearanceStatus};
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::posting::verification_gate;
use flecs_ecs::prelude::World;

use super::ac_trunnion_ops::{chain_of, doc};
use super::ac_trunnion_swing::machine;

const OFFSET: Option<[f64; 3]> = Some([0.0, 0.0, -40.0]);

/// A fixed 4 mm cube `frame` about `c`.
fn frame(world: &World, c: Point3) {
    let mut h = History::default();
    let (lo, hi) = (Point3::new(c.x - 2.0, c.y - 2.0, c.z - 2.0), Point3::new(c.x + 2.0, c.y + 2.0, c.z + 2.0));
    h.execute(world, ImportModel::from_mesh("frame", cube(lo, hi)));
    h.execute(world, TagFixture::new(world, "frame", None).expect("tag"));
    h.execute(world, SetFixtureFixed::new(world, "frame", true).expect("fixed"));
}

#[test]
fn an_op_that_the_gate_blocks_on_the_turning_chain_is_never_reported_as_pass() {
    let world = doc(machine(300.0, OFFSET), Some((-30.0, 0.0)));
    let (_, path, chain) = chain_of(&world);
    let chain = chain.expect("the tilted op rides the chain");
    // Steel in the holder where the trunnion puts it (the tool is 100 mm
    // from nose to tip), clear of the holder as the path frame leans it.
    let s = chain
        .track
        .iter()
        .find(|s| path.moves.get(s.at).is_some_and(|m| m.kind == MoveKind::Feed))
        .expect("a tracked cut");
    let tip = chain.place(&s.joints[0], s.tip[0]).expect("placed");
    frame(&world, Point3::new(tip.x, tip.y - 18.0, tip.z + 90.0));
    let gate = verification_gate(&world);
    assert!(gate.iter().any(|p| p.starts_with("SLOT: ") && p.contains("strikes a fixture")), "the gate blocks: {gate:?}");

    let rep = for_setup(&world, None);
    assert_eq!(rep.status, ClearanceStatus::NotChecked, "{rep:?}");
    assert_eq!(program(&world).status, ClearanceStatus::NotChecked);
    let op = rep.operations.iter().find(|o| o.key == "SLOT").expect("the op's row");
    assert!(!op.checked && op.entries.is_empty(), "no distance that is not the machine's: {op:?}");
    let why = op.not_checked_reason.as_deref().unwrap_or_default();
    assert!(why.starts_with("SLOT: ") && why.contains("nested rotaries"), "{why}");
    assert!(rep.not_checked.iter().any(|n| n.op_key.as_deref() == Some("SLOT") && n.reason == why), "{rep:?}");
}

#[test]
fn an_upright_op_on_the_same_trunnion_is_still_measured() {
    let world = doc(machine(300.0, OFFSET), None);
    assert!(chain_of(&world).2.is_none(), "an upright op rides no chain");
    frame(&world, Point3::new(60.0, 60.0, 10.0));
    let rep = for_setup(&world, None);
    let op = rep.operations.iter().find(|o| o.key == "SLOT").expect("the op's row");
    assert!(op.checked, "{op:?}");
    let e = op.entries.iter().find(|e| e.fixture == "frame").expect("the frame is measured");
    assert!(e.clearance.min_distance_mm > 0.0 && !e.collision, "{e:?}");
}
