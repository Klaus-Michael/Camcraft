//! #7820: a swallowed `onCommand` keeps the last written position, and
//! the CLI refuses the partial program. Provenance: our own post engine.
//!
//! Gate map (M4.4): covers camcraft_post::post::engine, the `post` bin.

use camcraft_post::cl::{CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use camcraft_post::post::probe_rec::TouchRec;
use serde_json::json;

/// #7820: a swallowed retract must not become the start of the next move.
#[test]
fn swallowed_rapid_keeps_the_last_written_position() {
    let cps = r#"
var n = 0;
function onCommand(c) {
  if (c === "Rapid") { n += 1; if (n === 1) return false; }
  return true;
}
function onLinear() {
  writeln("LINEAR FROM " + formatUnit(currentPosition.X) + " " + formatUnit(currentPosition.Y) + " " + formatUnit(currentPosition.Z)
    + " TO " + formatUnit(properties.X) + " " + formatUnit(properties.Y) + " " + formatUnit(properties.Z));
}
function onRapid() {
  writeln("RAPID FROM " + formatUnit(currentPosition.X) + " " + formatUnit(currentPosition.Y) + " " + formatUnit(currentPosition.Z)
    + " TO " + formatUnit(properties.X) + " " + formatUnit(properties.Y) + " " + formatUnit(properties.Z));
}
"#;
    let recs = vec![
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 0.0, y: 0.0, z: -5.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 100.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
    ];
    let out = engine::run(cps, &json!(null), &cnc::serialize(&recs)).expect("post");
    assert_eq!(out.swallowed, 1);
    assert!(out.program.contains("LINEAR FROM 0 0 0 TO 0 0 -5\n"), "{}", out.program);
    assert!(
        out.program.contains("RAPID FROM 0 0 -5 TO 100 0 50\n"),
        "a swallowed retract must not move the start of the next rapid:\n{}",
        out.program
    );
    assert!(!out.program.contains("RAPID FROM 0 0 50"), "the unwritten retract must not be the next start:\n{}", out.program);
    assert!(out.warnings.iter().any(|w| w.contains("onCommand")), "warnings: {:?}", out.warnings);
}

#[test]
fn cli_refuses_a_swallowed_rapid_and_writes_no_file() {
    let cps = "function onCommand(c) { return c !== \"Rapid\"; }\n\
               function onLinear() { writeln(\"LIN \" + formatUnit(properties.Z)); }\n\
               function onRapid() { writeln(\"RAPID \" + formatUnit(properties.Z)); }\n";
    let recs = vec![
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 0.0, y: 0.0, z: -5.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
    ];
    let dir = tempfile::tempdir().expect("temp dir");
    let cps_path = dir.path().join("drop.cps");
    let cnc_path = dir.path().join("in.cnc");
    let out_path = dir.path().join("out.nc");
    std::fs::write(&cps_path, cps).expect("cps");
    std::fs::write(&cnc_path, cnc::serialize(&recs)).expect("cnc");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_post"))
        .arg(&cps_path)
        .arg(&cnc_path)
        .arg(&out_path)
        .output()
        .expect("run post");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "a swallowed rapid must not exit 0: {stderr}");
    assert!(stderr.contains("onCommand swallowed"), "stderr: {stderr}");
    assert!(!out_path.exists(), "the incomplete program must not be written");

    let shown = "var n = 0;\n\
        function onCommand(c) { if (c === \"Rapid\") { n += 1; if (n === 1) return false; } return true; }\n\
        function onLinear() { writeln(\"LIN \" + formatUnit(properties.Z)); }\n\
        function onRapid() { writeln(\"RAPID FROM \" + formatUnit(currentPosition.Z) + \" TO \" + formatUnit(properties.Z)); }\n";
    let shown_recs = vec![
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 0.0, y: 0.0, z: -5.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 100.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
    ];
    let shown_cps = dir.path().join("shown.cps");
    let shown_cnc = dir.path().join("shown.cnc");
    let shown_out = dir.path().join("shown.nc");
    std::fs::write(&shown_cps, shown).expect("cps");
    std::fs::write(&shown_cnc, cnc::serialize(&shown_recs)).expect("cnc");
    let allow = std::process::Command::new(env!("CARGO_BIN_EXE_post"))
        .arg("--allow-swallowed")
        .arg(&shown_cps)
        .arg(&shown_cnc)
        .arg(&shown_out)
        .output()
        .expect("run post");
    let allow_err = String::from_utf8_lossy(&allow.stderr);
    assert!(allow.status.success(), "allow-swallowed must exit 0: {allow_err}");
    let program = std::fs::read_to_string(&shown_out).expect("partial program");
    assert!(program.contains("LIN -5\n"), "{program}");
    assert!(program.contains("RAPID FROM -5 TO 50\n"), "the next rapid must start at the last written Z:\n{program}");
    assert!(!program.contains("RAPID FROM 50"), "{program}");
}

#[test]
fn cli_refusal_of_a_swallowed_record_keeps_the_reason_the_log_and_the_trace() {
    // #7820: the post names its reason with message() and then returns
    // false. The refusal must not hide that reason, and the --log and
    // --trace files (the evidence of which record wrote nothing) are
    // still written. Only the program is not.
    let cps = "function onCommand(c) { if (c === \"Rapid\") { message(\"PROBE REASON no \" + c); return false; } return true; }\n\
               function onLinear() { writeln(\"LIN \" + formatUnit(properties.Z)); }\n\
               function onRapid() { writeln(\"RAPID \" + formatUnit(properties.Z)); }\n";
    let recs = vec![
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 0.0, y: 0.0, z: -5.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 0.0, y: 0.0, z: 50.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
    ];
    let dir = tempfile::tempdir().expect("temp dir");
    let cps_path = dir.path().join("reason.cps");
    let cnc_path = dir.path().join("in.cnc");
    let out_path = dir.path().join("out.nc");
    std::fs::write(&cps_path, cps).expect("cps");
    std::fs::write(&cnc_path, cnc::serialize(&recs)).expect("cnc");

    let run = std::process::Command::new(env!("CARGO_BIN_EXE_post"))
        .arg(&cps_path)
        .arg(&cnc_path)
        .arg(&out_path)
        .output()
        .expect("run post");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "a swallowed rapid must not exit 0: {stderr}");
    assert!(stderr.contains("PROBE REASON no Rapid"), "the post's reason reaches stderr: {stderr}");
    assert!(stderr.contains("onCommand swallowed 1 record(s)"), "stderr: {stderr}");
    assert!(!out_path.exists(), "the incomplete program must not be written");

    let log_path = dir.path().join("run.log");
    let trace_path = dir.path().join("run.trace");
    let logged = std::process::Command::new(env!("CARGO_BIN_EXE_post"))
        .arg("--log")
        .arg(&log_path)
        .arg("--trace")
        .arg(&trace_path)
        .arg(&cps_path)
        .arg(&cnc_path)
        .arg(&out_path)
        .output()
        .expect("run post");
    let logged_err = String::from_utf8_lossy(&logged.stderr);
    assert!(!logged.status.success(), "a swallowed rapid must not exit 0: {logged_err}");
    assert!(!out_path.exists(), "the incomplete program must not be written");
    let log = std::fs::read_to_string(&log_path).expect("the --log file is written on a refusal");
    assert!(log.contains("PROBE REASON no Rapid"), "{log}");
    assert!(log.contains("onCommand returned false for Rapid"), "{log}");
    let trace = std::fs::read_to_string(&trace_path).expect("the --trace file is written on a refusal");
    assert!(trace.contains("LIN -5"), "the written move is in the trace: {trace}");
}

#[test]
fn the_engine_names_its_own_swallow_warnings() {
    // #7820: the app's refusal lists each warning but these, so this
    // predicate must tell the engine's own line from a post's message().
    assert!(camcraft_post::post::swallow::is_swallowed_warning(
        "onCommand returned false for Rapid: the move was not written, so the program is incomplete"
    ));
    assert!(!camcraft_post::post::swallow::is_swallowed_warning("PROBE REASON no Rapid"));
}

#[test]
fn swallowed_cycle_starts_the_chain_at_the_hole() {
    let cps = r#"
function onCommand(c) { return c !== "Drilling"; }
function onLinear() { writeln("LIN Z" + formatUnit(properties.Z)); }
function onRapid() {
  writeln("RAPID FROM " + formatUnit(currentPosition.X) + " " + formatUnit(currentPosition.Y) + " " + formatUnit(currentPosition.Z));
}
"#;
    let recs = vec![
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 0.0, y: 0.0, z: -5.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        // AT is the expanded move. The engine seats the cycle just
        // before that move, after the feed that was already written.
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 0.0, r_z: 5.0, bottom_z: -3.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 10.0, y: 0.0, z: 20.0, feed: None,
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
    ];
    let out = engine::run(cps, &json!(null), &cnc::serialize(&recs)).expect("post");
    assert_eq!(out.swallowed, 1);
    assert!(out.program.contains("LIN Z-5\n"), "{}", out.program);
    assert!(
        out.program.contains("RAPID FROM 10 0 5\n"),
        "a swallowed cycle starts the next record at the hole (X, Y, R):\n{}",
        out.program
    );
    assert!(!out.program.contains("RAPID FROM 0 0 -5"), "{}", out.program);
    assert!(out.warnings.iter().any(|w| w.contains("Drilling")), "warnings: {:?}", out.warnings);
}

/// #7820: a section can open on its cycle, with no approach rapid
/// before it. The expanded move that follows starts at the hole, not
/// at the previous section's end.
#[test]
fn section_that_opens_with_a_swallowed_cycle_starts_at_the_hole() {
    let cps = r#"
function onCommand(c) { return c !== "Drilling"; }
function onLinear() {
  writeln("LIN FROM " + formatUnit(currentPosition.X) + " " + formatUnit(currentPosition.Y) + " " + formatUnit(currentPosition.Z)
    + " TO " + formatUnit(properties.X) + " " + formatUnit(properties.Y) + " " + formatUnit(properties.Z));
}
"#;
    let recs = vec![
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 40.0, y: 10.0, z: 10.0, feed: Some(200.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Section { begin: false },
        Record::Section { begin: true },
        // The second section opens on this cycle: AT is its first
        // expanded move, so nothing in the section is written before it.
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 5.0, y: 5.0, r_z: 2.0, bottom_z: -5.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 5.0, y: 5.0, z: -5.0, feed: Some(200.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(cps, &json!(null), &cnc::serialize(&recs)).expect("post");
    assert_eq!(out.swallowed, 1);
    assert!(out.program.contains("LIN FROM 0 0 0 TO 40 10 10\n"), "{}", out.program);
    assert!(
        out.program.contains("LIN FROM 5 5 2 TO 5 5 -5\n"),
        "the expanded move starts at the hole, not at the previous section's end:\n{}",
        out.program
    );
    assert!(!out.program.contains("LIN FROM 40 10 10"), "{}", out.program);
}


/// #7931: a swallowed move writes nothing, so it must not make the tool
/// position known again after a probe trip. An arc that follows is
/// refused, never posted from a start that the program did not reach.
#[test]
fn swallowed_move_does_not_make_the_position_known() {
    let cps = r#"
function onCommand(c) { return c !== "Linear"; }
function onLinear() { writeln("LIN " + formatUnit(properties.X)); }
function onCircular() { writeln("ARC " + formatUnit(properties.X)); }
"#;
    let recs = vec![
        Record::Touch(TouchRec {
            target: [10.0, 0.0, -1.0],
            expect: [10.0, 0.0, 0.0],
            feed: 100.0,
            measure: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 20.0, y: 0.0, z: 0.0, feed: Some(100.0),
            center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Feed, x: 30.0, y: 10.0, z: 0.0, feed: Some(300.0),
            center: Some((20.0, 10.0)), ccw: true, plane: Default::default(), abc: None,
        }),
    ];
    let out = engine::run(cps, &json!(null), &cnc::serialize(&recs)).expect("post");
    assert_eq!(out.swallowed, 1, "warnings: {:?}", out.warnings);
    assert!(
        out.warnings.iter().any(|w| w == "arc at record 3 refused: start position is unknown"),
        "the swallowed move must leave the start unknown: {:?}",
        out.warnings
    );
    assert!(!out.program.contains("ARC"), "the arc was posted from an unreached start:\n{}", out.program);
}
