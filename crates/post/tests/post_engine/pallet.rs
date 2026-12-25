//! #5556: a named pallet posted through a script that does not declare
//! `palletChange = true` warns by name; blank is unstated; `0` counts.
//! Provenance: moved out of `post_engine.rs` (400-line file rule).

use camcraft_post::post::cnc::{self, Record};
use camcraft_post::post::engine;
use serde_json::json;

#[test]
fn a_pallet_asked_of_a_script_without_pallet_change_is_refused_by_name() {
    let stream = cnc::serialize(&[
        Record::Param { name: "OperationName".into(), value: json!("Face1") },
        Record::Param { name: "Pallet".into(), value: json!("P2") },
        Record::Section { begin: true },
        Record::Section { begin: false },
    ]);
    let body = "function onSection() {}\n";
    let deaf = engine::run(body, &serde_json::Value::Null, &stream).expect("the script runs");
    assert_eq!(deaf.warnings.len(), 1, "{:?}", deaf.warnings);
    let w = &deaf.warnings[0];
    assert!(w.starts_with("operation Face1:"), "{w}");
    assert!(w.contains("P2"), "{w}");
    assert!(w.contains("palletChange"), "{w}");
    assert!(!deaf.program.contains("M60"), "{}", deaf.program);

    // An empty string does not survive serialize (the text form needs a value), so the stream is written out.
    let blank = "; HSMW-CNC v1\nPARAM OperationName Face1\nPARAM Pallet \"\"\nSECTION\nENDSECTION\n";
    let quiet = engine::run(body, &serde_json::Value::Null, blank).expect("a blank pallet runs");
    assert!(quiet.warnings.is_empty(), "{:?}", quiet.warnings);

    let zero = cnc::serialize(&[
        Record::Param { name: "OperationName".into(), value: json!("Face1") },
        Record::Param { name: "Pallet".into(), value: json!(0) },
        Record::Section { begin: true },
        Record::Section { begin: false },
    ]);
    let numbered = engine::run(body, &serde_json::Value::Null, &zero).expect("pallet 0 runs");
    assert!(numbered.warnings.iter().any(|w| w.contains('0') && w.contains("palletChange")), "{:?}", numbered.warnings);

    let hearing = format!("palletChange = true;\n{body}");
    let out = engine::run(&hearing, &serde_json::Value::Null, &stream).expect("the script runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}
