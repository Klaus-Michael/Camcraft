//! #4680: a short arc must not become a full circle at an uncertain start.
//! Provenance: the reported stream inputs and our micrometre lattice law.
//! Gate map (M4.4): covers camcraft_post::post::arc_start,
//! camcraft_post::post::cnc,
//! camcraft_post::post::cnc_arc_lattice, camcraft_post::post::engine,
//! the post binary, assets/posts/fanuc.cps.

use std::process::Command;

use camcraft_post::cl::{ArcPlane, MoveKind};
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::engine::{self, PostOutput};
use camcraft_post::post::probe_rec::{GuardRec, RetreatRec, TouchRec};
use serde_json::json;

use crate::reader::arc_blocks;

fn head(x: f64) -> Vec<Record> {
    let mut records: Vec<_> = [
        ("StartX", x),
        ("StartY", 0.0),
        ("StartZ", 0.0),
        ("SpindleSpeed", 1000.0),
        ("ClearancePlane", 20.0),
        ("RetractPlane", 10.0),
    ]
    .into_iter()
    .map(|(name, value)| Record::Param { name: name.into(), value: json!(value) })
    .collect();
    records.push(Record::Tool { number: 1, name: "test tool".into() });
    records.push(Record::Section { begin: true });
    records
}

fn arc(x: f64, y: f64, center_x: f64) -> Record {
    Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x,
        y,
        z: 0.0,
        feed: Some(300.0),
        center: Some((center_x, 10.0)),
        ccw: true,
        plane: ArcPlane::Xy,
        abc: None,
    })
}

fn fanuc(stream: &str) -> PostOutput {
    let cps = include_str!("../../../../assets/posts/fanuc.cps");
    let machine = json!({"name": "ARC MILL", "spindleMax": 12000, "safeRetractZ": 0});
    engine::run(cps, &machine, stream).expect("post the test stream")
}

#[test]
fn short_arc_from_declared_program_start_becomes_a_feed() {
    let mut records = head(0.0);
    records.push(arc(0.0004, 0.0, 0.0));
    let stream = cnc::serialize(&records);
    assert_eq!(stream.lines().last(), Some("Feed X 0 Y 0 Z 0 F 300000"));
    let out = fanuc(&stream);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(arc_blocks(&out.program, false).is_empty(), "{}", out.program);
}

#[test]
fn unknown_start_is_refused_after_touch() {
    let mut records = head(10.0);
    records.push(Record::Touch(TouchRec {
        target: [10.0, 0.0, -1.0],
        expect: [10.0, 0.0, 0.0],
        feed: 100.0,
        measure: None,
    }));
    records.push(arc(10.0004, 0.0, 10.0));
    // The refused arc's end cannot establish a start for the next one.
    records.push(arc(10.0004, 0.0, 10.0));
    let stream = cnc::serialize(&records);
    assert!(!stream.lines().any(|line| line.starts_with("Arc ")), "{stream}");
    assert!(!stream.lines().any(|line| line.starts_with("Feed ")), "{stream}");
    let out = fanuc(&stream);
    assert!(out.program.split_whitespace().any(|word| word == "G31"), "{}", out.program);
    assert!(arc_blocks(&out.program, false).is_empty(), "{}", out.program);
    assert_eq!(
        out.warnings,
        [
            "arc at record 10 refused: start position is unknown",
            "arc at record 11 refused: start position is unknown",
        ],
    );
}

#[test]
fn incomplete_start_and_other_probe_moves_do_not_authorize_arcs() {
    let mut partial = head(10.0);
    partial.remove(1); // no StartY
    let mut after_retreat = head(10.0);
    after_retreat.push(Record::Retreat(RetreatRec {
        delta: [0.0, 0.0, 1.0],
        expect: [10.0, 0.0, 0.0],
        feed: 100.0,
    }));
    let mut after_guard = head(10.0);
    after_guard.push(Record::Guard(GuardRec { to: [10.0, 0.0, 0.0], feed: 100.0 }));
    for mut records in [Vec::new(), partial, after_retreat, after_guard] {
        records.push(arc(10.0004, 0.0, 10.0));
        let stream = cnc::serialize(&records);
        let warning = format!("WARN arc at record {} refused: start position is unknown", records.len());
        assert_eq!(stream.lines().last(), Some(warning.as_str()));
        assert!(!stream.lines().any(|line| line.starts_with("Arc ")), "{stream}");
    }
}

#[test]
fn full_circle_and_visible_arc_from_declared_program_start_keep_their_sweep() {
    for (end, expected, full_circle) in [
        ([10.0, 0.0], "Arc CCW X 10000 Y 0 Z 0 F 300000 I 10000 J 10000", true),
        ([20.0, 10.0], "Arc CCW X 20000 Y 10000 Z 0 F 300000 I 10000 J 10000", false),
    ] {
        let mut records = head(10.0);
        records.push(arc(end[0], end[1], 10.0));
        let stream = cnc::serialize(&records);
        assert_eq!(stream.lines().last(), Some(expected));
        let out = fanuc(&stream);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        let arcs = arc_blocks(&out.program, false);
        assert_eq!(arcs.len(), 1, "{}", out.program);
        assert_eq!(arcs[0].coincident, full_circle, "{}", arcs[0].line);
    }
}

#[test]
fn standalone_post_blocks_an_omitted_arc_before_writing_nc() {
    let dir = tempfile::tempdir().expect("temp dir");
    let script = dir.path().join("minimal.cps");
    let input = dir.path().join("input.cnc");
    let output = dir.path().join("output.nc");
    std::fs::write(&script, "function onOpen() { writeln('%'); }\nfunction onComment() {}\n")
        .expect("script");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_post"))
            .args([&script, &input, &output])
            .output()
            .expect("run post")
    };

    let refused = cnc::serialize(&[arc(0.0004, 0.0, 0.0)]);
    std::fs::write(&input, refused).expect("stream with a refused arc");
    let result = run();
    assert!(!result.status.success(), "{result:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("arc at record 1 refused: start position is unknown"), "{stderr}");
    assert!(!output.exists(), "refusal must not create output");
    std::fs::write(&output, "previous output\n").expect("existing output");
    assert!(!run().status.success());
    assert_eq!(std::fs::read_to_string(&output).expect("existing output"), "previous output\n");

    let warned = cnc::serialize(&[Record::warn("ordinary warning")]);
    std::fs::write(&input, warned).expect("stream with an ordinary warning");
    let result = run();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("ordinary warning"));
    assert_eq!(std::fs::read_to_string(&output).expect("output"), "%\n");
}

fn touch() -> Record {
    Record::Touch(TouchRec { target: [10.0, 0.0, -1.0], expect: [10.0, 0.0, 0.0], feed: 100.0, measure: None })
}

fn start_params(x: f64) -> Vec<Record> {
    head(x).into_iter().take(3).collect()
}

/// The short arc of the #4680 baseline as a saved stream line: on the
/// micrometre lattice its end equals the nominal touch point.
const BASELINE_ARC: &str = "Arc CCW X 10000 Y 0 Z 0 F 300000 I 10000 J 10000\n";

#[test]
fn start_parameters_after_a_probe_do_not_authorize_an_arc() {
    // The same section, and a later section, declare the nominal start
    // again. No record moves the tool from the actual trip point.
    let mut same_section = head(10.0);
    same_section.push(touch());
    same_section.extend(start_params(10.0));
    let mut next_section = head(10.0);
    next_section.push(touch());
    next_section.push(Record::Section { begin: false });
    next_section.extend(start_params(10.0));
    next_section.push(Record::Section { begin: true });
    for mut records in [same_section, next_section] {
        records.push(arc(10.0004, 0.0, 10.0));
        let stream = cnc::serialize(&records);
        let warning = format!("WARN arc at record {} refused: start position is unknown", records.len());
        assert_eq!(stream.lines().last(), Some(warning.as_str()), "{stream}");
        assert!(!stream.lines().any(|line| line.starts_with("Arc ") || line.starts_with("Feed ")), "{stream}");
    }
    // An absolute positioning move establishes the start again.
    let mut positioned = head(10.0);
    positioned.push(touch());
    positioned.push(Record::Move(MoveRec {
        kind: MoveKind::Rapid,
        x: 10.0,
        y: 0.0,
        z: 0.0,
        feed: None,
        center: None,
        ccw: false,
        plane: ArcPlane::Xy,
        abc: None,
    }));
    positioned.push(arc(10.0004, 0.0, 10.0));
    let stream = cnc::serialize(&positioned);
    assert_eq!(stream.lines().last(), Some("Feed X 10000 Y 0 Z 0 F 300000"), "{stream}");
}

#[test]
fn saved_stream_arc_without_a_known_start_is_refused_by_the_engine() {
    let after_touch = cnc::serialize(&[head(10.0), vec![touch()]].concat()) + BASELINE_ARC;
    let mut redeclared = cnc::serialize(&[head(10.0), vec![touch()], start_params(10.0)].concat());
    redeclared.push_str(BASELINE_ARC);
    // No start parameters: the tool, the section and the other parameters only.
    let first = cnc::serialize(&head(10.0).split_off(3)) + BASELINE_ARC;
    for stream in [after_touch, redeclared, first] {
        let out = fanuc(&stream);
        assert!(arc_blocks(&out.program, false).is_empty(), "{}", out.program);
        let refused: Vec<_> = out.warnings.iter().filter(|w| cnc::is_unknown_arc_start_warning(w)).collect();
        assert_eq!(refused.len(), 1, "{stream}\n{:?}", out.warnings);
    }
    // A known start keeps the stated full circle through the same path.
    let known = cnc::serialize(&head(10.0)) + BASELINE_ARC;
    let out = fanuc(&known);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let arcs = arc_blocks(&out.program, false);
    assert_eq!(arcs.len(), 1, "{}", out.program);
    assert!(arcs[0].coincident, "{}", arcs[0].line);
}

#[test]
fn standalone_post_refuses_a_saved_baseline_arc_after_touch() {
    let dir = tempfile::tempdir().expect("temp dir");
    let script = dir.path().join("minimal.cps");
    let input = dir.path().join("input.cnc");
    let output = dir.path().join("output.nc");
    std::fs::write(&script, "function onOpen() { writeln('%'); }\nfunction onComment() {}\n")
        .expect("script");
    let stream = cnc::serialize(&[head(10.0), vec![touch()]].concat()) + BASELINE_ARC;
    std::fs::write(&input, stream).expect("saved stream");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_post"))
            .args([&script, &input, &output])
            .output()
            .expect("run post")
    };
    let result = run();
    assert!(!result.status.success(), "{result:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("refused: start position is unknown"), "{stderr}");
    assert!(!output.exists(), "refusal must not create output");
    std::fs::write(&output, "previous output\n").expect("existing output");
    assert!(!run().status.success());
    assert_eq!(std::fs::read_to_string(&output).expect("existing output"), "previous output\n");
}
