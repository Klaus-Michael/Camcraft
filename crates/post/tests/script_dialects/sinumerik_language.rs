//! #7076: `controller.sinumerik_language` (`siemens` | `iso_dialect_m`) and
//! `controller.sinumerik_cycle832` validation, mirroring, mounted/raw doors,
//! and `CYCLE832` suppression on 840D powerline software levels below 6.5.
//! Provenance: our own tests over our own post and machine-file grammar; no
//! vendor script text.
//!
//! Gate map (M4.4): covers assets/posts/sinumerik.cps, camcraft_post::post::engine,
//! camcraft_post::post::machine_installation, camcraft_post::machine (sinumerik_language, sinumerik_cycle832).

use camcraft_post::cl::{CycleKind, MoveKind};
use camcraft_post::machine::{parse_mch, SinumerikLanguage};
use camcraft_post::post::{
    cnc::{self, CycleRec, MoveRec, Record},
    engine, machine,
};
use serde_json::{json, Value};
use std::path::Path;

fn read(rel: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../")
            .join(rel),
    )
    .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn cps() -> String {
    read("assets/posts/sinumerik.cps")
}

fn file_form(controller: Value) -> String {
    json!({
        "general": { "model": "840D VMC", "vendor": "Camcraft", "kind": "mill" },
        "controller": controller,
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } },
                { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } },
                { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -300.0, "max": 0.0 }, "safe_retract": 0.0 }
            ] }]
        } }
    })
    .to_string()
}

fn mounted(text: &str) -> Value {
    machine::mirror(&parse_mch(text).unwrap_or_else(|e| panic!("parses: {e}")))
}

fn drill_and_smooth_stream(smooth: bool) -> String {
    let mut records = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(10.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(5.0) },
    ];
    if smooth {
        records.push(Record::Param { name: "Smoothing".into(), value: json!(0.01) });
        records.push(Record::Param { name: "SmoothingMode".into(), value: json!("finish") });
    }
    records.extend([
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 10.0, y: 10.0, z: 2.0,
            feed: None, center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -10.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Plunge, x: 10.0, y: 10.0, z: -10.0,
            feed: Some(120.0), center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Move(MoveRec {
            kind: MoveKind::Rapid, x: 10.0, y: 10.0, z: 5.0,
            feed: None, center: None, ccw: false, plane: Default::default(), abc: None,
        }),
        Record::Section { begin: false },
    ]);
    cnc::serialize(&records)
}

#[test]
fn language_and_cycle832_flags_parse_mirror_and_refuse_bad_values() {
    let text = file_form(json!({ "sinumerik_language": "siemens", "sinumerik_cycle832": false }));
    let parsed = parse_mch(&text).expect("parses");
    assert_eq!(parsed.sinumerik_language, Some(SinumerikLanguage::Siemens));
    assert_eq!(parsed.sinumerik_cycle832, Some(false));

    let iso_text = file_form(json!({ "sinumerik_language": "iso_dialect_m" }));
    assert_eq!(parse_mch(&iso_text).unwrap().sinumerik_language, Some(SinumerikLanguage::IsoDialectM));
    assert_eq!(parse_mch(&file_form(json!({}))).unwrap().sinumerik_language, None);

    let stream = drill_and_smooth_stream(false);
    for door in [mounted(&text), serde_json::from_str(&text).unwrap()] {
        let out = engine::run(&cps(), &door, &stream).expect("posts");
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert!(out.program.contains("CYCLE81(2,2,0,-10)"), "{}", out.program);
        assert!(!out.program.contains("G80") && !out.program.contains("G81"), "{}", out.program);
    }

    let bad_lang = file_form(json!({ "sinumerik_language": "fanuc" }));
    let err = parse_mch(&bad_lang).unwrap_err();
    assert!(err.contains("controller.sinumerik_language") && err.contains("fanuc"), "{err}");
    let eng_err = engine::run(&cps(), &serde_json::from_str(&bad_lang).unwrap(), &stream).unwrap_err().to_string();
    assert!(eng_err.contains("controller.sinumerik_language") && eng_err.contains("fanuc"), "{eng_err}");

    let bad_c832 = file_form(json!({ "sinumerik_cycle832": "off" }));
    let err = parse_mch(&bad_c832).unwrap_err();
    assert!(err.contains("controller.sinumerik_cycle832"), "{err}");
    let eng_err = engine::run(&cps(), &serde_json::from_str(&bad_c832).unwrap(), &stream).unwrap_err().to_string();
    assert!(eng_err.contains("controller.sinumerik_cycle832"), "{eng_err}");
}

#[test]
fn siemens_mode_suppresses_cycle832_when_disabled_or_below_software_level() {
    let stream = drill_and_smooth_stream(true);
    let cases = [
        (json!({ "sinumerik_language": "siemens", "sinumerik_cycle832": false }), false),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D powerline", "nc_software": "6.3" } }), false),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D", "nc_software": "06.03.18" } }), false),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D", "nc_software": "06.05.28" } }), true),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D", "nc_software": "6.12" } }), true),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D", "nc_software": "06.12.01" } }), true),
        (json!({ "sinumerik_language": "siemens", "identity": { "model": "SINUMERIK 840D sl", "nc_software": "4.5" } }), true),
        (json!({ "sinumerik_language": "siemens", "sinumerik_cycle832": true, "identity": { "model": "SINUMERIK 840D", "nc_software": "6.3" } }), true),
    ];
    for (controller, want_cycle832) in cases {
        let text = file_form(controller.clone());
        for door in [mounted(&text), serde_json::from_str(&text).unwrap()] {
            let out = engine::run(&cps(), &door, &stream).expect("posts");
            assert!(out.warnings.is_empty(), "{controller}: {:?}", out.warnings);
            if want_cycle832 {
                assert!(out.program.contains("CYCLE832(0.01,_FINISH,1)"), "{controller}:\n{}", out.program);
                assert!(out.program.contains("CYCLE832()"), "{controller}:\n{}", out.program);
            } else {
                assert!(!out.program.contains("CYCLE832"), "{controller} must suppress CYCLE832:\n{}", out.program);
                assert!(out.program.contains("SMOOTHING NOT WRITTEN"), "{controller}:\n{}", out.program);
            }
        }
    }
}

#[test]
fn language_post_option_overrides_unstated_machine_and_default_keeps_iso() {
    let stream = drill_and_smooth_stream(false);
    let default_m = file_form(json!({}));
    let default_out = engine::run(&cps(), &mounted(&default_m), &stream).expect("posts");
    assert!(default_out.warnings.is_empty(), "{:?}", default_out.warnings);
    assert!(default_out.program.contains("G81 X10 Y10 Z-10 R2 F120"), "{}", default_out.program);
    assert!(default_out.program.contains("G80"), "{}", default_out.program);

    let opt_siemens = engine::run_with(&cps(), &mounted(&default_m), &stream, &json!({ "language": "siemens" })).expect("posts");
    assert!(opt_siemens.warnings.is_empty(), "{:?}", opt_siemens.warnings);
    assert!(opt_siemens.program.contains("CYCLE81(2,2,0,-10)"), "{}", opt_siemens.program);
    assert!(!opt_siemens.program.contains("G80") && !opt_siemens.program.contains("G81"), "{}", opt_siemens.program);
}
