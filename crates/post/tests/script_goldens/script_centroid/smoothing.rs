//! Centroid CNC12 Mill smoothing words (#8273 part 4): an operation whose
//! stream asks for smoothing (`PARAM Smoothing`) runs between `G64 ON`
//! and `G64 OFF`; an operation that asks for none gets neither word, and
//! no `G64 ON P..` preset is ever written (a preset changes the control's
//! parameters P220 to P231 after the job). G64 ON waits for the first
//! feed move, so a canned-cycle section never gets it.
//!
//! Gate map (#8273): covers assets/posts/centroid-mill.cps.
//! Provenance: the CNC12 Mill Operator's Manual v4.20, section 12.23, as
//! quoted on #8273 (`G64 ON` / `G64 OFF` switch smoothing for the job;
//! `G64 ON P1`..`P99` loads a preset); our own stream. No vendor CAM
//! material consulted.

use crate::recorded;
use camcraft_post::cl::{ArcPlane, CycleKind, MoveKind};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::engine;
use serde_json::{json, Value};

fn mill_cps() -> String {
    std::fs::read_to_string(recorded::repo().join("assets/posts/centroid-mill.cps")).expect("mill cps")
}
fn vmc_mch() -> Value {
    let text = std::fs::read_to_string(recorded::repo().join("assets/machines/3axis-vmc.mch")).expect("vmc mch");
    serde_json::from_str(&text).expect("vmc json")
}
fn p(name: &str, value: Value) -> Record {
    Record::Param { name: name.into(), value }
}
fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec { kind, x, y, z, feed, center: None, ccw: false, plane: ArcPlane::Xy, abc: None })
}

/// One operation of a few moves; `smooth` adds the stream's smoothing ask.
fn op(name: &str, smooth: bool) -> Vec<Record> {
    op_on(name, smooth, 1, 1)
}

/// `op` with its own tool and work offset (setup).
fn op_on(name: &str, smooth: bool, tool: u32, wcs: u32) -> Vec<Record> {
    let mut r = vec![p("OperationName", json!(name)), p("WorkOffset", json!(wcs)), p("SpindleSpeed", json!(6000.0))];
    if smooth {
        r.push(p("Smoothing", json!(0.05)));
        r.push(p("SmoothingMode", json!("rough")));
    }
    r.extend([
        Record::Tool { number: tool, name: format!("EM{tool}") },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None),
        mv(MoveKind::Feed, 0.0, 0.0, -1.0, Some(300.0)),
        mv(MoveKind::Feed, 10.0, 0.0, -1.0, Some(1200.0)),
        mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None),
        Record::Section { begin: false },
    ]);
    r
}

fn post(recs: &[Record]) -> String {
    let out = engine::run(&mill_cps(), &vmc_mch(), &cnc::serialize(recs)).expect("centroid mill posts");
    assert!(out.warnings.is_empty(), "warnings: {:?}", out.warnings);
    out.program
}

fn code(line: &str) -> String {
    line.split(';').next().unwrap_or("").split_whitespace().filter(|w| !w.starts_with('N')).collect::<Vec<_>>().join(" ")
}

/// The index of each program line whose code (comment and N word cut) is `word`.
fn lines_with(program: &str, word: &str) -> Vec<usize> {
    program.lines().enumerate().filter(|(_, l)| code(l) == word).map(|(i, _)| i).collect()
}

fn first_feed_after(program: &str, from: usize) -> Option<usize> {
    program.lines().enumerate().skip(from).find(|(_, l)| code(l).starts_with("G01")).map(|(i, _)| i)
}

#[test]
fn a_smoothed_operation_runs_between_g64_on_and_g64_off() {
    let mut recs = op("Rough", true);
    recs.extend(op("Plain", false));
    let program = post(&recs);
    let on = lines_with(&program, "G64 ON");
    let off = lines_with(&program, "G64 OFF");
    assert_eq!(on.len(), 1, "one G64 ON for the one smoothed operation:\n{program}");
    assert_eq!(off.len(), 1, "one G64 OFF after it:\n{program}");
    let cut = first_feed_after(&program, 0).expect("a feed move");
    assert!(on[0] < cut, "G64 ON stands before the operation's first feed move:\n{program}");
    let plain = program.lines().position(|l| l.contains("Plain")).expect("the second operation's comment");
    assert!(cut < off[0] && off[0] < plain, "G64 OFF closes the smoothed operation before the next one:\n{program}");
}

#[test]
fn an_operation_without_the_ask_gets_no_smoothing_word_and_no_preset_is_written() {
    let plain = post(&op("Plain", false));
    assert!(!plain.contains("G64"), "no smoothing word without the ask:\n{plain}");
    let smoothed = post(&op("Rough", true));
    assert!(
        smoothed.lines().map(code).all(|c| !c.starts_with("G64 ON P")),
        "no preset that changes the control after the job:\n{smoothed}"
    );
}

/// The G64 words in program order, each tagged with the operation whose
/// comment stands last before it.
fn g64_by_op(program: &str, ops: &[&str]) -> Vec<(String, String)> {
    let mut current = String::new();
    let mut seen = Vec::new();
    for line in program.lines() {
        let comment = line.split_once(';').map(|(_, c)| c.trim().to_uppercase()).unwrap_or_default();
        if let Some(name) = ops.iter().find(|o| comment == o.to_uppercase()) {
            current = (*name).to_string();
        }
        let c = code(line);
        if c == "G64 ON" || c == "G64 OFF" {
            seen.push((current.clone(), c));
        }
    }
    seen
}

fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> {
    v.iter().map(|(a, b)| ((*a).to_string(), (*b).to_string())).collect()
}

#[test]
fn two_smoothed_operations_around_a_plain_one_each_get_their_own_g64_on_and_off() {
    // #8273 pre-review S1: the second smoothed operation needs its own
    // G64 ON (smoothNoted is reset per section); the plain one between
    // gets no G64 word. Same tool, so no M06 separates the operations.
    let mut recs = op("RoughA", true);
    recs.extend(op("Plain", false));
    recs.extend(op("RoughB", true));
    let program = post(&recs);
    let seen = g64_by_op(&program, &["RoughA", "Plain", "RoughB"]);
    assert_eq!(
        seen,
        pairs(&[("RoughA", "G64 ON"), ("RoughA", "G64 OFF"), ("RoughB", "G64 ON"), ("RoughB", "G64 OFF")]),
        "ON, OFF, nothing in Plain, ON, OFF:\n{program}"
    );
}

#[test]
fn smoothed_operations_across_two_setups_and_tool_changes_keep_on_off_order() {
    let mut recs = op_on("SetupOneRough", true, 1, 1);
    recs.extend(op_on("SetupOnePlain", false, 2, 1));
    recs.extend(op_on("SetupTwoRough", true, 3, 2));
    recs.extend(op_on("SetupTwoFinish", true, 3, 2));
    let program = post(&recs);
    let ops = ["SetupOneRough", "SetupOnePlain", "SetupTwoRough", "SetupTwoFinish"];
    let seen = g64_by_op(&program, &ops);
    assert_eq!(
        seen,
        pairs(&[
            ("SetupOneRough", "G64 ON"),
            ("SetupOneRough", "G64 OFF"),
            ("SetupTwoRough", "G64 ON"),
            ("SetupTwoRough", "G64 OFF"),
            ("SetupTwoFinish", "G64 ON"),
            ("SetupTwoFinish", "G64 OFF"),
        ]),
        "each smoothed operation of each setup opens and closes its own smoothing:\n{program}"
    );
    assert!(program.contains("G55"), "the second setup's work offset is posted:\n{program}");
    // Every G64 OFF stands before the next tool change.
    let lines: Vec<&str> = program.lines().collect();
    let m06: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| code(l) == "M06").map(|(i, _)| i).collect();
    let on = lines_with(&program, "G64 ON");
    let off = lines_with(&program, "G64 OFF");
    for (a, b) in on.iter().zip(&off) {
        assert!(!m06.iter().any(|m| a < m && m < b), "no tool change while smoothing is on:\n{program}");
    }
}

#[test]
fn a_canned_cycle_section_gets_no_g64_on_even_with_the_ask() {
    // #8273 pre-review N3: the app sends no ask for drilling or tapping;
    // should a stream send one anyway, the post keeps the cycle unsmoothed.
    let recs = vec![
        p("OperationName", json!("Drill")),
        p("SpindleSpeed", json!(3000.0)),
        p("Smoothing", json!(0.05)),
        Record::Tool { number: 1, name: "DR5".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 5.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(200.0),
        }),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 20.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 5.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(200.0),
        }),
        // A feed move after the holes, in the same section, stays unsmoothed too.
        mv(MoveKind::Rapid, 20.0, 10.0, 5.0, None),
        mv(MoveKind::Feed, 22.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let program = post(&recs);
    assert!(program.contains("G81"), "the drill cycle is posted:\n{program}");
    assert!(program.lines().any(|l| code(l).starts_with("G01")), "the feed after the holes is posted:\n{program}");
    assert!(!program.contains("G64"), "no smoothing word around a canned cycle:\n{program}");
}

#[test]
fn a_feed_move_before_a_canned_cycle_has_its_smoothing_closed_before_the_cycle() {
    // A section that feeds first and then drills: G64 OFF stands before
    // the cycle word, and no second G64 ON follows in that section.
    let recs = vec![
        p("OperationName", json!("FeedThenDrill")),
        p("SpindleSpeed", json!(3000.0)),
        p("Smoothing", json!(0.05)),
        Record::Tool { number: 1, name: "DR5".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        mv(MoveKind::Feed, 10.0, 10.0, 2.0, Some(300.0)),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 2.0, peck: 0.0, dwell: 0.0, first_move: 2, feed: Some(200.0),
        }),
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        mv(MoveKind::Feed, 12.0, 10.0, 5.0, Some(300.0)),
        Record::Section { begin: false },
    ];
    let program = post(&recs);
    let on = lines_with(&program, "G64 ON");
    let off = lines_with(&program, "G64 OFF");
    let cycle = program.lines().position(|l| code(l).contains("G81")).expect("the drill cycle");
    assert_eq!(on.len(), 1, "one G64 ON, for the feed before the cycle:\n{program}");
    assert_eq!(off.len(), 1, "one G64 OFF:\n{program}");
    assert!(on[0] < off[0] && off[0] < cycle, "G64 OFF stands before the cycle:\n{program}");
}
