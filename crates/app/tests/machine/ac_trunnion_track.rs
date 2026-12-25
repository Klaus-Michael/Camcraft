//! #1973 (review of #5105): the turning chain's track is the program as
//! the simultaneous post runs it. The post's own solver, seeded and set
//! as the non-RTCP AC trunnion pass sets it, gives the joints of every
//! stretch - C included where the pose stands on the C line, where the
//! post keeps the C it holds (or turns it there before A tilts). Every
//! stretch whose joints move the work off its home is judged in the
//! machine frame, an inverted (-Z) pose among them.
//! Provenance: our own tests over the invented trunnion of
//! `ac_trunnion_swing` (round numbers, vendor "Camcraft"); rigid motion
//! about fixed lines.
//!
//! Gate map (M4.4): covers app::fixture (chain_turning, turning_chain_of), app::fixture_struck (path_hits), camcraft-post kinematics::turning_chain.

use camcraft_app::cl::{Move, MoveKind, Toolpath};
use camcraft_app::fixture_chain::{chain_of, ChainMachine, ChainRead, Entry, Posting};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::Machine;
use camcraft_app::tools::ToolGeom;
use camcraft_app::fixture::FixtureBox;
use camcraft_app::verify::{TurningChain, Warning, Workholding};
use flecs_ecs::prelude::*;
use camcraft_post::kinematics::{forward_part, solve_path_from, MachinePose, PathMove, PathOptions, SolvedMove};

use super::ac_trunnion_swing::machine;

/// The tool: 6 mm, 100 mm from nose to tip, a 20 mm holder.
fn tool() -> ToolGeom {
    ToolGeom {
        radius: 3.0,
        nose_radius: 0.0,
        flute_len: 15.0,
        shank_radius: 3.0,
        shank_len: 35.0,
        holder_radius: 10.0,
        holder_len: 50.0,
    }
}

/// The test trunnion (A line 40 mm over the platter) with A's travel `lo..hi`.
fn trunnion(lo: f64, hi: f64) -> Box<ChainMachine> {
    let mut m: Machine = machine(300.0, Some([0.0, 0.0, -40.0]));
    for a in m.axes.iter_mut().filter(|a| a.name == "A") {
        a.travel = Some((lo, hi));
    }
    let ChainRead::Chain(cm) = chain_of(&m) else { panic!("a chain") };
    cm
}

/// The post's own solution of `path` (WCS origin at the world origin):
/// the moves as the non-RTCP AC trunnion pass builds them, solved with
/// its options from `seed` (None: the program's first section).
fn posted(cm: &ChainMachine, path: &Toolpath, seed: Option<MachinePose>) -> Vec<SolvedMove> {
    let mut moves = Vec::new();
    let mut prev: Option<([f64; 3], [f64; 3])> = seed.map(|m| {
        let p = forward_part(&cm.cfg, m).expect("the seed's part pose");
        (p.tip, p.axis)
    });
    for m in &path.moves {
        let now = ([m.to.x, m.to.y, m.to.z], m.axis.unwrap_or([0.0, 0.0, 1.0]));
        let from = prev.unwrap_or(now);
        moves.push(PathMove {
            kind: m.kind,
            from_tip: from.0,
            to_tip: now.0,
            from_axis: from.1,
            to_axis: now.1,
            feed: m.feed,
            safe_retract: false,
        });
        prev = Some(now);
    }
    let opts = PathOptions { subdivide_rapids: true, ..PathOptions::default() };
    solve_path_from(&cm.cfg, seed, &moves, &opts).expect("the post solves the path")
}

fn hits(path: &Toolpath, chain: &TurningChain, fixed: &[FixtureBox]) -> Vec<usize> {
    let geom = tool();
    let holder = camcraft_app::tool_body::stack(&geom, None);
    let wh = Workholding { a_turn_short: false, turning: &[], fixed, axis: None, chain: Some(chain) };
    camcraft_app::fixture_struck::path_hits(path, (&geom, &holder), &wh, None, &[])
        .into_iter()
        .filter_map(|w| match w {
            Warning::FixtureHit { at, .. } => Some(at),
            _ => None,
        })
        .collect()
}

fn cube(c: Point3, half: f64) -> FixtureBox {
    FixtureBox { min: Point3::new(c.x - half, c.y - half, c.z - half), max: Point3::new(c.x + half, c.y + half, c.z + half) }
}

#[test]
fn the_track_turns_c_where_the_post_turns_it_on_the_c_line() {
    // A travel 0..120: the tilt toward +Y needs C half a turn round, and
    // the post turns C with the tool on the C line before A tilts.
    let cm = trunnion(0.0, 120.0);
    let tip = Point3::new(80.0, 0.0, 100.0);
    let lean = [0.0, 0.5, 0.866_025_403_784_438_6];
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, tip, tip, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, tip, tip, Some(300.0)).with_axis(lean),
    ]);
    let chain = camcraft_app::fixture::chain_turning(&cm, &path, [0.0; 3], Posting::Simultaneous { entry: None });
    let solved = posted(&cm, &path, None);
    // The stretches of the lean, joint for joint, are the post's.
    let ours: Vec<[f64; 2]> = chain.track.iter().filter(|s| s.at == 1).flat_map(|s| s.joints.clone()).map(|j| [j[0], j[1]]).collect();
    let post: Vec<[f64; 2]> = solved
        .iter()
        .filter(|s| s.source_index == 1)
        .flat_map(|s| [s.from, s.to])
        .map(|p| [cm.physical(0, p.a_deg), cm.physical(1, p.c_deg)])
        .collect();
    let spin = solved
        .iter()
        .filter(|s| s.source_index == 1)
        .map(|s| (s.to.c_deg - s.from.c_deg).abs())
        .fold(0.0, f64::max);
    assert!(spin > 0.0, "the post turns C on the lean: {solved:?}");
    assert_eq!(ours.len(), post.len(), "one stretch for each of the post's");
    for (k, (o, p)) in ours.iter().zip(&post).enumerate() {
        assert!((o[0] - p[0]).abs() < 1e-9 && (o[1] - p[1]).abs() < 1e-9, "stretch end {k}: {o:?} vs the post's {p:?}");
    }
    // Fixed steel where the holder stands half way round the C turn,
    // with A still at its home: struck on the post's track.
    let s = solved
        .iter()
        .filter(|s| s.source_index == 1 && s.from.a_deg.abs() < 1e-9 && s.to.a_deg.abs() < 1e-9)
        .max_by(|x, y| (x.to.c_deg - x.from.c_deg).abs().total_cmp(&(y.to.c_deg - y.from.c_deg).abs()))
        .expect("a C turn at A home");
    let mid = [cm.physical(0, 0.0), cm.physical(1, 0.5 * (s.from.c_deg + s.to.c_deg))];
    let at = chain.place(&mid, tip).expect("placed");
    let steel = cube(Point3::new(at.x, at.y, at.z + 80.0), 2.0);
    assert_eq!(hits(&path, &chain, &[steel]), vec![1], "the holder meets the steel on the C turn");
}

#[test]
fn an_inverted_tool_axis_is_judged_where_the_trunnion_puts_it() {
    // A travel -180..180: a -Z tool axis is the work turned over on A.
    let cm = trunnion(-180.0, 180.0);
    let (p0, p1) = (Point3::new(-10.0, 30.0, 20.0), Point3::new(10.0, 30.0, 20.0));
    let down = [0.0, 0.0, -1.0];
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p0, p0, None).with_axis(down),
        Move::new(MoveKind::Feed, p0, p1, Some(300.0)).with_axis(down),
    ]);
    let chain = camcraft_app::fixture::chain_turning(&cm, &path, [0.0; 3], Posting::Simultaneous { entry: None });
    let solved = posted(&cm, &path, None);
    assert!(solved.iter().all(|s| (s.to.a_deg.abs() - 180.0).abs() < 1e-6), "the post turns A over: {solved:?}");
    assert!(chain.track.iter().any(|s| s.at == 1), "the turned-over feed is tracked");
    // The A line is 40 mm over the platter: the work turned over stands
    // the cut at Y-30 Z60 with the holder rising over it.
    let steel = FixtureBox { min: Point3::new(-5.0, -32.0, 100.0), max: Point3::new(5.0, -28.0, 105.0) };
    assert_eq!(hits(&path, &chain, &[steel]), vec![1], "the holder meets the steel over the turned work");
}

#[test]
fn a_section_after_a_simultaneous_one_starts_from_the_pose_it_left() {
    // The pass seeds each simultaneous section with the pose the one
    // before ended at: here C at -90 with A home. The next section's
    // track starts from there and is the pass's own, stretch for stretch.
    let cm = trunnion(0.0, 120.0);
    let tip = Point3::new(80.0, 0.0, 100.0);
    let lean = [0.0, 0.5, 0.866_025_403_784_438_6];
    let first = Toolpath::new(vec![Move::new(MoveKind::Rapid, tip, tip, None).with_axis([0.0, 0.0, 1.0])]);
    let seed = MachinePose { c_deg: -90.0, ..posted(&cm, &first, None).last().expect("solved").to };
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, tip, tip, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Feed, tip, tip, Some(300.0)).with_axis(lean),
    ]);
    let track = cm.track(&path, [0.0; 3], Posting::Simultaneous { entry: Some(Entry::Solved(seed)) }).expect("tracked");
    let post = posted(&cm, &path, Some(seed));
    let first_c = track.stretches.first().map(|s| s.joints[0][1]).expect("a stretch off home");
    assert!((first_c - cm.physical(1, -90.0)).abs() < 1e-9, "the track starts at the seed's C: {first_c}");
    let ours: Vec<[[f64; 2]; 2]> = track.stretches.iter().map(|s| s.joints).collect();
    let theirs: Vec<[[f64; 2]; 2]> = post
        .iter()
        .map(|s| [[cm.physical(0, s.from.a_deg), cm.physical(1, s.from.c_deg)], [cm.physical(0, s.to.a_deg), cm.physical(1, s.to.c_deg)]])
        .collect();
    assert_eq!(ours, theirs, "the pass's stretches from the seed");
    assert_eq!(track.end, post.last().map(|s| s.to), "the next seed is where the pass ends");
}

#[test]
fn a_move_with_no_tool_axis_is_tracked_upright_as_the_pass_posts_it() {
    // The pass reads a move that states no tool axis as A and C at zero:
    // the work returns home under the feed, it does not hold the lean.
    let cm = trunnion(-120.0, 120.0);
    let lean = [0.0, 0.5, 0.866_025_403_784_438_6];
    let (p0, p1) = (Point3::new(0.0, 30.0, 20.0), Point3::new(20.0, 30.0, 20.0));
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p0, p0, None).with_axis(lean),
        Move::new(MoveKind::Feed, p0, p1, Some(300.0)),
    ]);
    let chain = camcraft_app::fixture::chain_turning(&cm, &path, [0.0; 3], Posting::Simultaneous { entry: None });
    let solved = posted(&cm, &path, None);
    let end = solved.last().expect("solved").to;
    assert!(end.a_deg.abs() < 1e-9, "the post ends the feed with A home: {end:?}");
    let ours: Vec<[[f64; 2]; 2]> = chain.track.iter().filter(|s| s.at == 1).map(|s| [[s.joints[0][0], s.joints[0][1]], [s.joints[1][0], s.joints[1][1]]]).collect();
    let theirs: Vec<[[f64; 2]; 2]> = solved
        .iter()
        .filter(|s| s.source_index == 1)
        .map(|s| [[cm.physical(0, s.from.a_deg), cm.physical(1, s.from.c_deg)], [cm.physical(0, s.to.a_deg), cm.physical(1, s.to.c_deg)]])
        .filter(|j| !j.iter().flatten().all(|t| t.sin().abs() <= 1e-12 && t.cos() > 0.0))
        .collect();
    assert_eq!(ours, theirs, "the feed's stretches are the pass's");
    let steel = FixtureBox { min: Point3::new(18.0, 20.5, 98.0), max: Point3::new(22.0, 22.5, 102.0) };
    assert_eq!(hits(&path, &chain, &[steel]), vec![1], "the holder meets the steel as the work returns home");
}

/// A document on the test trunnion with two operations in program
/// order: an upright slot, then a 5-axis contour over a block. Each is
/// generated (so it is fresh), then holds `paths` in place of its own.
fn two_ops(cm_travel: (f64, f64), paths: [Toolpath; 2]) -> World {
    use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
    use camcraft_app::geo2d::Point2;
    use camcraft_app::machining3d::Entry3D;
    use camcraft_app::operation::{Height, OpParams, SrcRef};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    let mut m: Machine = machine(300.0, Some([0.0, 0.0, -40.0]));
    for a in m.axes.iter_mut().filter(|a| a.name == "A") {
        a.travel = Some(cm_travel);
    }
    h.execute(&world, LoadMachine::new(&world, "test".into(), Some(m)).expect("machine"));
    super::ac_trunnion_swing::pass_post(&world, "track");
    h.execute(&world, ImportModel::from_mesh("block", camcraft_app::geometry::cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 20.0))));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at).expect("stock"));
    for name in ["EM-0600-4FL", "BN-0600"] {
        let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
        h.execute(&world, AddTool::new(&world, name, t).expect("tool"));
    }
    let slot = OpParams::Slot {
        a: Point2::new(-10.0, 0.0),
        b: Point2::new(10.0, 0.0),
        width: 6.0,
        floor_radius: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(35.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(19.5),
        stepdown: 0.5,
        stepover: 2.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        picks: Default::default(),
    };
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
    let ops = [("UP", "EM-0600-4FL", SrcRef::Stock, slot), ("FIVE", "BN-0600", SrcRef::Entity("block".into()), five)];
    for ((name, tool, src, params), path) in ops.into_iter().zip(paths) {
        h.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        h.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        let e = camcraft_app::model::find_by_name(&world, name).expect("the op");
        assert!(camcraft_app::model::toolpath_of(&world, &e).is_some(), "{name} generated");
        e.entity_view(&world).set(camcraft_app::schema::Toolpath::new(path, Vec::new()));
    }
    world
}

#[test]
fn a_simultaneous_op_after_an_upright_one_starts_from_its_last_tip() {
    // The pass starts a simultaneous section where the upright section
    // before it left the tool: here X-80, so the first rapid to X80
    // with the lean swings the holder across the platter.
    let lean = [0.0, 0.5, 0.866_025_403_784_438_6];
    let (up, start) = (Point3::new(-80.0, 0.0, 100.0), Point3::new(80.0, 0.0, 100.0));
    let world = two_ops(
        (-120.0, 120.0),
        [
            Toolpath::new(vec![Move::new(MoveKind::Rapid, up, up, None)]),
            Toolpath::new(vec![Move::new(MoveKind::Rapid, start, start, None).with_axis(lean)]),
        ],
    );
    assert!(camcraft_app::posting::program_ops(&world).is_ok(), "both ops fresh: {:?}", camcraft_app::posting::program_ops(&world).err());
    let e = camcraft_app::model::find_by_name(&world, "FIVE").expect("the op");
    let op = camcraft_app::model::operation_of(&world, &e).expect("an op");
    let path = camcraft_app::model::toolpath_of(&world, &e).expect("a path").path;
    let chain = camcraft_app::fixture::turning_chain_of(&world, &e, &op, &path).expect("a track the post matches").expect("the op rides the chain");
    let first = chain.track.first().expect("a stretch");
    assert!((first.tip[0].x - up.x).abs() < 1e-9, "the track starts at the upright section's last tip: {:?}", first.tip);
    let steel = FixtureBox { min: Point3::new(-2.0, -16.0, 172.0), max: Point3::new(2.0, -14.0, 178.0) };
    assert_eq!(hits(&path, &chain, &[steel]), vec![0], "the holder meets the steel on the entry swing");
}

/// #7971 audit: the track's own door. A posed op's track reads the work
/// through the chain's lines; a setup that holds the part turned, or that
/// states a WCS origin contradicting the lines' meeting point, is refused by name.
#[test]
fn a_turned_or_contradicting_setup_is_refused_before_the_track_reads_it() {
    use camcraft_app::commands::{
        AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportModel, LoadMachine,
        SetSetupWcsFromPivot, SetStock,
    };
    use camcraft_app::geo2d::Point2;
    use camcraft_app::machining3d::Entry3D;
    use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
    use camcraft_app::schema::Location;
    use camcraft_app::stock::StockShape;
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "test".into(), Some(machine(300.0, Some([0.0, 0.0, -40.0])))).expect("machine"));
    // The part for the alignment: a block inside the stock.
    h.execute(&world, ImportModel::from_mesh("part", camcraft_app::geometry::cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 10.0))));
    let mut t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.rpm = 8000.0;
    t.feed = 400.0;
    t.holder_len = 100.0 - t.flute_len - t.shank_len;
    h.execute(&world, AddTool::new(&world, "EM 6", t).expect("tool"));
    // A posed op - the slot tilted to a 3+2 plane - so the track reads it.
    let slot = OpParams::Slot {
        a: Point2::new(-10.0, 0.0),
        b: Point2::new(10.0, 0.0),
        width: 6.0,
        floor_radius: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(35.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(19.5),
        stepdown: 0.5,
        stepover: 2.0,
        feed: 400.0,
        plunge_feed: 100.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        tilt: Some(Tilt { basis_version: 1, a_deg: -30.0, b_deg: 0.0, origin: [0.0; 3] }),
        extend_start: 0.0,
        extend_end: 0.0,
        picks: Default::default(),
    };
    // The op is not generated (a posed op on a turned setup is refused at
    // generation, #7971): the track reads the path as stored, so a hand-built path stands in.
    let path = Toolpath::new(vec![Move::new(MoveKind::Rapid, Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 0.0, 0.0), None)]);
    // (op, setup, part turn, stated WCS origin from the pivot)
    for (name, setup, turn, pivot) in [
        ("PLAIN", "Setup1", None, None),
        ("TURNED", "Setup2", Some([90.0, 0.0, 0.0]), None),
        ("PIVOTED", "Setup3", None, Some([0.0; 3])),
    ] {
        h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
        if let Some(deg) = turn {
            h.execute(&world, AlignPartToSetup::angles(&world, setup, deg).expect("turn"));
        }
        if let Some(v) = pivot {
            h.execute(&world, SetSetupWcsFromPivot::new(&world, setup, Some(v)).expect("pivot"));
        }
        let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at).expect("stock"));
        h.execute(&world, CreateOperation::new(&world, name, "EM 6", SrcRef::Stock, slot.clone()).expect("op"));
        let e = camcraft_app::model::find_by_name(&world, name).expect("the op");
        let op = camcraft_app::model::operation_of(&world, &e).expect("an op");
        match (name, camcraft_app::fixture::turning_chain_at(&world, Some(&e), &op, &path)) {
            ("PLAIN", Ok(_)) => {}
            ("TURNED", Err(why)) => {
                assert!(why.contains("the trunnion track is not judged"), "{why}");
                assert!(why.contains("holds the part turned") && why.contains("Setup2"), "{why}");
            }
            ("PIVOTED", Err(why)) => {
                assert!(why.contains("the trunnion track is not judged"), "{why}");
                assert!(why.contains("states its WCS origin from the rotary pivot") && why.contains("Setup3"), "{why}");
            }
            (other, res) => panic!("{other}: {}", if res.is_ok() { "the track was read".to_string() } else { format!("{:?}", res.err()) }),
        }
    }
}
