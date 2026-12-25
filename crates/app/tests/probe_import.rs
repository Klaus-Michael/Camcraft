//! #7729 pins: the controller's FN 16 probe log, imported onto its
//! probe operation. Import joins every measuring touch, maps the logged
//! trips onto the model and stores the normal deviations; undo restores
//! the ones it replaced; a delete frees them and its undo restores them;
//! a malformed, partial, unknown-K, mixed-OP, impossible-deviation or
//! oversize log refuses by name at construction and stores nothing. A synthetic log with planted surface errors recovers the
//! exact deviations, in mm and in inch logs.
//!
//! Provenance: touch-probe practice and the Heidenhain FN 16 F-PRINT log
//! (published behaviour only); our own synthetic fixtures.
//!
//! Gate map (M4.4): covers app::operation::probe_results,
//! app::commands::import_probe_results, app::commands::operation::create
//! (DeleteOperation), post::probe_log, app::project::probe_results_dto,
//! app::mcp::probe_import_tools.

use flecs_ecs::prelude::World;

use camcraft_app::cl::Toolpath;
use camcraft_app::commands::{AddTool, CreateOperation, DeleteOperation, History, ImportProbeResults, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::catalog;
use camcraft_app::model;
use camcraft_app::operation::{probe_results_of, Height, HeightReference, OpParams, SrcRef};
use camcraft_app::post::probe_log::parse_fn16_log;
use camcraft_app::probing::{probe_cycle, ProbeDir, ProbeMode, ProbeParams};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::probe_tool;
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use std::path::{Path, PathBuf};

/// The stock box, the probe and the Probe1 operation, with the real
/// bore cycle laid on as its path (the generator's own touches).
fn fixture() -> (World, History, Toolpath) {
    let world = new_world();
    let mut h = History::default();
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default())
            .expect("stock"),
    );
    h.execute(&world, AddTool::new(&world, "PROBE-4", probe_tool(4.0, 30.0)).expect("probe tool"));
    let params = OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfStock, 15.0),
        mode: ProbeMode::Bore,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [30.0, 30.0, 20.0],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: Some(0),
        tolerance: 0.5,
    };
    h.execute(&world, CreateOperation::new(&world, "Probe1", "PROBE-4", SrcRef::Stock, params).expect("create"));
    let t = bore_cycle();
    let e = model::find_by_name(&world, "Probe1").expect("op");
    e.entity_view(&world).set(camcraft_app::schema::Toolpath::new(t.clone(), vec![]));
    (world, h, t)
}

/// The motion cycle the operation's path states: a bore of radius 10 at
/// (30, 30), rim Z 20, four outward touches - one seek and one measure
/// each, so the path carries K 0..3.
fn bore_cycle() -> Toolpath {
    probe_cycle(&ProbeParams {
        mode: ProbeMode::Bore,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: Point3::new(30.0, 30.0, 20.0),
        radius: 10.0,
        size: [0.0, 0.0],
        ball_diameter: 4.0,
        approach: 5.0,
        overtravel: 5.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        clearance_z: 50.0,
    })
    .expect("bore cycle")
}

/// The FN 16 lines of the cycle with planted normal deviations: the
/// logged trip of K k is its nominal trip plus `devs[k]` along the
/// outward normal. `scale` writes an inch log (the mm value over 25.4).
fn log_for(t: &Toolpath, devs: &[f64], scale: f64) -> String {
    let mut out = String::new();
    out.push_str("; F-PRINT probe log, cycle 1\n");
    for p in t.probes.iter().filter(|p| p.measure.is_some()) {
        let k = p.measure.expect("filtered");
        let nominal = t.moves[p.index].to;
        let d = p.direction(&t.moves).expect("sane direction");
        let m = Point3::new(
            nominal.x + devs[k as usize] * -d.x,
            nominal.y + devs[k as usize] * -d.y,
            nominal.z + devs[k as usize] * -d.z,
        );
        out.push_str(&format!(
            "OP 1 K {k} X {} Y {} Z {}\n",
            m.x / scale,
            m.y / scale,
            m.z / scale
        ));
    }
    out
}

fn write_log(dir: &Path, name: &str, text: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, text).expect("write log");
    p
}

fn entries(world: &World) -> Option<camcraft_app::operation::ProbeResults> {
    let e = model::find_by_name(world, "Probe1").expect("op");
    probe_results_of(world, &e)
}

#[test]
fn import_joins_the_full_cycle_and_recovers_exact_deviations() {
    let (world, mut h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let devs = [0.1, -0.05, 0.02, 0.0];
    let file = write_log(tmp.path(), "bore.log", &log_for(&t, &devs, 1.0));

    let cmd = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect("import");
    let notes = cmd.notes().to_vec();
    h.execute(&world, cmd);

    let r = entries(&world).expect("results stored");
    assert_eq!(r.units, Unit::Millimeters);
    assert_eq!(r.entries.len(), 4, "every measuring touch joins");
    for (e, dev) in r.entries.iter().zip(devs) {
        // The model point is the logged trip (identity datum), and the
        // deviation comes back exact: the radius cancels in the formula.
        assert!(
            (0..3).all(|i| (e.model[i] - e.raw[i]).abs() < 1e-12),
            "K {}: the identity datum maps the trip to itself: {:?} vs {:?}",
            e.k, e.model, e.raw
        );
        assert!((e.deviation - dev).abs() < 1e-9, "K {}: {:?} != {dev}", e.k, e.deviation);
    }
    assert!(!notes.is_empty(), "the call reports what it joined");
}

#[test]
fn an_inch_log_stores_millimeters() {
    let (world, mut h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let devs = [0.1, -0.05, 0.02, 0.0];
    let file = write_log(tmp.path(), "bore_in.log", &log_for(&t, &devs, 25.4));

    let cmd = ImportProbeResults::new(&world, "Probe1", &file, Unit::Inches).expect("import");
    h.execute(&world, cmd);
    let r = entries(&world).expect("results stored");
    assert_eq!(r.units, Unit::Inches);
    for (e, dev) in r.entries.iter().zip(devs) {
        assert!((e.deviation - dev).abs() < 1e-9, "K {}: {:?} != {dev}", e.k, e.deviation);
        // The model point is in mm: an inch log of 1 in reads 25.4.
        assert!(e.model.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn undo_removes_the_results_and_redo_restores_them() {
    let (world, mut h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let file = write_log(tmp.path(), "bore.log", &log_for(&t, &[0.0; 4], 1.0));

    h.execute(&world, ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect("import"));
    let before = entries(&world).expect("results");
    assert!(h.undo(&world), "undo runs");
    assert!(entries(&world).is_none(), "undo removes the component");
    assert!(h.redo(&world), "redo runs");
    assert_eq!(entries(&world).as_ref(), Some(&before), "redo restores the exact record");
}

#[test]
fn a_second_import_and_one_undo_restore_the_first_results() {
    let (world, mut h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let a = write_log(tmp.path(), "a.log", &log_for(&t, &[0.1, -0.05, 0.02, 0.0], 1.0));
    let b = write_log(tmp.path(), "b.log", &log_for(&t, &[0.4; 4], 1.0));
    h.execute(&world, ImportProbeResults::new(&world, "Probe1", &a, Unit::Millimeters).expect("import A"));
    let first = entries(&world).expect("first import");
    h.execute(&world, ImportProbeResults::new(&world, "Probe1", &b, Unit::Millimeters).expect("import B"));
    assert!(h.undo(&world), "undo runs");
    assert_eq!(
        entries(&world).as_ref(),
        Some(&first),
        "undo restores the results the operation carried before the second import"
    );
    assert!(h.redo(&world), "redo runs");
    let again = entries(&world).expect("second import");
    assert!(again.entries.iter().all(|e| (e.deviation - 0.4).abs() < 1e-9), "redo restores the second import");
}

#[test]
fn delete_operation_frees_the_results_and_its_undo_restores_them() {
    let (world, mut h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let file = write_log(tmp.path(), "bore.log", &log_for(&t, &[0.0; 4], 1.0));
    h.execute(&world, ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect("import"));
    let before = entries(&world).expect("results");

    h.execute(&world, DeleteOperation::new(&world, "Probe1").expect("delete"));
    assert!(model::find_by_name(&world, "Probe1").is_none(), "the operation leaves");
    assert!(h.undo(&world), "undo runs");
    let after = entries(&world).expect("operation back");
    assert_eq!(after.entries, before.entries, "undo brings the measurements back");
}

#[test]
fn a_malformed_log_refuses_by_name_and_stores_nothing() {
    let (world, h, _t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let bad = ["hello world\n", "OP 1 K 0 X 1 Y 2\n", "OP 1 K zero X 1 Y 2 Z 3\n", "OP 1 K 0 X NaN Y 2 Z 3\n"];
    let depth = h.done_len();
    for text in bad {
        let file = write_log(tmp.path(), "bad.log", text);
        let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters)
            .expect_err("a malformed log refuses");
        assert!(entries(&world).is_none());
        let msg = err.to_string();
        assert!(msg.contains("bad.log") || msg.contains("probe log"), "{msg}");
        assert_eq!(h.done_len(), depth, "a refused import never reaches the history");
    }
    // The empty-cycle refusal names the file too.
    let file = write_log(tmp.path(), "empty.log", "; only a comment\n");
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("empty refuses");
    assert!(err.to_string().contains("no measurement"), "{err}");
}

#[test]
fn duplicate_and_unknown_and_missing_k_refuse_by_name() {
    let (world, _h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    // Duplicate K: two lines state K 0.
    let dup = "OP 1 K 0 X 38 Y 30 Z 15\nOP 1 K 0 X 38.001 Y 30 Z 15\n";
    let file = write_log(tmp.path(), "dup.log", dup);
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("dup refuses");
    assert!(err.to_string().contains("twice"), "{err}");
    // Unknown K: the log names a measurement the operation does not have.
    let unknown = format!("{}\nOP 1 K 9 X 1 Y 2 Z 3\n", log_for(&t, &[0.0; 4], 1.0).trim_end());
    let file = write_log(tmp.path(), "unknown.log", &unknown);
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("unknown refuses");
    assert!(err.to_string().contains('9'), "{err}");
    // Missing K: a partial log stores nothing.
    let partial = log_for(&t, &[0.0; 4], 1.0);
    let partial: String = partial.lines().filter(|l| !l.contains(" K 3 ")).map(|l| format!("{l}\n")).collect();
    let file = write_log(tmp.path(), "partial.log", &partial);
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("partial refuses");
    assert!(err.to_string().contains('3'), "{err}");
    // An unknown operation is a NotFound, and a bare entity is refused.
    assert!(matches!(
        ImportProbeResults::new(&world, "NoSuchOp", &file, Unit::Millimeters),
        Err(camcraft_app::commands::CommandError::NotFound(_))
    ));
}

#[test]
fn a_log_that_mixes_cycle_numbers_refuses_by_name() {
    let (world, _h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut text = log_for(&t, &[0.0; 4], 1.0);
    text.push_str("OP 77 K 4 X 38 Y 30 Z 15\n");
    let file = write_log(tmp.path(), "mixed.log", &text);
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("mixed OP refuses");
    let msg = err.to_string();
    assert!(msg.contains("more than one cycle number"), "{msg}");
    assert!(msg.contains("OP 77"), "{msg}");
}

#[test]
fn a_unit_error_refuses_when_impossible_and_notes_when_suspicious() {
    let (world, _h, t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    // An mm log read as inch: the numbers grow by 25.4 and the deviation
    // is far beyond 100 ball radii - a refusal.
    let file = write_log(tmp.path(), "unit.log", &log_for(&t, &[400.0, 0.0, 0.0, 0.0], 1.0));
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Inches).expect_err("impossible refuses");
    assert!(err.to_string().contains("unit"), "{err}");
    // A 30 mm deviation on a 4 mm ball is beyond 10 ball radii: it
    // stores, and the note names the unit as the thing to check.
    let file = write_log(tmp.path(), "suspicious.log", &log_for(&t, &[30.0, 0.0, 0.0, 0.0], 1.0));
    let cmd = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect("suspicious stores");
    assert!(cmd.notes().iter().any(|n| n.contains("check the unit")), "{:?}", cmd.notes());
}

#[test]
fn an_oversize_log_refuses_by_name() {
    let (world, _h, _t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    // 10 MiB + 1 byte of filler: far above any cycle printout.
    let big = "#".repeat(10 * 1024 * 1024 + 1);
    let file = write_log(tmp.path(), "big.log", &big);
    let err = ImportProbeResults::new(&world, "Probe1", &file, Unit::Millimeters).expect_err("oversize refuses");
    assert!(err.to_string().contains("limit"), "{err}");
}

/// A log that grows while the import reads it has no size in its
/// metadata: a FIFO stands in for a controller still printing (the
/// #7744 review). The reader bounds its own read, so the import
/// refuses by name instead of reading without bound.
#[cfg(unix)]
#[test]
fn a_log_that_grows_past_the_limit_refuses_by_name() {
    use std::io::Write;

    let (world, _h, _t) = fixture();
    let tmp = tempfile::tempdir().expect("tempdir");
    let fifo = tmp.path().join("grow.log");
    std::process::Command::new("mkfifo").arg(&fifo).status().expect("mkfifo runs");
    let writer_path = fifo.clone();
    // The writer fills the pipe with exactly limit + 1 bytes: the
    // bounded read consumes all of it, the writer ends, no deadlock.
    let writer = std::thread::spawn(move || {
        let mut f = std::fs::File::create(&writer_path).expect("open the fifo for write");
        let chunk = [b'A'; 64 * 1024];
        let mut left: usize = 10 * 1024 * 1024 + 1;
        while left > 0 {
            let n = chunk.len().min(left);
            f.write_all(&chunk[..n]).expect("write the fifo");
            left -= n;
        }
    });
    let err = ImportProbeResults::new(&world, "Probe1", &fifo, Unit::Millimeters)
        .expect_err("a log that grows past the limit refuses");
    assert!(err.to_string().contains("limit"), "{err}");
    writer.join().expect("the writer finishes");
}

#[test]
fn a_missing_path_or_a_bare_entity_refuses_by_name() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let file = write_log(tmp.path(), "any.log", "OP 1 K 0 X 1 Y 2 Z 3\n");
    // No toolpath yet: the nominal trips do not exist.
    let world2 = new_world();
    let mut h2 = History::default();
    h2.execute(
        &world2,
        SetStock::new(&world2, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock"),
    );
    h2.execute(&world2, AddTool::new(&world2, "PROBE-4", probe_tool(4.0, 30.0)).expect("tool"));
    let params = OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfStock, 15.0),
        mode: ProbeMode::Bore,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [30.0, 30.0, 20.0],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: Some(0),
        tolerance: 0.5,
    };
    h2.execute(&world2, CreateOperation::new(&world2, "Probe1", "PROBE-4", SrcRef::Stock, params).expect("create"));
    let err = ImportProbeResults::new(&world2, "Probe1", &file, Unit::Millimeters).expect_err("no path refuses");
    assert!(err.to_string().contains("toolpath"), "{err}");
    // A bare entity is not an operation.
    let _bare = model::spawn(&world2, "Bare");
    let err = ImportProbeResults::new(&world2, "Bare", &file, Unit::Millimeters).expect_err("bare refuses");
    assert!(err.to_string().contains("not an operation"), "{err}");
}

#[test]
fn the_parser_reads_the_grammar_and_nothing_else() {
    // The fixture's own log round-trips through the parser.
    let t = bore_cycle();
    let text = log_for(&t, &[0.1, -0.05, 0.02, 0.0], 1.0);
    let samples = parse_fn16_log(&text).expect("parses");
    assert_eq!(samples.len(), 4);
    assert!(samples.iter().all(|s| s.op == 1));
    // Key order does not matter, and neither does case.
    let ok = parse_fn16_log("z 1.5 k 2 y -3.5 op 7 x 0.25\n").expect("reordered");
    assert_eq!((ok[0].op, ok[0].k), (7, 2));
    assert!(parse_fn16_log("G 1 K 0 X 1 Y 2 Z 3\n").is_err(), "an unknown field refuses");
}

#[test]
fn the_mcp_tool_is_live() {
    assert!(catalog::tool_names().contains(&"import_probe_results"));
}