//! A tapered Lathe Threading operation through the document (issue
//! #5565): the plan's taper reaches the passes and the cycle record, the
//! Fanuc lathe post writes the taper words (G32 X Z F on every
//! half-turn; the G76 second block's R), a post with no taper word
//! refuses it by name, the gate's verdict passes the tapered path, a bad
//! taper is refused at the command door, and the key rides the project
//! file only when set - a straight thread's stream and file carry
//! nothing new. The kernel's own laws are pinned one crate down
//! (camcraft-motion's turning_thread_taper suite).
//!
//! Gate map (M4.4): covers camcraft_app::operation (the threading arm
//! with a taper, g76_start), camcraft_app::commands (the threading gate
//! on Edit), camcraft_app::posting (stream_records, post_setup),
//! post::post (THREAD TAPER, PARAM TaperThread, the taperThreading
//! gate), camcraft_app::project (the taper keys).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, LoadMachine, SelectPost,
    SetPostOptions, SetStock,
};
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::{Coolant, Machine};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::schema::{Location, PostOptions, PostRef, ThreadingOutput};
use camcraft_app::tools::catalog;
use camcraft_app::turning::{ThreadInfeed, PIPE_TAPER};
use camcraft_app::world::new_world;

const TAU: f64 = std::f64::consts::TAU;
const FANUC: &str = include_str!("../../../../assets/posts/fanuc-lathe.cps");
const CENTROID: &str = include_str!("../../../../assets/posts/centroid-lathe.cps");
const HAAS: &str = include_str!("../../../../assets/posts/haas-lathe.cps");
/// Crest radius at z 8, the big end toward the chuck.
const MAJOR: f64 = 6.0;
const PITCH: f64 = 2.0;
const DEPTH: f64 = 1.2;

fn crest(taper: f64, z: f64) -> f64 {
    crest_at(MAJOR, taper, z)
}

/// The crest radius at `z` of a thread whose crest is `major` at z 8.
fn crest_at(major: f64, taper: f64, z: f64) -> f64 {
    major - taper * 0.5 * (z - 8.0)
}

fn revolve(meridian: &[(f64, f64)]) -> Mesh {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut facets = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..16 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra <= 1e-12 {
                facets.push(Triangle::new(a1, b2, b1));
            } else if rb <= 1e-12 {
                facets.push(Triangle::new(a1, a2, b2));
            } else {
                facets.push(Triangle::new(a1, a2, b2));
                facets.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    Mesh::from_facets(facets)
}

/// A 60-degree V every 2.0 from z 8 to z 14, 1.2 deep, its crests and
/// roots on `taper` (crest `major` at z 8), ending at the free face so a
/// cycle starting at z 16 starts in free air.
fn threaded(taper: f64, major: f64) -> Mesh {
    let crest = |taper: f64, z: f64| crest_at(major, taper, z);
    let half = DEPTH * (30.0_f64).to_radians().tan();
    let big = crest(taper, 8.0 - half);
    let mut m = vec![(0.0, -26.0), (big, -26.0), (big, 8.0 - half)];
    let mut c = 8.0;
    while c <= 14.0 + 1e-9 {
        m.push((crest(taper, c) - DEPTH, c));
        m.push((crest(taper, c + half), c + half));
        if c + PITCH <= 14.0 + 1e-9 {
            m.push((crest(taper, c + PITCH - half), c + PITCH - half));
        }
        c += PITCH;
    }
    m.push((0.0, 14.0 + half));
    revolve(&m)
}

fn params(taper: f64) -> OpParams {
    OpParams::Threading {
        tolerance: 0.05,
        clearance_z: Height::fixed(24.0),
        top_z: Height::fixed(16.3),
        bottom_z: Height::fixed(7.7),
        pitch: PITCH,
        depth: DEPTH,
        infeed: 0.4,
        feed: 120.0,
        plunge_feed: 40.0,
        infeed_plan: ThreadInfeed { taper, ..ThreadInfeed::default() },
        hand: camcraft_app::cl::ThreadHand::Right,
        thread_spec: None,
        picks: Default::default(),
    }
}

/// The bar (tapered by `taper`) in bar stock on a lathe, the thread
/// generated at that taper, the Fanuc lathe post chosen.
fn thread_world(taper: f64) -> (World, History) {
    thread_world_at(taper, MAJOR)
}

/// [`thread_world`] with the crest `major` at z 8.
fn thread_world_at(taper: f64, major: f64) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let end_z = 14.0 + DEPTH * (30.0_f64).to_radians().tan();
    let at = Location { pos: Point3::new(0.0, 0.0, -26.0), ..Location::default() };
    let cmd = SetStock::new(&world, camcraft_app::stock::StockShape::Cylinder { diameter: 12.0, height: end_z + 26.0 }, at);
    history.execute(&world, cmd.expect("bar stock"));
    let lathe = Machine {
        model: "TestBench lathe".into(),
        vendor: "Camcraft Testbench".into(),
        kind: Some("lathe".into()),
        spindle_min: Some(25.0),
        spindle_max: Some(12000.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    };
    history.execute(&world, LoadMachine::new(&world, "lathe.mch".into(), Some(lathe)).expect("lathe"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "TD-1732-60").map(|(_, t)| t).expect("insert");
    history.execute(&world, AddTool::new(&world, "TD-1732-60", tool).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("bar", threaded(taper, major)));
    let cmd = CreateOperation::new(&world, "TH1", "TD-1732-60", SrcRef::Entity("bar".into()), params(taper));
    history.execute(&world, cmd.expect("create"));
    history.execute(&world, GenerateOperation::new(&world, "TH1").expect("generate"));
    let cmd = SelectPost::new(&world, PostRef::Named("Fanuc Lathe".into()));
    history.execute(&world, cmd.expect("lathe post"));
    (world, history)
}

fn g76() -> PostOptions {
    PostOptions { threading: ThreadingOutput::G76Cycle, ..PostOptions::default() }
}

/// (program, every warning) of a stream through `script`, gate-free.
fn post(world: &World, script: &str, records: &[cnc::Record], options: PostOptions) -> (String, Vec<String>) {
    let out = engine::run_with(
        script,
        &posting::machine_value(world),
        &cnc::serialize(records),
        &posting::options_value(options),
    )
    .expect("the script runs");
    (out.program, out.warnings)
}

fn x_of(line: &str) -> f64 {
    line.split(' ')
        .find_map(|w| w.strip_prefix('X'))
        .and_then(|v| v.parse().ok())
        .unwrap_or(f64::NAN)
}

#[test]
fn the_fanuc_g32_passes_write_the_taper_on_every_half_turn() {
    let (world, _h) = thread_world(PIPE_TAPER);
    let e = model::find_by_name(&world, "TH1").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok);
    let records = posting::stream_records(&world).expect("generated");
    let text = cnc::serialize(&records);
    assert!(text.contains(" TAPER 0.062500\n"), "the record states the taper: {text}");
    assert!(text.contains("PARAM TaperThread"), "the section says it is tapered: {text}");
    let (prog, warns) = post(&world, FANUC, &records, PostOptions::default());
    assert!(warns.is_empty(), "{warns:?}");
    let g32: Vec<&str> = prog.lines().filter(|l| l.starts_with("G32")).collect();
    // Three passes (0.4, 0.8, 1.2 deep) of four turns each, z 16 to 8.
    assert_eq!(g32.len(), 3 * 8, "{prog}");
    assert!(g32.iter().all(|l| l.starts_with("G32 X") && l.ends_with(" F2.")), "every half-turn states X: {prog}");
    // By hand: 1 mm of Z a half-turn at 1 in 16 is 0.0625 of diameter,
    // growing toward the chuck.
    for pair in g32.windows(2).filter(|w| !w[1].contains("Z15.")) {
        let d = x_of(pair[1]) - x_of(pair[0]);
        assert!((d - 0.0625).abs() < 0.002, "{pair:?}: {d}");
    }
    // The first half-turn of the first pass: z 16 -> 15, 0.4 below the
    // crest there (5.75 at z 16, 5.78125 at z 15): X 10.7625.
    assert!((x_of(g32[0]) - 2.0 * (crest(PIPE_TAPER, 15.0) - 0.4)).abs() < 0.0011, "{}", g32[0]);
    // The finished root at the big end: radius 4.8 at z 8.
    assert_eq!(g32.last().copied(), Some("G32 X9.6 Z8. F2."), "{prog}");
    // The in-app post, gate and verdict included, passes the tapered path.
    let path = std::env::temp_dir().join(format!("camcraft-taper-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    posting::post_setup(&world, &path).expect("a clean tapered thread posts through the gate");
    let gated = std::fs::read_to_string(&path).expect("written");
    let _ = std::fs::remove_file(&path);
    assert!(gated.contains("G32 X9.6 Z8. F2."), "{gated}");
}

#[test]
fn the_fanuc_g76_cycle_writes_the_taper_as_its_r_word() {
    let (world, mut history) = thread_world(PIPE_TAPER);
    history.execute(&world, SetPostOptions::new(&world, g76()).expect("G76 chosen"));
    let records = posting::stream_records(&world).expect("generated");
    let (prog, warns) = post(&world, FANUC, &records, g76());
    assert!(warns.is_empty(), "{warns:?}");
    // By hand: root Ø9.6 at Z8, the cycle from Z16 - the thread line's
    // radius at the start minus at the end: -(1/32) x 8 = -0.25.
    // The start point at the clearance radius, above the bar's big end
    // (crest 6.022 at z 7.3): X12.144.
    assert!(prog.contains("G00 X12.144 Z16.\nG76 P010000 Q400 R0.4\n"), "{prog}");
    assert!(prog.contains("G76 X9.6 Z8. R-0.25 P1200 Q400 F2.\n"), "{prog}");
    assert!(!prog.contains("G32"), "{prog}");
    // A straight thread's G76 block states no R.
    let (world, mut history) = thread_world(0.0);
    history.execute(&world, SetPostOptions::new(&world, g76()).expect("G76 chosen"));
    let records = posting::stream_records(&world).expect("generated");
    let (prog, _) = post(&world, FANUC, &records, g76());
    assert!(prog.contains("G76 X9.6 Z8. P1200 Q400 F2.\n"), "{prog}");
}

#[test]
fn a_post_with_no_taper_word_refuses_the_tapered_thread_by_name() {
    let (world, _h) = thread_world(PIPE_TAPER);
    let records = posting::stream_records(&world).expect("generated");
    for (name, script) in [("centroid", CENTROID), ("haas", HAAS)] {
        let (_, warns) = post(&world, script, &records, PostOptions::default());
        assert!(
            warns.iter().any(|w| w.contains("operation TH1") && w.contains("does not declare taperThreading")),
            "{name}: {warns:?}"
        );
    }
}

#[test]
fn a_straight_thread_carries_nothing_new() {
    let (world, _h) = thread_world(0.0);
    let records = posting::stream_records(&world).expect("generated");
    let text = cnc::serialize(&records);
    assert!(!text.contains("TAPER") && !text.contains("TaperThread"), "{text}");
    let file = std::env::temp_dir().join(format!("camcraft-taper-straight-{}.json", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("saved");
    let saved = std::fs::read_to_string(&file).expect("read");
    let _ = std::fs::remove_file(&file);
    assert!(!saved.contains("\"taper\"") && !saved.contains("infeed_plan"), "a straight thread writes no key");
}

#[test]
fn the_taper_rides_the_project_file() {
    let (world, _h) = thread_world(PIPE_TAPER);
    let file = std::env::temp_dir().join(format!("camcraft-taper-{}.json", std::process::id()));
    camcraft_app::project::save(&world, &file).expect("saved");
    let saved = std::fs::read_to_string(&file).expect("read");
    assert_eq!(saved.matches("\"taper\"").count(), 2, "the plan and its record carry the taper, nothing else");
    let other = new_world();
    camcraft_app::project::load(&other, &file).expect("loaded");
    let _ = std::fs::remove_file(&file);
    let e = model::find_by_name(&other, "TH1").expect("op");
    let o = model::operation_of(&other, &e).expect("operation");
    let OpParams::Threading { infeed_plan, .. } = &o.params else { unreachable!() };
    assert_eq!(infeed_plan.taper, PIPE_TAPER);
    assert_eq!(camcraft_app::operation::status_of(&other, &e), OpStatus::Ok, "the loaded cache matches its plan");
    let path = model::toolpath_of(&other, &e).expect("cache").path;
    assert_eq!(path.threads.len(), 1);
    assert_eq!(path.threads[0].taper, PIPE_TAPER);
}

#[test]
fn a_bad_taper_is_refused_at_the_command_door() {
    let (world, _h) = thread_world(0.0);
    for (bad, says) in [(f64::NAN, "not a number"), (1.0, "too steep"), (-3.0, "too steep")] {
        let err = EditOperationParams::new(&world, "TH1", params(bad)).err().map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|e| e.contains("taper") && e.contains(says)), "{bad}: {err:?}");
    }
}

#[path = "thread_taper_edges.rs"]
mod edges;
