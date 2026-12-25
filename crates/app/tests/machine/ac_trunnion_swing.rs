//! #1973 (milestone 3): the index-swing clauses on a table-table AC
//! trunnion. The A cradle carries the C platter (the `.mch` tree nests C
//! in A); the machine file's C `offset` puts the A line 40 mm over the
//! platter centre, where the WCS origin sits (the 3+2 post's setup law).
//! The work - turned on C as well - sweeps about that real A line: the
//! tool at the safe Z, the face the trunnion stands on and the standing
//! steel are judged there, never about the WCS origin. Two rotaries no
//! longer make the face "not judged"; a strike refuses the post by name;
//! an unstated offset is named, never read as zero.
//! Provenance: our own tests over our own commands and an invented
//! trunnion file (round numbers, vendor "Camcraft"); RS-274 / ISO 841
//! rotary lettering; rigid motion about fixed lines.
//!
//! Gate map (M4.4): covers app::posting (index_swing, swing_standing, swing_chain, verification_gate), app::fixture (chain_links, chain_turning).

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine,
    SelectPost, SetFixtureFixed, SetSetupWcsFromPivot, SetSetupWorkOffset, SetStock, TagFixture,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Point3};
use camcraft_app::machine::{parse_mch, Machine};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::index_swing::MARGIN_MM;
use camcraft_app::posting::verification_gate;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use flecs_ecs::prelude::World;

/// An invented desktop trunnion: an A cradle about X bolted to the bed,
/// carrying a C platter about Z whose centre stands 40 mm under the A
/// line (C `offset` (0, 0, -40)); the spindle nose 200 mm over the A
/// line at the safe Z, the A line `face` mm over the bed.
fn trunnion(face: f64, offset: Option<[f64; 3]>) -> String {
    let off = offset.map_or(String::new(), |o| format!(r#""offset": [{}, {}, {}],"#, o[0], o[1], o[2]));
    format!(
        r#"{{
  "general": {{ "model": "TEST AC TRUNNION", "vendor": "Camcraft", "kind": "mill" }},
  "kinematics": {{ "default": {{
    "units": {{ "length": "mm", "angle": "degrees" }},
    "sign_convention": "tool_rh",
    "parts": [{{ "id": "base", "name": "table", "type": "table", "parts": [
      {{ "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "pivot": [0.0, 0.0, -200.0],
        "travel": {{ "min": -120.0, "max": 120.0 }}, "nose_to_axis": 200.0, "axis_to_table": {face},
        "parts": [{{ "id": "c", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0], {off}
          "travel": {{ "min": -360.0, "max": 360.0 }} }}] }},
      {{ "id": "x", "name": "X", "type": "linear", "travel": {{ "min": -200.0, "max": 200.0 }},
        "parts": [{{ "id": "y", "name": "Y", "type": "linear", "travel": {{ "min": -150.0, "max": 150.0 }} }}] }},
      {{ "id": "z", "name": "Z", "type": "linear", "travel": {{ "min": -200.0, "max": 200.0 }}, "safe_retract": 0.0,
        "parts": [{{ "id": "head", "name": "head", "type": "head",
          "spindle": {{ "min_speed": 1000.0, "max_speed": 20000.0 }} }}] }}
    ] }}]
  }} }},
  "controller": {{ "rtcp": false, "synced_configuration": {{ "parts": {{
    "X": {{ "coordinate": 0 }}, "Y": {{ "coordinate": 1 }}, "Z": {{ "coordinate": 2 }},
    "A": {{ "coordinate": 3 }}, "C": {{ "coordinate": 4 }}
  }} }} }},
  "tooling": {{ "number_of_tools": 8 }}
}}"#
    )
}

const OFFSET: Option<[f64; 3]> = Some([0.0, 0.0, -40.0]);

fn ok<T, E: std::fmt::Debug>(r: Result<T, E>, what: &str) -> T {
    r.unwrap_or_else(|e| panic!("{what}: {e:?}"))
}

/// Select a user's copy of the built-in Mach4 post that declares the
/// non-RTCP trunnion pass (`trunnionInverseKinematics = true`): the post
/// the track follows. No shipped post declares it. Each call writes its
/// own file: tests run in parallel, and the post is read again at every
/// check, so a shared file would be read while another test rewrites it.
pub(crate) fn pass_post(world: &World, tag: &str) {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let text = camcraft_app::posting::builtin_post_text("Mach4").expect("mach4.cps");
    let path = std::env::temp_dir().join(format!("camcraft_ac1973_pass_{tag}_{}_{n}.cps", std::process::id()));
    std::fs::write(&path, format!("{text}\nvar trunnionInverseKinematics = true;\n")).expect("write the user's post");
    let post = PostRef::File(path.to_string_lossy().into_owned());
    History::default().execute(world, ok(SelectPost::new(world, post), "the declaring post"));
}

pub(crate) fn machine(face: f64, offset: Option<[f64; 3]>) -> Machine {
    let m = ok(parse_mch(&trunnion(face, offset)), "the test trunnion parses");
    let c = m.axes.iter().find(|a| a.name == "C").expect("a C");
    assert_eq!(c.parent.as_deref(), Some("A"), "the tree nests C in A");
    assert!(m.axes.iter().filter(|a| a.rotary).all(|a| a.turns_part == Some(true)), "both turn the work");
    m
}

/// A 40 x 40 x 20 block on the platter (its bottom on the WCS origin's
/// plane, centred on the C line), one 6 mm end mill `len` mm from nose
/// to tip, one upright slot over the block.
pub(crate) fn doc(m: Machine, len: f64) -> World {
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
    t.holder_len = len - t.flute_len - t.shank_len;
    assert!(t.holder_len > 0.0);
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
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        picks: Default::default(),
    };
    h.execute(&world, ok(CreateOperation::new(&world, "SLOT", "EM 6", SrcRef::Stock, slot), "op"));
    h.execute(&world, ok(GenerateOperation::new(&world, "SLOT"), "generate"));
    world
}

/// The block's sweep about the A line 40 mm over the platter, through
/// every C turn: its bottom corners, 40 mm under the line and 20 * sqrt 2
/// off the C line - sqrt(40^2 + 800).
pub(crate) fn swept() -> f64 {
    (1600.0_f64 + 800.0).sqrt()
}

pub(crate) fn lines(world: &World, needle: &str) -> Vec<String> {
    verification_gate(world).into_iter().filter(|p| p.contains(needle)).collect()
}

fn refused_post(world: &World, tag: &str, needle: &str) {
    let out = std::env::temp_dir().join(format!("camcraft_ac1973_{tag}_{}.nc", std::process::id()));
    let err = camcraft_app::posting::post_setup(world, &out).expect_err("never silently posted");
    assert!(err.contains(needle), "{err}");
    assert!(!out.exists(), "a refused post writes nothing");
}

#[test]
fn the_tool_at_the_safe_z_is_judged_against_the_sweep_about_the_real_a_line() {
    let r = swept();
    // 4 mm inside the margin: refused, by the op's name, about the A line.
    let world = doc(machine(300.0, OFFSET), 200.0 - r - MARGIN_MM + 4.0);
    let swing = lines(&world, "index turns the work");
    assert_eq!(swing.len(), 1, "{:?}", verification_gate(&world));
    assert!(swing[0].starts_with("SLOT: the A0.000 index turns the work under the tool"), "{}", swing[0]);
    assert!(swing[0].contains(&format!("sweep {r:.3} mm")), "{}", swing[0]);
    assert!(swing[0].contains("about the A centerline through every C turn"), "{}", swing[0]);
    assert!(swing[0].contains("a clearance of 1.000 mm"), "{}", swing[0]);
    refused_post(&world, "nose", "index turns the work");
    // 4 mm outside it: nothing to say, and no refusal about the line.
    let world = doc(machine(300.0, OFFSET), 200.0 - r - MARGIN_MM - 4.0);
    let gate = verification_gate(&world);
    assert!(gate.iter().all(|p| !p.contains("index") && !p.contains("pivot")), "{gate:?}");
}

#[test]
fn the_offset_is_used_not_assumed_zero() {
    // The same tool on the same trunnion with the C offset stated as
    // zero (the A line through the platter centre) clears: the sweep is
    // then the block's reach from the origin, sqrt(3) * 20.
    let len = 200.0 - swept() - MARGIN_MM + 4.0;
    let world = doc(machine(300.0, Some([0.0; 3])), len);
    assert!(lines(&world, "index turns the work").is_empty(), "{:?}", verification_gate(&world));
    // Unstated: named, never judged as if zero.
    let world = doc(machine(300.0, None), len);
    let named = lines(&world, "states no offset");
    assert_eq!(named.len(), 1, "{:?}", verification_gate(&world));
    assert!(named[0].starts_with("SLOT: "), "{}", named[0]);
    assert!(named[0].contains("rotary C states no offset from A's pivot"), "{}", named[0]);
    assert!(named[0].contains("not judged"), "{}", named[0]);
}

#[test]
fn the_face_under_the_trunnion_is_judged_not_named_unjudged() {
    let r = swept();
    let short = 150.0;
    // The A line 4 mm short of the margin over the bed: refused by name.
    let world = doc(machine(r + MARGIN_MM - 4.0, OFFSET), short);
    let face = lines(&world, "swings the work into the face");
    assert_eq!(face.len(), 1, "{:?}", verification_gate(&world));
    assert!(face[0].starts_with("SLOT: the A0.000 index swings the work into the face the rotary stands on"), "{}", face[0]);
    assert!(face[0].contains(&format!("sweep {r:.3} mm about the A centerline")), "{}", face[0]);
    assert!(face[0].contains("a clearance of 1.000 mm"), "{}", face[0]);
    let report = camcraft_app::posting::verification_report(&world);
    assert!(
        report.not_judged.as_deref().is_none_or(|l| !l.contains("more than one rotary")),
        "two nested rotaries are judged: {:?}",
        report.not_judged
    );
    refused_post(&world, "face", "swings the work into the face");
    // 4 mm clear of it: silent.
    let world = doc(machine(r + MARGIN_MM + 4.0, OFFSET), short);
    assert!(lines(&world, "swings the work into").is_empty(), "{:?}", verification_gate(&world));
}

/// A fixed (standing) box `name` from `lo` to `hi`.
fn stand(world: &World, name: &str, lo: Point3, hi: Point3) {
    let mut h = History::default();
    h.execute(world, ImportModel::from_mesh(name, cube(lo, hi)));
    h.execute(world, ok(TagFixture::new(world, name, None), "tag"));
    h.execute(world, ok(SetFixtureFixed::new(world, name, true), "fixed"));
}

#[test]
fn standing_steel_is_judged_by_its_distance_from_the_real_a_line() {
    let r = swept();
    let world = doc(machine(300.0, OFFSET), 150.0);
    // The cradle's side plate beyond the work along A: clear, however
    // close to the line (the work's span along A is 20 * sqrt 2 each way).
    stand(&world, "side", Point3::new(35.0, -60.0, 0.0), Point3::new(45.0, 60.0, 80.0));
    // A bridge 70 mm under the A line: clear of the 49 mm sweep - read
    // about the origin it would stand 30 mm off, inside the sphere.
    stand(&world, "bridge", Point3::new(-30.0, -60.0, -40.0), Point3::new(30.0, 60.0, -30.0));
    assert!(lines(&world, "swings the work into").is_empty(), "{:?}", verification_gate(&world));
    // A riser 52 mm under the A line: inside the sweep plus the margin.
    stand(&world, "riser", Point3::new(-30.0, -60.0, -20.0), Point3::new(30.0, 60.0, -12.0));
    let hit = lines(&world, "swings the work into standing fixture");
    assert_eq!(hit.len(), 1, "{hit:?}");
    assert!(hit[0].starts_with("SLOT: the A0.000 index swings the work into standing fixture riser"), "{}", hit[0]);
    assert!(hit[0].contains(&format!("sweeps {r:.3} mm about the A centerline through every C turn")), "{}", hit[0]);
    assert!(hit[0].contains("riser stands 52.000 mm from it"), "{}", hit[0]);
    refused_post(&world, "riser", "standing fixture riser");
}

/// The machine with its sign convention and zero offsets restated.
fn signed(sign: &str, zeros: (f64, f64)) -> Machine {
    let text = trunnion(300.0, OFFSET).replace(r#""sign_convention": "tool_rh""#, &format!(r#""sign_convention": "{sign}""#));
    let mut m = ok(parse_mch(&text), "parses");
    for a in m.axes.iter_mut() {
        match a.name.as_str() {
            "A" => a.zero_offset = Some(zeros.0),
            "C" => a.zero_offset = Some(zeros.1),
            _ => {}
        }
    }
    m
}

#[test]
fn the_chain_places_the_work_exactly_as_the_post_solver_does() {
    use camcraft_app::fixture_chain::{chain_of, ChainRead};
    use camcraft_app::verify::TurningChain;
    use camcraft_post::kinematics::{forward_machine, PartPose};
    let wcs = [10.0, -5.0, 3.0];
    for sign in ["tool_rh", "table_rh"] {
        for zeros in [(0.0, 0.0), (10.0, -45.0)] {
            let ChainRead::Chain(cm) = chain_of(&signed(sign, zeros)) else { panic!("a chain") };
            let chain = TurningChain { links: camcraft_app::fixture::chain_links(&cm, wcs), track: Vec::new() };
            for (a, c) in [(0.0, 0.0), (-30.0, 45.0), (90.0, -120.0), (-110.0, 300.0)] {
                for p in [[0.0, 0.0, 0.0], [12.0, -7.0, 18.0], [-20.0, 20.0, 0.0]] {
                    let (mach, _) = ok(forward_machine(&cm.cfg, PartPose { tip: p, axis: [0.0, 0.0, 1.0] }, a, c), "fk");
                    let j = [cm.physical(0, a), cm.physical(1, c)];
                    let q = chain.place(&j, Point3::new(p[0] + wcs[0], p[1] + wcs[1], p[2] + wcs[2])).expect("placed");
                    let d = (q.x - wcs[0] - mach.xyz[0]).hypot(q.y - wcs[1] - mach.xyz[1]).hypot(q.z - wcs[2] - mach.xyz[2]);
                    assert!(d < 1e-9, "{sign} {zeros:?} A{a} C{c} {p:?}: {d}");
                }
            }
        }
    }
}

#[test]
fn the_solved_track_stands_every_tilted_pose_upright() {
    use camcraft_app::cl::{Move, MoveKind, Toolpath};
    use camcraft_app::fixture_chain::{chain_of, ChainRead};
    let tilt = |deg: f64, az: f64| {
        let (s, c) = deg.to_radians().sin_cos();
        let (sa, ca) = az.to_radians().sin_cos();
        [s * ca, s * sa, c]
    };
    let p0 = Point3::new(0.0, 0.0, 60.0);
    let p1 = Point3::new(10.0, 5.0, 20.0);
    let path = Toolpath::new(vec![
        Move::new(MoveKind::Rapid, p0, p0, None).with_axis([0.0, 0.0, 1.0]),
        Move::new(MoveKind::Rapid, p0, p0, None).with_axis(tilt(30.0, 60.0)),
        Move::new(MoveKind::Feed, p0, p1, Some(300.0)).with_axis(tilt(45.0, 120.0)),
        Move::new(MoveKind::Rapid, p1, p0, None).with_axis([0.0, 0.0, 1.0]),
    ]);
    for sign in ["tool_rh", "table_rh"] {
        let ChainRead::Chain(cm) = chain_of(&signed(sign, (10.0, -45.0))) else { panic!("a chain") };
        let chain = camcraft_app::fixture::chain_turning(&cm, &path, [0.0; 3], camcraft_app::fixture_chain::Posting::Indexed);
        assert!(!chain.track.is_empty(), "{sign}: tracked");
        assert!(chain.track.iter().all(|s| s.at >= 1), "the upright first move is left to the path frame");
        for s in &chain.track {
            for (j, a) in s.joints.iter().zip(s.axis) {
                let up = chain.turn(j, a).expect("turned");
                assert!(up[0].hypot(up[1]) < 1e-6 && up[2] > 0.0, "{sign} move {}: {up:?}", s.at);
            }
        }
    }
}

/// #7971 audit pin: one block in three setups on the one chain machine.
/// The plain setup reads the chain and sweeps the number the
/// single-setup pin pins; the setup that holds the part turned is
/// refused by name before any read; the setup whose stated zero
/// contradicts the chain's meeting point is refused by name too. The
/// sweep must be the same number: exactly one setup computes it, and a
/// refused setup names the setup, never a number.
#[test]
fn the_turned_setup_is_refused_by_name_and_the_known_zero_sweeps_the_same_number() {
    let r = swept();
    let len = 200.0 - r - MARGIN_MM + 4.0;
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ok(LoadMachine::new(&world, "test".into(), Some(machine(300.0, OFFSET))), "machine"));
    h.execute(&world, ok(SelectPost::new(&world, PostRef::Named("Mach4".into())), "post"));
    // The part for the alignment: a block inside the stock. The stock's
    // corners dominate the sweep (as in the single-setup pin, whose
    // block is the stock), so the number below does not move.
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-15.0, -15.0, 0.0), Point3::new(15.0, 15.0, 10.0))));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    t.diameter = 6.0;
    t.shank_d = 6.0;
    t.rpm = 8000.0;
    t.feed = 400.0;
    t.holder_len = len - t.flute_len - t.shank_len;
    assert!(t.holder_len > 0.0);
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
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        picks: Default::default(),
    };
    // (setup, op, part turn, stated WCS origin from the pivot, offset slot)
    for (s, name, turn, pivot, slot_n) in [
        ("Setup1", "SLOT", None, None, 0usize),
        ("Setup2", "TURNED", Some([90.0, 0.0, 0.0]), None, 1usize),
        ("Setup3", "PIVOTED", None, Some([0.0; 3]), 2usize),
    ] {
        h.execute(&world, ok(CreateSetup::new(&world, None, None), "setup"));
        h.execute(&world, ok(SetSetupWorkOffset::new(&world, s, Some(slot_n)), "G54"));
        if let Some(deg) = turn {
            h.execute(&world, ok(AlignPartToSetup::angles(&world, s, deg), "turn"));
            assert!(camcraft_app::setup_align::stored(&world, s).is_some(), "the turn is stored");
        }
        // #5455: the origin on the A B pivot - a figure the chain's lines
        // never read, and one that contradicts their meeting point 40 mm
        // over the origin (the C offset (0, 0, -40)).
        if let Some(v) = pivot {
            h.execute(&world, ok(SetSetupWcsFromPivot::new(&world, s, Some(v)), "pivot"));
        }
        let at = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Location::default() };
        h.execute(&world, ok(SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, at), "stock"));
        h.execute(&world, ok(CreateOperation::new(&world, name, "EM 6", SrcRef::Stock, slot.clone()), "op"));
        h.execute(&world, ok(GenerateOperation::new(&world, name), "generate"));
    }
    // The plain setup reads the chain: the sweep is the same number the
    // single-setup pin pins, and it is the only sweep in the document.
    let swing = lines(&world, "index turns the work");
    assert_eq!(swing.len(), 1, "{:?}", verification_gate(&world));
    assert!(swing[0].starts_with("SLOT: the A0.000 index turns the work under the tool"), "{}", swing[0]);
    assert!(swing[0].contains(&format!("sweep {r:.3} mm")), "{}", swing[0]);
    assert!(swing[0].contains("a clearance of 1.000 mm"), "{}", swing[0]);
    assert_eq!(lines(&world, &format!("sweep {r:.3}")).len(), 1, "{:?}", verification_gate(&world));
    // The turned setup is refused by name, before any read: no sweep.
    let turned = lines(&world, "holds the part turned");
    assert_eq!(turned.len(), 1, "{:?}", verification_gate(&world));
    assert!(turned[0].starts_with("TURNED: setup 'Setup2' holds the part turned"), "{}", turned[0]);
    assert!(turned[0].contains("its index swing is not judged, so the post is refused"), "{}", turned[0]);
    assert!(!turned[0].contains(&format!("sweep {r:.3}")), "{}", turned[0]);
    // The stated zero that contradicts the chain's meeting point is
    // refused by name too: no sweep.
    let stated = lines(&world, "states its WCS origin from the rotary pivot");
    assert_eq!(stated.len(), 1, "{:?}", verification_gate(&world));
    assert!(
        stated[0].starts_with("PIVOTED: setup 'Setup3' states its WCS origin from the rotary pivot ([0.000, 0.000, 0.000])"),
        "{}",
        stated[0]
    );
    assert!(stated[0].contains("its index swing is not judged, so the post is refused"), "{}", stated[0]);
    assert!(!stated[0].contains(&format!("sweep {r:.3}")), "{}", stated[0]);
    // The standing clause names both setups not judged; the post is
    // refused by name and writes nothing.
    let report = camcraft_app::posting::verification_report(&world);
    let nj = report.not_judged.unwrap_or_default();
    assert!(nj.contains("holds the part turned"), "{nj}");
    assert!(nj.contains("states its WCS origin from the rotary pivot"), "{nj}");
    refused_post(&world, "audit", "holds the part turned");
}
