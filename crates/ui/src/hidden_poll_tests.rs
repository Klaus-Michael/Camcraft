//! Pins for #7432: with the window hidden no frame is drawn, and the
//! event loop's timer (`hidden_poll::wake`) alone takes over a finished
//! import and every round of a "Regenerate all" batch; the timer stops when
//! no worker is busy. Nothing here calls `drain_actions` or draws.
//!
//! Gate map (M4.4): covers ui::hidden_poll, ui::state_import_run
//! (poll_workers).
//! Provenance: our own tests over our own fixtures.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, ImportModel, SetStock, UpdateModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::hidden_poll::{INTERVAL, busy, wake};
use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

/// Wake as the hidden loop does until the timer stops (at most a minute).
/// Returns the number of wakes that asked for a next wake.
///
/// #8292: `seen` samples the state before each wake, not after it. One
/// wake polls the workers, lands a finished round and stages the next
/// round in one call, so a sample after the wake misses every round that
/// finished before it. The first round is staged before the first wake
/// exists; on a loaded machine it can land inside that first wake, and a
/// after-wake sample then sees only the later rounds. A sample before
/// the poll observes every staged round, finished or not.
fn run_hidden(state: &mut State, mut seen: impl FnMut(&State)) -> usize {
    let end = Instant::now() + Duration::from_secs(60);
    let mut timed = 0;
    loop {
        seen(state);
        let now = Instant::now();
        assert!(now < end, "the hidden loop did not end: {}", state.status);
        match wake(state, now) {
            Some(next) => {
                assert_eq!(next, now + INTERVAL, "the next wake is one interval on");
                timed += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            None => return timed,
        }
    }
}

/// A folder of its own for one test.
fn temp_dir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("camcraft-ui-7432-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// An ASCII STL of a box from the origin to (`dx`, `dy`, `dz`), wound
/// outward.
fn box_stl(dx: f64, dy: f64, dz: f64) -> String {
    let p = |x: f64, y: f64, z: f64| [x * dx, y * dy, z * dz];
    let quads = [
        ([0.0, 0.0, -1.0], [p(0., 0., 0.), p(0., 1., 0.), p(1., 1., 0.), p(1., 0., 0.)]),
        ([0.0, 0.0, 1.0], [p(0., 0., 1.), p(1., 0., 1.), p(1., 1., 1.), p(0., 1., 1.)]),
        ([0.0, -1.0, 0.0], [p(0., 0., 0.), p(1., 0., 0.), p(1., 0., 1.), p(0., 0., 1.)]),
        ([0.0, 1.0, 0.0], [p(0., 1., 0.), p(0., 1., 1.), p(1., 1., 1.), p(1., 1., 0.)]),
        ([-1.0, 0.0, 0.0], [p(0., 0., 0.), p(0., 0., 1.), p(0., 1., 1.), p(0., 1., 0.)]),
        ([1.0, 0.0, 0.0], [p(1., 0., 0.), p(1., 1., 0.), p(1., 1., 1.), p(1., 0., 1.)]),
    ];
    let mut out = String::from("solid box\n");
    for (n, q) in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            out.push_str(&format!(" facet normal {} {} {}\n  outer loop\n", n[0], n[1], n[2]));
            for v in tri {
                out.push_str(&format!("   vertex {} {} {}\n", v[0], v[1], v[2]));
            }
            out.push_str("  endloop\n endfacet\n");
        }
    }
    out.push_str("endsolid box\n");
    out
}

#[test]
fn no_timer_runs_when_no_worker_is_busy() {
    let mut state = State::new();
    assert!(!busy(&state));
    assert_eq!(wake(&mut state, Instant::now()), None, "an idle hidden window waits for an event");
    assert_eq!(state.doc_version, 0, "and the wake changed nothing");
}

#[test]
fn a_hidden_import_ends_without_a_frame() {
    let dir = temp_dir("import");
    let (part, bracket) = (dir.join("part.stl"), dir.join("bracket.stl"));
    std::fs::write(&part, box_stl(10.0, 10.0, 5.0)).expect("write part");
    std::fs::write(&bracket, box_stl(20.0, 8.0, 3.0)).expect("write bracket");
    let mut state = State::new();
    state.run(CommandKind::ImportFile(part));
    // #7432's premise, made deterministic: a file this small can land
    // between `run` and the first wake, which would leave the pin below
    // with nothing to poll and no timer to count. A second import queued
    // behind the first keeps a worker busy for the first wake either way,
    // and pins that a hidden wake starts the queue as well.
    state.run(CommandKind::ImportFile(bracket));
    assert!(state.import_in_progress(), "the imports run on their worker");
    let timed = run_hidden(&mut state, |_| {});
    assert!(timed >= 1, "the timer ran while an import was busy");
    for name in ["part", "bracket"] {
        assert!(model::find_by_name(&state.world, name).is_some(), "{name} imported: {}", state.status);
    }
    assert!(!busy(&state));
    assert_eq!(wake(&mut state, Instant::now()), None, "the timer stopped with the work");
    let _ = std::fs::remove_dir_all(&dir);
}

fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(10.0),
        cut_z: Height::fixed(4.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn status(state: &State, name: &str) -> OpStatus {
    operation::status_of(&state.world, &model::find_by_name(&state.world, name).expect(name))
}

#[test]
fn a_hidden_regenerate_all_lands_every_round_without_a_frame() {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let stock = SetStock::new(w, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock");
    state.history.execute(w, stock);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    state.history.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    for (name, params) in [("Face1", face()), ("Contour1", contour())] {
        let op = CreateOperation::new(w, name, TOOL, SrcRef::Entity("part".into()), params).expect(name);
        state.history.execute(w, op);
        state.history.execute(w, GenerateOperation::new(w, name).expect("generate"));
    }
    let update = UpdateModel::new(w, "part", cube(Point3::ZERO, Point3::new(12.0, 10.0, 5.0))).expect("update");
    state.history.execute(w, update);
    assert_eq!((status(&state, "Face1"), status(&state, "Contour1")), (OpStatus::Stale, OpStatus::Stale));
    let version = state.doc_version;
    state.gen_jobs.background = true;
    state.regenerate_all();
    assert!(state.gen_jobs.busy(), "the batch runs on the worker: {}", state.status);
    let mut rounds = std::collections::BTreeSet::new();
    run_hidden(&mut state, |s| {
        if let Some(run) = &s.gen_jobs.batch {
            rounds.insert(run.watch.round);
        }
    });
    assert!(rounds.len() >= 2, "the next round started without a frame: rounds {rounds:?}");
    assert_eq!((status(&state, "Face1"), status(&state, "Contour1")), (OpStatus::Ok, OpStatus::Ok), "{}", state.status);
    assert_eq!(state.status.as_str(), "regenerated 2 operation(s)");
    assert_eq!(state.doc_version, version + 1, "one landing");
    assert_eq!(wake(&mut state, Instant::now()), None, "the timer stopped with the batch");
}
