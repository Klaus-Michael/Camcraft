//! #1973 (third review of #5105): the entry of a simultaneous section and
//! the frame it is judged in.
//! - Two identical operations in a row are two sections: the second
//!   starts where the first ended, found by its own entity, never by an
//!   equal value.
//! - The non-RTCP AC trunnion pass solves the record's world X, Y and Z;
//!   the track solves the program's. They agree only when the work
//!   offset sits at the world origin, so a simultaneous section with any
//!   other origin is named not judged against fixed steel, never read as
//!   clear.
//! - A pattern folder posts its members again at each copy: a copy starts
//!   where the copy before it left the machine, and the section after the
//!   folder where the last copy did. A simultaneous section posted as
//!   copies, or one that starts after them, is named not judged.
//!
//! Provenance: our own tests over the invented trunnion of
//! `ac_trunnion_swing` (round numbers, vendor "Camcraft"); rigid motion
//! about fixed lines.
//!
//! Gate map (M4.4): covers app::fixture (turning_chain_of, chain_posting), app::fixture_struck (op_hits_at), app::posting (pattern_copied_members).

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::fixture::FixtureBox;
use camcraft_app::geometry::Point3;
use camcraft_app::machine::Machine;
use camcraft_app::schema::Location;
use flecs_ecs::prelude::*;

use super::ac_trunnion_swing::machine;

const LEAN: [f64; 3] = [0.0, 0.5, 0.866_025_403_784_438_6];

/// A document on the test trunnion with one identical 5-axis contour per
/// path (`FIVE1`, `FIVE2`, ...), in program order, its work offset at
/// `wcs`. Each op is generated (so it is fresh), then holds its path.
fn doc(wcs: [f64; 3], paths: Vec<Toolpath>) -> World {
    doc_posted(wcs, paths, true)
}

/// [`doc`], posted by a script that runs the trunnion pass (`pass`) or by
/// the default built-in post, which does not.
fn doc_posted(wcs: [f64; 3], paths: Vec<Toolpath>, pass: bool) -> World {
    use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock, SetWcsOrigin};
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::stock::StockShape;
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let m: Machine = machine(300.0, Some([0.0, 0.0, -40.0]));
    h.execute(&world, LoadMachine::new(&world, "test".into(), Some(m)).expect("machine"));
    if pass {
        super::ac_trunnion_swing::pass_post(&world, "entry");
    }
    let rot = Location::default().rot;
    h.execute(&world, SetWcsOrigin::new(&world, Location { pos: Point3::new(wcs[0], wcs[1], wcs[2]), rot }).expect("G54"));
    let lo = Point3::new(wcs[0] - 20.0, wcs[1] - 20.0, wcs[2]);
    h.execute(&world, ImportModel::from_mesh("block", camcraft_app::geometry::cube(lo, Point3::new(lo.x + 40.0, lo.y + 40.0, lo.z + 20.0))));
    let at = Location { pos: Point3::new(wcs[0], wcs[1], wcs[2]), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at).expect("stock"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "BN-0600", t).expect("tool"));
    for (i, path) in paths.into_iter().enumerate() {
        let name = format!("FIVE{}", i + 1);
        let five = OpParams::Contour5D {
            tolerance: 0.25,
            clearance_z: Height::fixed(45.0),
            retract_z: None,
            top_z: Height::fixed(20.0),
            bottom_z: Height::fixed(10.0),
            feed: 500.0,
            plunge_feed: 100.0,
            climb: true,
            lead_deg: 15.0,
            lag_deg: 0.0,
            max_tilt_deg: 60.0,
            shank_avoid: false,
            chord_tolerance: None,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, &name, "BN-0600", SrcRef::Entity("block".into()), five).expect("op"));
        h.execute(&world, GenerateOperation::new(&world, &name).expect("generate"));
        let e = camcraft_app::model::find_by_name(&world, &name).expect("the op");
        assert!(camcraft_app::model::toolpath_of(&world, &e).is_some(), "{name} generated");
        e.entity_view(&world).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    world
}

/// The op `name`: its entity, value and path.
fn op_of(world: &World, name: &str) -> (Entity, camcraft_app::schema::Operation, Toolpath) {
    let e = camcraft_app::model::find_by_name(world, name).expect("the op");
    let op = camcraft_app::model::operation_of(world, &e).expect("an op");
    let path = camcraft_app::model::toolpath_of(world, &e).expect("a path").path;
    (e, op, path)
}

#[test]
fn the_second_of_two_identical_ops_starts_where_the_first_ended() {
    // Each copy rapids upright to X-80 and leans across to X80. The
    // second copy starts where the first left the machine (tilted at
    // X80) and swings back upright to X-80: a stretch off home that the
    // first copy, entered fresh, does not have.
    let (a, b) = (Point3::new(-80.0, 0.0, 100.0), Point3::new(80.0, 0.0, 100.0));
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, a, a, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, a, b, Some(300.0)).with_axis(LEAN),
    ]);
    let world = doc([0.0; 3], vec![path.clone(), path]);
    let (e1, op1, p1) = op_of(&world, "FIVE1");
    let (e2, op2, p2) = op_of(&world, "FIVE2");
    // Same inputs, same path; only the generation stamp differs (the
    // second copy's reads the first copy's cut). An equal stamp would make
    // the second copy stale, and the program refuses a stale op, so two
    // equal values never post; the place is read by entity all the same.
    assert_eq!((&op1.params, &op1.tool, &p1), (&op2.params, &op2.tool, &p2));
    assert_ne!(op1.stamp, op2.stamp);
    let one = camcraft_app::fixture::turning_chain_of(&world, &e1, &op1, &p1).expect("chain").expect("rides the chain");
    let two = camcraft_app::fixture::turning_chain_of(&world, &e2, &op2, &p2).expect("chain").expect("rides the chain");
    let end = one.track.last().expect("the first copy's track").joints[1].clone();
    let start = two.track.first().expect("the second copy's track");
    assert_eq!(start.at, 0, "the entry swing belongs to the second copy's first move");
    for (s, e) in start.joints[0].iter().zip(&end) {
        assert!((s - e).abs() < 1e-9, "the second copy starts at the first copy's end: {:?} vs {end:?}", start.joints[0]);
    }
    assert_ne!(one.track.len(), two.track.len(), "the second copy has the entry swing as well");
}

#[test]
fn a_simultaneous_section_off_the_world_origin_is_named_not_judged() {
    // The probe of the review: WCS origin (0, 80, 0), a lean at program
    // (0, 30, 20) and a feed to (20, 30, 20). The pass and the track
    // solve different points, so fixed steel is not judged on the track,
    // by name, and is never read as clear.
    let (p, q) = (Point3::new(0.0, 30.0, 20.0), Point3::new(20.0, 30.0, 20.0));
    let path_at = |o: [f64; 3]| {
        let s = |v: Point3| Point3::new(v.x + o[0], v.y + o[1], v.z + o[2]);
        Toolpath::new(vec![
            Move::new(MoveKind::Rapid, s(p), s(p), None).with_axis(LEAN),
            Move::new(MoveKind::Feed, s(p), s(q), Some(300.0)).with_axis(LEAN),
        ])
    };
    let steel = [FixtureBox { min: Point3::new(15.0, 113.98, 115.68), max: Point3::new(25.0, 117.98, 119.68) }];
    let hits = |wcs: [f64; 3]| {
        let world = doc(wcs, vec![path_at(wcs)]);
        let (e, op, path) = op_of(&world, "FIVE1");
        camcraft_app::fixture_struck::op_hits_at(&world, Some(&e), &op, &path, &[], &steel, &[])
    };
    let err = hits([0.0, 80.0, 0.0]).expect_err("never judged clear");
    assert!(err.contains("not judged") && err.contains("work offset"), "{err}");
    // At the world origin the same section is judged.
    hits([0.0; 3]).expect("judged at the world origin");
}

#[test]
fn a_simultaneous_section_posted_as_pattern_copies_is_named_not_judged() {
    // The probe of the fourth review: FIVE2 in a pattern folder of two
    // copies 10 mm apart in X, by tool and by part. Copy 2 starts where
    // copy 1 left the machine, and FIVE3 where copy 2 did, not where the
    // track of FIVE2 would start them. FIVE1, before the folder, keeps its
    // track.
    use camcraft_app::commands::{CreatePatternFolder, History};
    use camcraft_app::schema::{PatternKind, PatternOrder};
    let (a, b) = (Point3::new(-80.0, 0.0, 100.0), Point3::new(80.0, 0.0, 100.0));
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, a, a, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, a, b, Some(300.0)).with_axis(LEAN),
    ]);
    let steel = [FixtureBox { min: Point3::new(200.0, 200.0, 200.0), max: Point3::new(210.0, 210.0, 210.0) }];
    for mode in [PatternOrder::ByTool, PatternOrder::ByPart] {
        let world = doc([0.0; 3], vec![path.clone(), path.clone(), path.clone()]);
        for name in ["FIVE1", "FIVE2", "FIVE3"] {
            let (e, op, p) = op_of(&world, name);
            camcraft_app::fixture::turning_chain_of(&world, &e, &op, &p).expect("judged with no folder").expect("rides the chain");
        }
        let kind = PatternKind::Linear { dir: [1.0, 0.0, 0.0], count: 2, spacing: 10.0 };
        let mut h = History::default();
        h.execute(&world, CreatePatternFolder::new(&world, &kind, mode, &["FIVE2".to_string()]).expect("folder"));
        let (e1, op1, p1) = op_of(&world, "FIVE1");
        camcraft_app::fixture::turning_chain_of(&world, &e1, &op1, &p1).expect("FIVE1 is judged").expect("rides the chain");
        for (name, says) in [("FIVE2", "posted as pattern copies"), ("FIVE3", "starts after pattern copies")] {
            let (e, op, p) = op_of(&world, name);
            let err = camcraft_app::fixture::turning_chain_of(&world, &e, &op, &p).expect_err("never judged on its own track");
            assert!(err.contains("not judged") && err.contains(says), "{mode:?} {name}: {err}");
            let err = camcraft_app::fixture_struck::op_hits_at(&world, Some(&e), &op, &p, &[], &steel, &[]).expect_err("never clear");
            assert!(err.contains(says), "{mode:?} {name}: {err}");
        }
        // Copy 2 of FIVE2: the pattern clause cannot shift a leaning path
        // (`copies` refuses it, and the clause names that), and a copy
        // shifted by hand, as the review's probe made it, is refused too.
        let (e2, op2, p2) = op_of(&world, "FIVE2");
        assert!(camcraft_app::cl::transform::copies(&p2, &[[10.0, 0.0, 0.0]], 0.0).is_err(), "a leaning path is not copied");
        let mut shifted = p2.clone();
        for m in &mut shifted.moves {
            m.from.x += 10.0;
            m.to.x += 10.0;
        }
        let err = camcraft_app::fixture_struck::op_hits_at(&world, Some(&e2), &op2, &shifted, &[], &steel, &[]).expect_err("copy 2 is never clear");
        assert!(err.contains("posted as pattern copies"), "{mode:?} copy 2: {err}");
    }
}

#[test]
fn a_simultaneous_section_whose_post_does_not_run_the_pass_is_named_not_judged() {
    // The post's own predicate (review of #5219): the pass runs only for a
    // script that declares it. The default built-in post does not, so it
    // writes the section's rotary words itself and the track, the pass's
    // motion, is not what the machine does.
    let (a, b) = (Point3::new(-30.0, 0.0, 100.0), Point3::new(30.0, 0.0, 100.0));
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, a, a, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, a, b, Some(300.0)).with_axis(LEAN),
    ]);
    let world = doc_posted([0.0; 3], vec![path.clone()], false);
    let (e, op, p) = op_of(&world, "FIVE1");
    let why = camcraft_app::fixture::turning_chain_of(&world, &e, &op, &p).expect_err("never read as the pass's motion");
    assert!(why.starts_with("the trunnion track is not judged: "), "{why}");
    assert!(why.contains("does not declare trunnionInverseKinematics = true"), "{why}");
    // The same section with a post that runs the pass rides the track.
    let world = doc_posted([0.0; 3], vec![path], true);
    let (e, op, p) = op_of(&world, "FIVE1");
    let chain = camcraft_app::fixture::turning_chain_of(&world, &e, &op, &p).expect("judged").expect("a chain");
    assert!(!chain.track.is_empty(), "the pass's track");
}
