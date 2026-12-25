//! #8085: the steel sweep's short-way fact comes from the machine that
//! the op's setup mounts, read the way posting reads it, and the post
//! gate's own law (`fixture_struck::op_hits`) walks by it.
//! Provenance: the shipped microARC file and our own variants of it.

use serde_json::{json, Value};

use super::a_turn_short_of;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::commands::{AddTool, CreateOperation, CreateSetup, History, ImportModel, SetOperationSetup, SetSetupMachine};
use crate::fixture::{FixtureBox, MeshedFixture};
use crate::geometry::{Mesh, Point3, Triangle};
use crate::machine::{parse_mch, Machine};
use crate::operation::{Height, OpParams, SrcRef};

fn mch(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const MICROARC: &str = "assets/machines/tormach-770mx-microarc4-right.mch";

/// The microARC (a lone A table along -X); `with` "b_on_a" puts a B
/// table along Y on the A (the `Letters` nest), "b_head" a B head along
/// Y over the spindle and the A turned to +X (an A table under a B head,
/// `AOuter`, no travel).
fn machine(with: Option<&str>) -> Machine {
    let mut v: Value = serde_json::from_str(&mch(MICROARC)).expect("JSON");
    let b = json!({ "id": "b", "name": "B", "type": "rotary", "axis": [0.0, 1.0, 0.0] });
    match with {
        Some("b_on_a") => {
            v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A")["parts"] = json!([b]);
        }
        Some(_) => {
            let col = v.pointer_mut("/kinematics/default/parts/0/parts/1").expect("the Z column");
            let mut b = b;
            b["parts"] = col["parts"].clone();
            col["parts"] = json!([b]);
            let a = v.pointer_mut("/kinematics/default/parts/0/parts/0/parts/0/parts/0").expect("the A");
            a["axis"] = json!([1.0, 0.0, 0.0]);
        }
        None => {}
    }
    parse_mch(&v.to_string()).expect("parses")
}

#[test]
fn the_mounted_machine_states_whether_a_turn_about_x_posts_short() {
    let world = crate::world::new_world();
    assert!(!a_turn_short_of(&world, None), "no machine: the long way");
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    assert!(a_turn_short_of(&world, None), "a lone A along -X");
    // The same A table carrying a B table along Y: the letters are
    // posted as they come, so B -180 then B 180 turns the long way.
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    assert!(!a_turn_short_of(&world, None), "an A table carrying a B table");
    crate::machine::set(&world, "ahead_b.mch", Some(&machine(Some("b_head"))));
    assert!(!a_turn_short_of(&world, None), "an A table under a B head (#8225 B1)");
}

/// #8225 SF1 (O6): the fact is the op's own setup's machine (#388),
/// never the active one or the document's.
#[test]
fn a_setup_that_mounts_its_own_machine_is_read_not_the_document() {
    let world = crate::world::new_world();
    let mut h = History::default();
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let mount = SetSetupMachine::new(&world, "Setup2", Some(("microarc.mch".into(), Some(machine(None)))));
    h.execute(&world, mount.expect("mount"));
    assert!(!a_turn_short_of(&world, Some("Setup1")), "Setup1 follows the document's A/B table");
    assert!(a_turn_short_of(&world, Some("Setup2")), "Setup2 mounts the microARC");
    assert!(!a_turn_short_of(&world, None), "the first setup, Setup1");
}

/// A bar of radius 6 along X through the origin, the op's material.
fn laid_bar() -> Mesh {
    let m = crate::geometry::cylinder(12.0, 32.0, 32);
    let s = |p: Point3| Point3::new(p.z - 16.0, p.x, p.y);
    Mesh::from_facets(m.facets.iter().map(|t| Triangle::new(s(t.a), s(t.b), s(t.c))).collect())
}

/// The post gate's law on one seam move under the A line: from a pose
/// that reads B -180 to one 0.1 deg on that reads B 180, the tip 15 mm
/// off the line, as a feed or a rapid (the band law, the rapids law).
/// The table's top stands 20 mm under the line.
/// `meshes`, tagged fixtures riding the A, are read by their meshes
/// (`verify::mesh_refined`).
fn seam_hits(world: &flecs_ecs::prelude::World, (from, to): Seam, kind: MoveKind, meshes: &[MeshedFixture]) -> Vec<usize> {
    assert_eq!(crate::cl::axis_to_angles(from)[1], -180.0, "the first pose reads B-180");
    assert_eq!(crate::cl::axis_to_angles(to)[1], 180.0, "the second reads B180");
    let e = crate::model::find_by_name(world, "OP").expect("op");
    let op = crate::model::operation_of(world, &e).expect("operation");
    assert!(crate::fixture::rotary_axis_of(world, &op).is_some(), "the op turns about a stated line");
    let at = |a: [f64; 3]| Point3::new(15.0 * a[0], 15.0 * a[1], 15.0 * a[2]);
    let feed = Move::new(MoveKind::Feed, at(from), at(from), Some(500.0)).with_axis(from);
    let seam = Move::new(kind, at(from), at(to), (kind == MoveKind::Feed).then_some(500.0)).with_axis(to);
    let path = Toolpath::new(vec![feed, seam]);
    let table = [FixtureBox { min: Point3::new(-500.0, -200.0, -400.0), max: Point3::new(500.0, 200.0, -20.0) }];
    let turning: Vec<_> = meshes.iter().map(|m| m.aabb).collect();
    let warns = crate::fixture_struck::op_hits(world, &op, &path, &turning, &table, meshes).expect("judged");
    crate::fixture_struck::warned_moves(&warns)
}

/// One seam move's two tool axes.
type Seam = ([f64; 3], [f64; 3]);

/// The bar, a ball and a Rotary Parallel op `OP` about X; the seams
/// under the line at A 12 and at the bottom pole (A -0.05 to A 0.05).
fn seam_world() -> (flecs_ecs::prelude::World, History, [Seam; 2]) {
    let world = crate::world::new_world();
    let mut h = History::default();
    let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").expect("catalog ball");
    h.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("bar", laid_bar()));
    let params = OpParams::RotaryParallel {
        tolerance: 0.1,
        chord_tolerance: None,
        stepover: Some(2.0),
        clearance_z: Height::fixed(25.0),
        retract_z: None,
        top_z: Height::fixed(6.0),
        bottom_z: Height::fixed(1.0),
        clearance_r: None,
        retract_r: None,
        top_r: None,
        bottom_r: None,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 60.0,
        pass_lead: crate::multiaxis::RotaryLead::None,
        stated_axis: Some([1.0, 0.0, 0.0]),
        picks: Default::default(),
        stock_to_leave: 0.0,
        stepdown: None,
        max_passes: None,
    };
    let op = CreateOperation::new(&world, "OP", name, SrcRef::Entity("bar".into()), params);
    h.execute(&world, op.expect("create"));
    let under = |deg: f64, x: f64| [x, deg.to_radians().sin(), -deg.to_radians().cos()];
    let seams = [(under(12.0, -0.0), under(12.1, 0.0)), (under(-0.05, -0.0), under(0.05, 0.0))];
    (world, h, seams)
}

const KINDS: [MoveKind; 2] = [MoveKind::Feed, MoveKind::Rapid];

/// #8225 SF1 (O4, O5) and B1: one seam path through the post gate's
/// law. The microARC posts the turn short: clear. An A table carrying a
/// B table, and an A table with no travel under a B head, post it the
/// long way through B 0 (or a full A turn): the hit is read.
#[test]
fn the_post_gate_walks_the_seam_by_the_mounted_machine() {
    let (world, _h, seams) = seam_world();
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, &[]), Vec::<usize>::new(), "{kind:?}: the microARC turns A the short way");
    }
    for with in ["b_on_a", "b_head"] {
        crate::machine::set(&world, "ab.mch", Some(&machine(Some(with))));
        for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
            assert_eq!(seam_hits(&world, seam, kind, &[]), vec![1], "{with} {kind:?}: the long way is judged");
        }
    }
}

/// #8225 r4 S1 (M4) and S2 (M1, M7): the post gate and the generator's
/// job read the machine the op's OWN setup mounts. The document mounts
/// the microARC (short); the op moves to Setup2, which mounts the A
/// table carrying a B table (the long way): the hit stands.
#[test]
fn an_op_on_a_setup_mounting_an_ab_table_is_judged_on_it_not_the_document() {
    let (world, mut h, seams) = seam_world();
    crate::machine::set(&world, "microarc.mch", Some(&machine(None)));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("Setup2"));
    let mount = SetSetupMachine::new(&world, "Setup2", Some(("ab.mch".into(), Some(machine(Some("b_on_a"))))));
    h.execute(&world, mount.expect("mount"));
    h.execute(&world, SetOperationSetup::new(&world, "OP", Some("Setup2")).expect("move"));
    let e = crate::model::find_by_name(&world, "OP").expect("op");
    let op = crate::model::operation_of(&world, &e).expect("operation");
    assert_eq!(op.setup.as_deref(), Some("Setup2"));
    assert!(a_turn_short_of(&world, None), "the first setup follows the document's microARC");
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, &[]), vec![1], "{kind:?}: Setup2's A/B table turns the long way");
    }
    let job = crate::operation::collect_job(&world, &op, "OP").unwrap_or_else(|e| panic!("job: {e:?}"));
    assert!(!job.a_turn_short(), "the generator's warnings and link re-judge read Setup2's machine");
}

/// #8225 r4 S1 (M5): with a tagged meshed fixture riding the A the
/// gate's verdict runs through `mesh_refined`, and the table (a plain
/// box) is judged in its `plain` sub-holding with the machine's fact.
/// The fixture's box is struck too, but its steel, a block in the far
/// corner, is not: the mesh acquits it, and the hit read is the table's.
#[test]
fn a_meshed_fixture_beside_the_table_keeps_the_tables_seam_hit() {
    let (world, _h, seams) = seam_world();
    crate::machine::set(&world, "ab.mch", Some(&machine(Some("b_on_a"))));
    let (lo, hi) = (Point3::new(-499.0, -199.0, -399.0), Point3::new(499.0, 199.0, -21.0));
    let block = crate::geometry::cube(Point3::new(480.0, 180.0, -399.0), Point3::new(499.0, 199.0, -380.0));
    let vise = MeshedFixture::new("Vise1", FixtureBox { min: lo, max: hi }, block.facets);
    for (seam, kind) in seams.into_iter().flat_map(|s| KINDS.map(|k| (s, k))) {
        assert_eq!(seam_hits(&world, seam, kind, std::slice::from_ref(&vise)), vec![1], "{kind:?}: the table's long-way hit");
    }
}

