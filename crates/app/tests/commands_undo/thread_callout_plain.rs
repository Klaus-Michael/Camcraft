//! #6374 (S6): to each hole operation, the bore of a replaced thread is a plain
//! hole of the tap-drill size. On the plate, the replaced M8x1.25 (x 26) and
//! the plain 6.8 mm hole (x 42) give the same hole and the same path, 16 mm
//! apart in X: no move is added and no depth is lost. A thread mill takes the
//! basic minor radius of the callout and cuts to the nominal major diameter,
//! not to the one that the wider bore would give. A save and an open keep the
//! paths current. The project step of a replaced thread stands above the
//! maximum chip load step of a tool.
//! Provenance: our own pins over `testdata/models/plate/thread_plate.step`.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::drilling::{Hole, recognize};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{OpParams, OpStatus, status_of};
use camcraft_app::{model, posting, project, thread_callout_ops, thread_callouts};
use serde_json::{Value, json};

use super::thread_callout_ops::{Job, X};

/// The plain 6.8 mm hole of the plate stands 16 mm from the M8x1.25.
const PLAIN_X: f64 = 42.0;
const DX: f64 = PLAIN_X - X;
/// The round-off of two builds of one path at two places, mm.
const SAME_MM: f64 = 1e-9;

fn path(job: &Job, name: &str) -> Toolpath {
    let e = model::find_by_name(&job.world, name).expect("the operation");
    model::toolpath_of(&job.world, &e).unwrap_or_else(|| panic!("{name} has no path")).path
}

fn holes(job: &Job, name: &str) -> Vec<Hole> {
    let e = model::find_by_name(&job.world, name).expect("the operation");
    match model::operation_of(&job.world, &e).expect("the operation").params {
        OpParams::Drill { holes, .. } | OpParams::Thread { holes, .. } => holes,
        _ => panic!("{name} keeps no hole list"),
    }
}

/// Why `b` is not `a` moved by `dx` in X, or `None` when it is: the same moves
/// with the same kinds, feeds and arcs, and the same cycles.
fn differs(a: &Toolpath, b: &Toolpath, dx: f64) -> Option<String> {
    let near = |u: f64, v: f64| (u - v).abs() <= SAME_MM;
    let at = |p: Point3, q: Point3| near(p.x + dx, q.x) && near(p.y, q.y) && near(p.z, q.z);
    if a.moves.len() != b.moves.len() || a.cycles.len() != b.cycles.len() {
        return Some(format!("{} moves and {} cycles against {} and {}", a.moves.len(), a.cycles.len(), b.moves.len(), b.cycles.len()));
    }
    for (i, (m, n)) in a.moves.iter().zip(&b.moves).enumerate() {
        let arcs = match (m.arc, n.arc) {
            (None, None) => true,
            (Some(u), Some(v)) => u.ccw == v.ccw && u.plane == v.plane && near(u.center.x + dx, v.center.x) && near(u.center.y, v.center.y),
            _ => false,
        };
        if !(m.kind == n.kind && m.feed == n.feed && arcs && at(m.from, n.from) && at(m.to, n.to) && m.axis == n.axis && m.rotary == n.rotary) {
            return Some(format!("move {i}: {m:?} against {n:?}"));
        }
    }
    for (i, (c, d)) in a.cycles.iter().zip(&b.cycles).enumerate() {
        let same = c.kind == d.kind
            && near(c.xy.x + dx, d.xy.x)
            && near(c.xy.y, d.xy.y)
            && [(c.r_z, d.r_z), (c.bottom_z, d.bottom_z), (c.entry_z, d.entry_z), (c.peck, d.peck), (c.dwell, d.dwell)].iter().all(|(u, v)| near(*u, *v))
            && c.first_move == d.first_move;
        if !same {
            return Some(format!("cycle {i}: {c:?} against {d:?}"));
        }
    }
    None
}

/// A job with the M8 replaced, and one operation of `kind` with `tool` on the
/// replaced thread (`<name>T`) and one on the plain hole (`<name>P`).
fn pair(job: &mut Job, kind: &str, tool: &str, name: &str) -> (String, String) {
    let (t, p) = (format!("{name}T"), format!("{name}P"));
    for (op, x) in [(&t, X), (&p, PLAIN_X)] {
        job.ok("add_operation", json!({ "kind": kind, "tool": tool, "source": "part", "name": op }));
        job.ok("add_picked_hole", json!({ "name": op, "at": [x + 3.4, 12.0, 2.5] }));
    }
    (t, p)
}

#[test]
fn the_bore_of_a_replaced_thread_is_the_plain_hole_beside_it() {
    let mut job = Job::new();
    job.replace();
    let facets = model::facets_of(&job.world, &model::find_by_name(&job.world, "part").expect("the model")).expect("facets");
    let found = recognize(&facets);
    let at = |x: f64| *found.iter().find(|h| (h.xy.x - x).abs() < 0.01).unwrap_or_else(|| panic!("no hole at {x}: {found:?}"));
    let (bore, plain) = (at(X), at(PLAIN_X));
    assert!((bore.radius - 3.4).abs() < 1e-6, "the tap-drill size of M8x1.25: {bore:?}");
    assert!((bore.radius - plain.radius).abs() < 0.01, "{bore:?} / {plain:?}");
    // No depth is lost: the bore goes from the top face to the bottom face, as the plain hole does.
    let near = |u: f64, v: f64| (u - v).abs() <= SAME_MM;
    assert!(near(bore.entry_z, plain.entry_z) && near(bore.floor_z, plain.floor_z), "{bore:?} / {plain:?}");
    assert_eq!((bore.through, bore.stepped), (plain.through, plain.stepped), "{bore:?} / {plain:?}");
    assert!(near(bore.entry_z, 5.0) && near(bore.floor_z, 0.0) && bore.through, "the 5 mm plate, through: {bore:?}");
}

#[test]
fn a_drill_and_a_tap_cut_a_replaced_thread_as_they_cut_the_plain_hole() {
    let mut job = Job::new();
    job.replace();
    let (drill_t, drill_p) = pair(&mut job, "Drill", "DR-0680", "Open");
    let (tap_t, tap_p) = pair(&mut job, "Drill", "TAP-M8", "Tap");
    let g = job.ok("generate", json!({}));
    for (on_thread, on_plain) in [(&drill_t, &drill_p), (&tap_t, &tap_p)] {
        let (a, b) = (holes(&job, on_thread), holes(&job, on_plain));
        assert_eq!((a.len(), b.len()), (1, 1), "{on_thread}: {a:?} / {b:?}");
        assert_eq!((a[0].entry_z, a[0].floor_z, a[0].through), (b[0].entry_z, b[0].floor_z, b[0].through), "{on_thread}: the same depth");
        let (a, b) = (path(&job, on_thread), path(&job, on_plain));
        assert!(!a.moves.is_empty() && a.cycles.len() == 1, "{on_thread}: {g}");
        assert_eq!(differs(&a, &b, DX), None, "{on_thread} against {on_plain}");
        // Through the plate: the cut goes to the bottom face or below it.
        let low = a.moves.iter().filter(|m| m.kind != MoveKind::Rapid).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
        assert!(low <= 0.0 && a.cycles[0].bottom_z <= 0.0, "{on_thread}: lowest cut {low}, cycle {:?}", a.cycles[0]);
    }
    assert!(job.held().is_empty(), "{:?}", job.held());
    let nc = job.post("plain").expect("the four operations post");
    assert!(nc.contains("G84"), "{nc}");
}

#[test]
fn the_paths_on_a_replaced_thread_are_current_after_a_save_and_an_open() {
    let mut job = Job::new();
    job.replace();
    job.op("Drill", "DR-0680", "Open");
    job.op("Drill", "TAP-M8", "Tap");
    job.ok("generate", json!({}));
    let again = camcraft_app::world::new_world();
    project::open_noted(&again, &project::save_text(&job.world).expect("saves")).expect("opens");
    for name in ["Open", "Tap"] {
        let e = model::find_by_name(&again, name).expect("the operation");
        assert_eq!(status_of(&again, &e), OpStatus::Ok, "{name} does not read stale after the open");
        let now = model::toolpath_of(&again, &e).unwrap_or_else(|| panic!("{name} has no path after the open")).path;
        assert_eq!(differs(&path(&job, name), &now, 0.0), None, "{name} after the open");
    }
    let held = [thread_callout_ops::problems(&again), posting::verification_report(&again).problems].concat();
    assert!(held.is_empty(), "nothing holds the post after the open: {held:?}");
}

#[test]
fn a_thread_mill_cuts_the_nominal_thread_in_a_replaced_bore() {
    // Stopped at the exit face, and with the run of one pitch past it (the default, #1557).
    for (stated, past) in [(json!(0.0), 0.0), (Value::Null, 1.25)] {
        let mut job = Job::new();
        job.replace();
        job.op("Drill", "DR-0680", "Open");
        job.op("Thread", "TM-0600-P125", "MillT");
        job.ok("edit_operation", json!({ "name": "MillT", "params": { "break_through": stated } }));
        let listed = holes(&job, "MillT");
        assert_eq!(listed.len(), 1);
        let h = listed[0];
        // The same hole record on the plain hole: the helix must be the same one.
        job.ok("add_operation", json!({ "kind": "Thread", "tool": "TM-0600-P125", "source": "part", "name": "MillP", "params": { "break_through": stated,
            "holes": [{ "xy": [h.xy.x + DX, h.xy.y], "radius": h.radius, "entry_z": h.entry_z, "floor_z": h.floor_z, "through": h.through }] } }));
        let _ = job.call("generate", json!({})); // the plain hole has no callout: its mouth is not proved, the path is made
        let (a, b) = (path(&job, "MillT"), path(&job, "MillP"));
        assert!(a.moves.iter().any(|m| m.arc.is_some()), "a helix");
        assert_eq!(differs(&a, &b, DX), None, "the callout changes no move (run {past})");
        // The 6 mm mill on its orbit reaches the major radius 4.0 of M8, and no more
        // (the generator takes 0.5413 P for the thread depth: 0.06 micron over). On
        // the bore radius 3.4 it would stand 0.0766 mm further out (8.153 mm).
        let reach = a
            .moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid)
            .flat_map(|m| [m.from, m.to])
            .map(|p| (p.x - X).hypot(p.y - 12.0))
            .fold(0.0, f64::max);
        assert!((reach + 3.0 - 4.0).abs() < 1e-3, "the crests stand on the nominal major circle: orbit {reach}");
        // No depth is lost: the lowest turn is at the bottom face of the plate, or the run below it.
        let low = a.moves.iter().filter(|m| m.arc.is_some()).flat_map(|m| [m.from.z, m.to.z]).fold(f64::INFINITY, f64::min);
        assert!(low <= h.floor_z - past + SAME_MM, "the lowest turn, run {past}: {low}");
    }
}

#[test]
fn a_file_with_both_steps_takes_the_higher_one_and_reads_both_keys() {
    let version = |job: &Job| serde_json::from_str::<Value>(&project::save_text(&job.world).expect("saves")).expect("json")["version"].clone();
    const { assert!(project::THREAD_CALLOUT_PROJECT_VERSION == 109 && project::MAX_CHIP_LOAD_PROJECT_VERSION == 103) };
    let mut job = Job::new();
    assert_eq!(version(&job), json!(project::PROJECT_VERSION));
    job.ok("edit_tool", json!({ "name": "DR-0680", "patch": { "max_chip_load": 0.05 } }));
    assert_eq!(version(&job), json!(103), "the chip load alone keeps its step");
    job.replace();
    assert_eq!(version(&job), json!(109), "both keys: the higher step");
    let text = project::save_text(&job.world).expect("saves");
    let again = camcraft_app::world::new_world();
    project::open_noted(&again, &text).expect("this build reads both keys");
    let part = model::find_by_name(&again, "part").expect("the model");
    let labels: Vec<String> = thread_callouts::of(&again, &part).map(|r| r.callouts.iter().map(|c| c.label()).collect()).unwrap_or_default();
    assert_eq!(labels, ["M8x1.25"]);
    let drill = model::find_by_name(&again, "DR-0680").and_then(|t| model::tool_of(&again, &t)).expect("the drill");
    assert_eq!(drill.max_chip_load, Some(0.05));
    // The chip load taken away, the replaced thread keeps the file at its own step.
    job.ok("edit_tool", json!({ "name": "DR-0680", "patch": { "max_chip_load": null } }));
    assert_eq!(version(&job), json!(109), "the replaced thread alone");
    // The step is the newest one: the next number is refused by its version.
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    doc["version"] = json!(project::NEWEST_PROJECT_VERSION + 1);
    let why = project::open_noted(&camcraft_app::world::new_world(), &doc.to_string()).map(|_| ()).expect_err("a newer file").to_string();
    assert!(why.contains(&format!("unsupported project version {}", project::NEWEST_PROJECT_VERSION + 1)), "{why}");
}
