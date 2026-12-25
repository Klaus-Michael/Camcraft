//! #5859: each warning of the post engine has its data (operation, kind,
//! move, blocking) next to its text, and the data comes from the stream,
//! never from the text. A warning that a post script writes has no data
//! and still counts. Records post the same program and the same warning
//! list as their CL text.
//! Provenance: our own stream and scripts, written here.
//!
//! Gate map: covers camcraft_post::post (engine, cnc).

use camcraft_post::cl::MoveKind;
use camcraft_post::post::cnc::{self, MoveRec, Record};
use camcraft_post::post::{engine, PostWarning, WarnInfo};
use serde_json::{json, Value};

/// An operation name with the join separator and the count words of the
/// refusal text in it: a reader that splits the text gets it wrong.
const HOSTILE: &str = "A; 2 warning(s): B";
const PLAIN: &str = "B";
const GOUGE: &str = "tool gouges the part at move 3";
const SCRIPT: &str = "custom: this post refuses the program";

const CPS: &str = r#"
function onLinear() { writeBlock("LIN", formatUnit(properties.X), formatUnit(properties.Y), formatUnit(properties.Z)); }
function onClose() { message("custom: this post refuses the program"); }
"#;

fn info(op: &str, kind: &'static str, at: Option<usize>) -> WarnInfo {
    WarnInfo { op: op.into(), kind, at, blocks_post: true, finding: Value::Null }
}

fn found(op: &str, message: &str, kind: &'static str, at: Option<usize>) -> Record {
    PostWarning::found(format!("{op}: {message}"), info(op, kind, at)).record()
}

fn linear(x: f64) -> Record {
    Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x,
        y: 1.0 / 3.0,
        z: -1.0,
        feed: Some(500.0),
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: None,
    })
}

/// Two operations with the same finding text, the same finding twice, a
/// finding with no move, and a `WARN` with no data.
fn stream() -> Vec<Record> {
    let mut out = Vec::new();
    for (op, more) in [(HOSTILE, false), (PLAIN, true)] {
        out.push(Record::Param { name: "OperationName".into(), value: json!(op) });
        out.push(found(op, GOUGE, "gouge", Some(3)));
        if more {
            out.push(found(op, GOUGE, "gouge", Some(3)));
            out.push(found(op, "the kerf crosses the cut", "crossing", None));
            out.push(Record::warn("a stream warning with no data"));
        }
        out.push(Record::Section { begin: true });
        out.push(linear(1.0));
        out.push(linear(2.0 / 3.0));
        out.push(Record::Section { begin: false });
    }
    out
}

#[test]
fn each_warning_keeps_its_own_data_next_to_its_text() {
    let out = engine::run_program_with(CPS, &Value::Null, &stream(), &Value::Null, &Default::default())
        .expect("the post runs");
    let texts: Vec<&str> = out.findings.iter().map(|f| f.text.as_str()).collect();
    assert_eq!(texts, out.warnings.iter().map(String::as_str).collect::<Vec<_>>(), "one entry per counted warning, in order");
    let data: Vec<Option<WarnInfo>> = out.findings.iter().map(|f| f.info.clone()).collect();
    assert_eq!(
        data,
        vec![
            Some(info(HOSTILE, "gouge", Some(3))),
            Some(info(PLAIN, "gouge", Some(3))),
            Some(info(PLAIN, "gouge", Some(3))),
            Some(info(PLAIN, "crossing", None)),
            None,
            None,
        ],
        "{:#?}",
        out.findings
    );
    assert_eq!(out.warnings[1], format!("{PLAIN}: {GOUGE}"));
    assert!(out.warnings[0].ends_with(&out.warnings[1]), "the hostile name ends with the plain op's text: {:?}", out.warnings);
    assert_eq!(out.warnings[5], SCRIPT, "the script's own warning keeps its text and counts");
}

#[test]
fn records_post_the_program_and_the_warnings_of_their_text() {
    let records = stream();
    let text = cnc::serialize(&records);
    let by_records = engine::run_program_with(CPS, &Value::Null, &records, &Value::Null, &Default::default()).expect("records post");
    let by_text = engine::run_program_with(CPS, &Value::Null, text.as_str(), &Value::Null, &Default::default()).expect("text posts");
    assert_eq!(by_records.program, by_text.program, "the same program, byte for byte");
    assert!(by_text.program.contains("LIN 0.667 0.333 -1"), "the text's rounding: {}", by_text.program);
    assert_eq!(by_records.warnings, by_text.warnings, "the same counted warnings");
    assert_eq!(by_text.findings.len(), by_text.warnings.len());
    assert!(by_text.findings.iter().all(|f| f.info.is_none()), "CL text carries no data: {:?}", by_text.findings);

    let fails = format!("var failOnWarning = true;\n{CPS}");
    let refused = |r: Result<engine::PostOutput, camcraft_post::post::PostError>| r.map(|o| o.program).expect_err("failOnWarning refuses").to_string();
    assert_eq!(
        refused(engine::run_program_with(&fails, &Value::Null, &records, &Value::Null, &Default::default())),
        refused(engine::run_program_with(&fails, &Value::Null, text.as_str(), &Value::Null, &Default::default())),
        "the same refusal text"
    );
}

#[test]
fn the_data_reads_as_the_verify_tool_finding() {
    let out = engine::run_program_with(CPS, &Value::Null, &stream(), &Value::Null, &Default::default())
        .expect("the post runs");
    let rows: Vec<Value> = out.findings.iter().map(PostWarning::to_json).collect();
    assert_eq!(
        rows[0],
        json!({ "op": HOSTILE, "move": 3, "kind": "gouge", "message": format!("{HOSTILE}: {GOUGE}"), "blocks_post": true })
    );
    assert_eq!(rows[3]["move"], Value::Null, "a finding with no move: {}", rows[3]);
    assert_eq!(rows[5], json!({ "op": null, "move": null, "kind": null, "message": SCRIPT, "blocks_post": true }));
}

/// #7927: the writer adds its own WARN line for an arc with no known
/// start, so the counts differ. Then no warning gets data.
#[test]
fn a_warning_that_the_writer_adds_gives_no_warning_data() {
    let records = vec![
        found("A", "first", "gouge", Some(1)),
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Feed,
            x: 2.0,
            y: 0.0,
            z: -1.0,
            feed: Some(500.0),
            center: Some((1.0, 0.0)),
            ccw: true,
            plane: Default::default(),
            abc: None,
        }),
        Record::Section { begin: false },
        found("B", "third", "crossing", Some(2)),
        Record::Section { begin: true },
        linear(1.0),
        Record::Section { begin: false },
    ];
    let out = engine::run_program_with(CPS, &Value::Null, &records, &Value::Null, &Default::default())
        .expect("the post runs");
    assert_eq!(
        out.warnings,
        vec![
            "A: first".to_string(),
            camcraft_post::post::arc_start::warning(3),
            "B: third".to_string(),
            SCRIPT.to_string(),
        ],
        "the writer adds one warning for the arc"
    );
    let texts: Vec<&str> = out.findings.iter().map(|f| f.text.as_str()).collect();
    let warnings: Vec<&str> = out.warnings.iter().map(String::as_str).collect();
    assert_eq!(texts, warnings, "one finding text for each warning, in order");
    assert!(
        out.findings.iter().all(|f| f.info.is_none()),
        "the counts differ, so no warning gets data: {:#?}",
        out.findings
    );

    let text = cnc::serialize(&records);
    let by_text = engine::run_program_with(CPS, &Value::Null, text.as_str(), &Value::Null, &Default::default()).expect("text posts");
    assert_eq!(out.warnings, by_text.warnings, "the same counted warnings");
}
