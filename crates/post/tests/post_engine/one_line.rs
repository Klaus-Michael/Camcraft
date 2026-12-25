//! #7999: a record stream keeps one record on each CL line. A control
//! character in a TOOL name, a PARAM name or string value, or a WARN text
//! is refused, and no program is written.
//! Provenance: our own stream and scripts, written here.
//!
//! Gate map: covers camcraft_post::post (engine, cnc, cnc_line).

use camcraft_post::cl::MoveKind;
use camcraft_post::post::cnc::{self, CncError, MoveRec, Record};
use camcraft_post::post::{cnc_line, engine};
use serde_json::{json, Value};

const CPS: &str = r#"
function onLinear() { writeBlock("LIN", formatUnit(properties.X), formatUnit(properties.Y), formatUnit(properties.Z)); }
"#;

/// A line break and the record that a split line would read as.
const EXTRA: &str = "\nFeed X 9000 Y 8000 Z -50000";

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

/// A program with one record `first` after the operation name.
fn body(first: Record) -> Vec<Record> {
    vec![
        Record::Param { name: "OperationName".into(), value: json!("Op1") },
        first,
        Record::Section { begin: true },
        linear(1.0),
        Record::Section { begin: false },
    ]
}

/// The refusal text of a stream that must be refused.
fn refusal(records: &[Record]) -> String {
    engine::run_program_with(CPS, &Value::Null, records, &Value::Null, &Default::default())
        .map(|o| o.program)
        .expect_err("the stream is refused")
        .to_string()
}

#[test]
fn a_line_break_in_a_tool_name_is_refused() {
    let records = body(Record::Tool { number: 1, name: format!("T1{EXTRA}") });
    let text = refusal(&records);
    assert!(text.contains("record 2"), "the record number: {text}");
    assert!(text.contains("the TOOL 1 name"), "the field: {text}");
    assert!(text.contains("control character"), "the reason: {text}");
}

#[test]
fn a_line_break_in_a_param_value_is_refused() {
    let records = body(Record::Param { name: "SetupName".into(), value: json!(format!("S{EXTRA}")) });
    let text = refusal(&records);
    assert!(text.contains("the PARAM SetupName value"), "the field: {text}");
}

#[test]
fn a_line_break_in_a_param_name_is_refused() {
    let records = body(Record::Param { name: format!("Setup{EXTRA}"), value: json!(1.0) });
    let text = refusal(&records);
    assert!(text.contains("a PARAM name"), "the field: {text}");
}

#[test]
fn a_line_break_in_a_warn_text_is_refused() {
    let records = body(Record::warn(format!("gouge{EXTRA}")));
    let text = refusal(&records);
    assert!(text.contains("the WARN text"), "the field: {text}");
}

#[test]
fn a_carriage_return_in_a_tool_name_is_refused() {
    let records = body(Record::Tool { number: 1, name: "T1\rFeed X 9000 Y 8000 Z -50000".into() });
    assert!(engine::run_program_with(CPS, &Value::Null, &records, &Value::Null, &Default::default()).is_err());
}

/// A tab does not split a line, but it is a control character too, as for
/// the tool rename and the operation labels.
#[test]
fn a_tab_in_a_param_value_is_refused() {
    let records = body(Record::Param { name: "SetupName".into(), value: json!("S1\tS2") });
    let text = refusal(&records);
    assert!(text.contains("the PARAM SetupName value"), "the field: {text}");
    assert!(text.contains("control character"), "the reason: {text}");
}

#[test]
fn the_guard_names_the_record_number() {
    let records = body(Record::Tool { number: 1, name: format!("T1{EXTRA}") });
    let r = cnc_line::text(&records);
    assert!(matches!(r, Err(CncError::Text { record: 2, .. })), "the record number of the refusal: {r:?}");
}

#[test]
fn a_stream_with_no_control_character_posts_as_before() {
    let records = body(Record::Tool { number: 1, name: "T1".into() });
    let text = cnc_line::text(&records).expect("the text is written");
    assert_eq!(text, cnc::serialize(&records), "the same CL text as before");

    let by_records = engine::run_program_with(CPS, &Value::Null, &records, &Value::Null, &Default::default()).expect("records post");
    let by_text = engine::run_program_with(CPS, &Value::Null, text.as_str(), &Value::Null, &Default::default()).expect("text posts");
    assert_eq!(by_records.program, by_text.program, "the same program, byte for byte");
    assert!(by_records.program.contains("LIN 1 0.333 -1"), "the move is posted: {}", by_records.program);
    assert!(!by_records.program.contains("LIN 9 8 -50"), "no split move: {}", by_records.program);
}
