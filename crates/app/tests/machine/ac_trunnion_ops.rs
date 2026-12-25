//! #1973 (milestone 4): the operations that turn the work - the
//! multi-axis kinds, the rotary kinds, each 3+2 plane (a `Tilt`) and the
//! cross drill (`first_traverse_posed`'s own list) - ride the machine's
//! turning chain on an AC table-table trunnion: the post gate judges
//! their fixed steel where the trunnion puts the tool, and a strike
//! blocks the post by the op's name. An upright op, or the same tilt on
//! a machine whose rotaries do not nest, keeps the one-line laws.
//! Provenance: our own tests over our own commands and the invented
//! trunnion of `ac_trunnion_swing` (round numbers, vendor "Camcraft").
//!
//! Gate map (M4.4): covers app::fixture (turning_chain_of), app::fixture_struck, app::posting (verification_gate), operation::first_traverse_posed.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History,
    ImportModel, LoadMachine, SelectPost, SetFixtureFixed, SetSetupWcsFromPivot, SetStock, TagFixture,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::machine::Machine;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::verify::{TurningChain, Warning, Workholding};
use flecs_ecs::prelude::World;

use super::ac_trunnion_swing::machine;

const OFFSET: Option<[f64; 3]> = Some([0.0, 0.0, -40.0]);
/// The tool: flute, shank and holder, 100 mm from nose to tip.
const LEN: f64 = 100.0;

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

/// The 40 x 40 x 20 block on the platter, one slot over it tilted to
/// `tilt` (A, B degrees; None upright).
pub(crate) fn doc(m: Machine, tilt: Option<(f64, f64)>) -> World {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(m)), "machine"));
    h.execute(&world, ok(SelectPost::new(&world, PostRef::Named("Mach4".into())), "post"));
    let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
    h.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at), "stock"));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.rpm = 8000.0;
    t.feed = 400.0;
    t.holder_len = LEN - t.flute_len - t.shank_len;
    h.execute(&world, ok(AddTool::new(&world, "EM 6", t), "tool"));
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
        tilt: tilt.map(|(a_deg, b_deg)| Tilt { basis_version: 1, a_deg, b_deg, origin: [0.0; 3] }),
        extend_start: 0.0,
        extend_end: 0.0,
        picks: Default::default(),
    };
    h.execute(&world, ok(CreateOperation::new(&world, "SLOT", "EM 6", SrcRef::Stock, slot), "op"));
    h.execute(&world, ok(GenerateOperation::new(&world, "SLOT"), "generate"));
    world
}

/// The op, its cached path and its turning chain.
pub(crate) fn chain_of(world: &World) -> (camcraft_app::schema::Operation, camcraft_app::cl::Toolpath, Option<TurningChain>) {
    let e = model::find_by_name(world, "SLOT").expect("the op");
    let op = model::operation_of(world, &e).expect("an op");
    let path = model::toolpath_of(world, &e).expect("generated: a tilt on the trunnion is not refused").path;
    let chain = camcraft_app::fixture::turning_chain_of(world, &e, &op, &path).expect("a track the post matches");
    (op, path, chain)
}

#[test]
fn a_tilted_op_on_the_trunnion_generates_and_rides_the_chain() {
    let world = doc(machine(300.0, OFFSET), Some((-30.0, 0.0)));
    let (_, path, chain) = chain_of(&world);
    assert!(path.moves.iter().any(|m| m.axis.is_some_and(|a| a[2] < 0.999)), "the path leans");
    let chain = chain.expect("a tilted op on nested rotaries rides the chain");
    assert_eq!(chain.links.len(), 2);
    assert_eq!(chain.links[0].name, "A");
    let a = chain.links[0].line.origin;
    assert!((a.x, a.y, a.z) == (0.0, 0.0, 40.0), "the A line 40 mm over the platter: {a:?}");
    assert!(!chain.track.is_empty(), "the post's solver tracks the leaning moves");
    // Every stretch stands the tool upright on the machine.
    for s in &chain.track {
        for (j, ax) in s.joints.iter().zip(s.axis) {
            let up = chain.turn(j, ax).expect("turned");
            assert!(up[0].hypot(up[1]) < 1e-6 && up[2] > 0.0, "move {}: {up:?}", s.at);
        }
    }
}

#[test]
fn only_ops_that_turn_the_work_on_nested_rotaries_ride_a_chain() {
    // Upright: the frames agree, the one-line laws judge.
    let world = doc(machine(300.0, OFFSET), None);
    assert!(chain_of(&world).2.is_none());
    // The same tilt where the rotaries do not nest (C beside A, not in
    // it): no chain - the stacked law of #1107 keeps it.
    let mut m = machine(300.0, Some([0.0; 3]));
    for a in m.axes.iter_mut().filter(|a| a.rotary) {
        a.parent = None;
        a.chain_order = None;
        a.offset = None;
        a.pivot = None;
    }
    let world = doc(m, Some((-30.0, 0.0)));
    assert!(chain_of(&world).2.is_none());
}

/// A small fixed box inside the machine-frame holder (44 mm across) of
/// the first tracked feed, 18 mm to its -Y side - the trunnion frame's
/// cross member. In the path frame the tilted holder leans the other
/// way, toward +Y, past the box.
fn frame_box(chain: &TurningChain, path: &camcraft_app::cl::Toolpath) -> (usize, Point3) {
    let s = chain
        .track
        .iter()
        .find(|s| path.moves.get(s.at).is_some_and(|m| m.kind == camcraft_app::cl::MoveKind::Feed))
        .expect("a tracked cut");
    let tip = chain.place(&s.joints[0], s.tip[0]).expect("placed");
    (s.at, Point3::new(tip.x, tip.y - 18.0, tip.z + LEN - 10.0))
}

#[test]
fn a_holder_strike_on_the_trunnion_frame_blocks_the_post_by_name() {
    let world = doc(machine(300.0, OFFSET), Some((-30.0, 0.0)));
    let (op, path, chain) = chain_of(&world);
    let chain = chain.expect("a chain");
    let (cut, c) = frame_box(&chain, &path);
    let lo = Point3::new(c.x - 2.0, c.y - 2.0, c.z - 2.0);
    let hi = Point3::new(c.x + 2.0, c.y + 2.0, c.z + 2.0);
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("frame", cube(lo, hi)));
    h.execute(&world, ok(TagFixture::new(&world, "frame", None), "tag"));
    h.execute(&world, ok(SetFixtureFixed::new(&world, "frame", true), "fixed"));
    // The gate judges it where the trunnion puts the holder: struck, by name.
    let hits: Vec<String> = verification_gate(&world).into_iter().filter(|p| p.contains("strikes a fixture")).collect();
    assert!(!hits.is_empty(), "{:?}", verification_gate(&world));
    assert!(hits.iter().all(|p| p.starts_with("SLOT: ")), "{hits:?}");
    // The gate's own per-op law (the post gate's and the struck-fixture
    // view's) is the one that reads the chain.
    let (turning, fixed) = camcraft_app::fixture::workholding_for(&world, op.setup.as_deref());
    let gate = ok(camcraft_app::fixture_struck::op_hits(&world, &op, &path, &turning, &fixed, &[]), "judged");
    assert!(!gate.is_empty(), "the gate's law strikes the frame");
    // Read in the path frame (no chain) the tilted cut passes the same
    // steel: the chain is what finds it.
    let tool = model::find_by_name(&world, "EM 6").and_then(|t| model::tool_of(&world, &t)).expect("tool");
    let geom = tool.geom();
    let holder = camcraft_app::tool_body::stack(&geom, None);
    let blind = Workholding { a_turn_short: false, turning: &turning, fixed: &fixed, axis: None, chain: None };
    let b = camcraft_app::fixture_struck::path_hits(&path, (&geom, &holder), &blind, None, &[]);
    let at = |ws: &[Warning]| ws.iter().any(|w| matches!(w, Warning::FixtureHit { at, .. } if *at == cut));
    assert!(at(&gate) && !at(&b), "the cut is struck on the machine only: {gate:?} / {b:?}");
    let out = std::env::temp_dir().join(format!("camcraft_ac1973_frame_{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(&world, &out).expect_err("never silently posted");
    assert!(err.contains("SLOT: ") && err.contains("strikes a fixture"), "{err}");
}

#[test]
fn a_turned_or_contradicting_setup_refuses_the_posed_traverse_by_name() {
    // #7971 audit: the posed first traverse reads the work through the
    // turning chain's poses. A posed op on a chain machine whose setup
    // states a zero that is not the meeting point is refused at
    // generation by the chain's own reading - never traversed as if the
    // frame agreed. A setup that holds the part turned never reaches that
    // reading: the tilted-plane clause of `setup_align::generation_problem`
    // (the collect door, job.rs) intercepts it first and refuses by name;
    // this test pins both refusals and their order. The plain setup is the
    // control: the same op generates.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(machine(300.0, OFFSET))), "machine"));
    h.execute(&world, ok(SelectPost::new(&world, PostRef::Named("Mach4".into())), "post"));
    // The part for the alignment: a block inside the stock.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 10.0))));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.rpm = 8000.0;
    t.feed = 400.0;
    t.holder_len = LEN - t.flute_len - t.shank_len;
    h.execute(&world, ok(AddTool::new(&world, "EM 6", t), "tool"));
    // The slot tilted to a 3+2 plane - a posed kind, so the traverse law reads it.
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
    // (op, setup, part turn, stated WCS origin from the pivot)
    let tail = "the first traverse over the work the rotaries turn cannot be judged";
    for (name, setup, turn, pivot) in [
        ("PLAIN", "Setup1", None, None),
        ("TURNED", "Setup2", Some([90.0, 0.0, 0.0]), None),
        ("PIVOTED", "Setup3", None, Some([0.0; 3])),
    ] {
        h.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
        if let Some(deg) = turn {
            h.execute(&world, ok(AlignPartToSetup::angles(&world, setup, deg), "turn"));
        }
        if let Some(v) = pivot {
            h.execute(&world, ok(SetSetupWcsFromPivot::new(&world, setup, Some(v)), "pivot"));
        }
        let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
        h.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at), "stock"));
        h.execute(&world, ok(CreateOperation::new(&world, name, "EM 6", SrcRef::Stock, slot.clone()), "op"));
        match (name, GenerateOperation::new(&world, name)) {
            ("PLAIN", Ok(cmd)) => {
                h.execute(&world, cmd);
            }
            ("TURNED", Err(e)) => {
                let t = format!("{e:?}");
                // The collect door's aligned-setup law, not the chain's
                // reading: a tilted plane on a turned part is refused
                // before the first traverse reads the chain (job.rs).
                assert!(
                    t.contains("holds the part turned")
                        && t.contains("Setup2")
                        && t.contains("a tilted plane is not supported yet in an aligned setup"),
                    "{t}"
                );
            }
            ("PIVOTED", Err(e)) => {
                let t = format!("{e:?}");
                assert!(t.contains("states its WCS origin from the rotary pivot") && t.contains("Setup3") && t.contains(tail), "{t}");
            }
            (other, res) => panic!("{other}: {}", match res { Ok(_) => "generation succeeded".to_string(), Err(e) => format!("{e:?}") }),
        }
    }
}
