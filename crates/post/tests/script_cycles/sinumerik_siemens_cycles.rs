//! #7076: native SINUMERIK hole cycles (`CYCLE81`..`CYCLE85`) and named
//! refusals on the Siemens 840D post when `controller.sinumerik_language` is
//! `siemens` (or `postOptions.language` is `"siemens"`), keeping ISO dialect M
//! (`G73`, `G80`-`G89`, #4313) as the unstated default.
//! Provenance: our own tests and public SINUMERIK 840D / 840D sl Cycles
//! Programming Manual parameter orders; no vendor script text.
//!
//! Gate map (M4.4): covers assets/posts/sinumerik.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{CycleKind, MoveKind};
use camcraft_post::post::{
    cnc::{self, CycleRec, MoveRec, Record},
    engine,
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

fn siemens_machine() -> Value {
    json!({
        "general": { "model": "840D PL MILL", "vendor": "Camcraft", "kind": "mill" },
        "controller": { "sinumerik_language": "siemens" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -300.0, "max": 300.0 } },
                { "id": "y", "name": "Y", "type": "linear", "travel": { "min": -200.0, "max": 200.0 } },
                { "id": "col", "name": "Z", "type": "linear", "travel": { "min": -300.0, "max": 0.0 }, "safe_retract": 0.0 }
            ] }]
        } }
    })
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> Record {
    Record::Move(MoveRec {
        kind,
        x,
        y,
        z,
        feed,
        center: None,
        ccw: false,
        plane: Default::default(),
        abc: None,
    })
}

fn single_hole(kind: CycleKind, peck: f64, dwell: f64, rpm: f64, feed: f64) -> String {
    let records = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(rpm) },
        Record::Param { name: "ClearancePlane".into(), value: json!(10.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(5.0) },
        Record::Tool { number: 4, name: "CYCLE TOOL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind,
            x: 10.0,
            y: 10.0,
            r_z: 2.0,
            bottom_z: -12.0,
            entry_z: 0.0,
            peck,
            dwell,
            first_move: 1,
            feed: Some(feed),
        }),
        mv(MoveKind::Plunge, 10.0, 10.0, -12.0, Some(feed)),
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        mv(MoveKind::Rapid, 10.0, 10.0, 5.0, None),
        Record::Section { begin: false },
    ];
    cnc::serialize(&records)
}

fn assert_no_iso_cycles(program: &str) {
    let iso = ["G73", "G80", "G81", "G82", "G83", "G84", "G85", "G86", "G87", "G88", "G89"];
    for line in program.lines() {
        let code = line.split(';').next().unwrap_or("");
        for w in code.split_whitespace() {
            assert!(!iso.contains(&w), "ISO cycle word {w} must never appear in siemens mode:\n{program}");
        }
    }
}

#[test]
fn siemens_mode_posts_native_hole_cycles_without_iso_words() {
    let m = siemens_machine();
    let cases = [
        (CycleKind::Drill, 0.0, 0.0, 1500.0, 120.0, "CYCLE81(2,2,0,-12)", Some("F120")),
        (CycleKind::Spot, 0.0, 0.5, 1500.0, 120.0, "CYCLE82(2,2,0,-12,,0.5)", Some("F120")),
        (CycleKind::Spot, 0.0, 0.001, 1500.0, 120.0, "CYCLE82(2,2,0,-12,,0.001)", Some("F120")),
        (CycleKind::Peck, 3.0, 0.0, 1500.0, 120.0, "CYCLE83(2,2,0,-12,,,3,0,0,0,1,0)", Some("F120")),
        (CycleKind::Peck, 3.0, 0.25, 1500.0, 120.0, "CYCLE83(2,2,0,-12,,,3,0,0,0,1,0,,,,0.25)", Some("F120")),
        (CycleKind::Deep, 4.0, 0.25, 1500.0, 120.0, "CYCLE83(2,2,0,-12,,,4,0,0,0,1,1,,,,0.25)", Some("F120")),
        (CycleKind::Tap, 0.0, 0.2, 1000.0, 1250.0, "CYCLE84(2,2,0,-12,,0.2,3,,1.25,0,1000,1000)", None),
        (CycleKind::Ream, 0.0, 0.5, 800.0, 100.0, "CYCLE85(2,2,0,-12,,0.5,100,100)", None),
    ];
    for (kind, peck, dwell, rpm, feed, want_cycle, want_feed) in cases {
        let out = engine::run(&cps(), &m, &single_hole(kind, peck, dwell, rpm, feed)).expect("engine");
        assert!(out.warnings.is_empty(), "{kind:?}: {:?}", out.warnings);
        assert!(out.program.contains(want_cycle), "{kind:?} expected {want_cycle} in:\n{}", out.program);
        if let Some(f) = want_feed {
            assert!(out.program.split_whitespace().any(|w| w == f), "{kind:?} expected {f} in:\n{}", out.program);
        }
        assert_no_iso_cycles(&out.program);
    }
}

#[test]
fn siemens_mode_posts_inch_cycles_and_multiple_holes() {
    let m = siemens_machine();
    let records = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(12.7) },
        Record::Param { name: "RetractPlane".into(), value: json!(6.35) },
        Record::Tool { number: 2, name: "INCH PECK".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.4, 25.4, 2.54, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Peck,
            x: 25.4,
            y: 25.4,
            r_z: 2.54,
            bottom_z: -12.7,
            entry_z: 0.0,
            peck: 3.175,
            dwell: 0.0,
            first_move: 1,
            feed: Some(254.0),
        }),
        mv(MoveKind::Plunge, 25.4, 25.4, -12.7, Some(254.0)),
        mv(MoveKind::Rapid, 25.4, 25.4, 6.35, None),
        mv(MoveKind::Rapid, 50.8, 25.4, 6.35, None),
        mv(MoveKind::Rapid, 50.8, 25.4, 2.54, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Peck,
            x: 50.8,
            y: 25.4,
            r_z: 2.54,
            bottom_z: -12.7,
            entry_z: 0.0,
            peck: 3.175,
            dwell: 0.0,
            first_move: 5,
            feed: Some(254.0),
        }),
        mv(MoveKind::Plunge, 50.8, 25.4, -12.7, Some(254.0)),
        mv(MoveKind::Rapid, 50.8, 25.4, 6.35, None),
        Record::Section { begin: false },
    ];
    let opts = json!({ "Units": "inch" });
    let out = engine::run_with(&cps(), &m, &cnc::serialize(&records), &opts).expect("engine");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("G700"), "{}", out.program);
    assert_eq!(out.program.matches("CYCLE83(0.1,0.1,0,-0.5,,,0.125,0,0,0,1,0)").count(), 2, "{}", out.program);
    assert!(out.program.split_whitespace().any(|w| w == "F10"), "{}", out.program);
    assert_no_iso_cycles(&out.program);
}

#[test]
fn siemens_mode_refuses_unsupported_cycle_forms_by_name() {
    let m = siemens_machine();
    for (kind, needle) in [
        (CycleKind::Bore, "BORE"),
        (CycleKind::BackBore, "BACKBORE"),
        (CycleKind::FineBore, "FINEBORE"),
        (CycleKind::FloatingTap, "floating"),
    ] {
        let out = engine::run(&cps(), &m, &single_hole(kind, 0.0, 0.0, 1000.0, 120.0)).expect("engine");
        assert!(
            out.warnings.iter().any(|w| w.to_ascii_lowercase().contains(&needle.to_ascii_lowercase())),
            "{kind:?} must refuse by name ({needle}): {:?}", out.warnings,
        );
        assert_no_iso_cycles(&out.program);
        assert!(!out.program.contains("Z-12"), "{kind:?} must not leak raw plunge:\n{}", out.program);
    }

    for kind in [CycleKind::Peck, CycleKind::Deep] {
        let out = engine::run(&cps(), &m, &single_hole(kind, 0.0, 0.0, 1000.0, 120.0)).expect("engine");
        assert!(out.warnings.iter().any(|w| w.contains("CYCLE83") && w.contains("peck")), "{kind:?}: {:?}", out.warnings);
        assert!(!out.program.contains("CYCLE83"), "{}", out.program);
        assert_no_iso_cycles(&out.program);
    }

    let bad_pitch = engine::run(&cps(), &m, &single_hole(CycleKind::Tap, 0.0, 0.0, 333.0, 100.0)).expect("engine");
    assert!(bad_pitch.warnings.iter().any(|w| w.contains("CYCLE84") && w.contains("pitch")), "{:?}", bad_pitch.warnings);
    assert!(!bad_pitch.program.contains("CYCLE84"), "{}", bad_pitch.program);
    assert_no_iso_cycles(&bad_pitch.program);

    let no_feed = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(10.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(5.0) },
        Record::Tool { number: 4, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -12.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: None,
        }),
        Record::Section { begin: false },
    ]);
    let missing_feed = engine::run(&cps(), &m, &no_feed).expect("engine");
    assert!(missing_feed.warnings.iter().any(|w| w.contains("CYCLE81") && w.contains("feed rate")), "{:?}", missing_feed.warnings);
    assert_no_iso_cycles(&missing_feed.program);

    let no_spindle = cnc::serialize(&[
        Record::Param { name: "ClearancePlane".into(), value: json!(10.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(5.0) },
        Record::Tool { number: 4, name: "DRILL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -12.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
        }),
        Record::Section { begin: false },
    ]);
    let stopped = engine::run(&cps(), &m, &no_spindle).expect("engine");
    assert!(stopped.warnings.iter().any(|w| w.contains("spindle stopped")), "{:?}", stopped.warnings);
    assert_no_iso_cycles(&stopped.program);
}

#[test]
fn siemens_mode_updates_modal_feed_applies_origin_and_seats_back_to_back_holes() {
    let m = siemens_machine();
    let records = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(20.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(15.0) },
        Record::Param { name: "OriginX".into(), value: json!(100.0) },
        Record::Param { name: "OriginY".into(), value: json!(50.0) },
        Record::Param { name: "OriginZ".into(), value: json!(10.0) },
        Record::Tool { number: 4, name: "CYCLE TOOL".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 110.0, 60.0, 12.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 110.0, y: 60.0, r_z: 12.0, bottom_z: -2.0,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
        }),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 130.0, y: 60.0, r_z: 12.0, bottom_z: -5.0,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(200.0),
        }),
        Record::Section { begin: false },
    ];
    let out = engine::run(&cps(), &m, &cnc::serialize(&records)).expect("engine");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(out.program.contains("F120\n"), "{}", out.program);
    assert!(out.program.contains("CYCLE81(2,2,0,-12)"), "{}", out.program);
    assert!(out.program.contains("G0 Z5\n"), "hop before second hole:\n{}", out.program);
    assert!(out.program.contains("G0 X30 Y10\n"), "{}", out.program);
    assert!(out.program.contains("F200\n"), "updated feed:\n{}", out.program);
    assert!(out.program.contains("CYCLE81(2,2,0,-15)"), "{}", out.program);
    assert_no_iso_cycles(&out.program);
}

#[test]
fn siemens_mode_always_writes_xy_before_native_cycle_when_section_has_no_prior_move() {
    let m = siemens_machine();
    // Case 1: first motion of the section is Cycle with ClearancePlane == RetractPlane == R.
    let first_is_cycle = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(12.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(12.0) },
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 12.0, y: 7.0, r_z: 12.0, bottom_z: -2.803,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(90.0),
        }),
        mv(MoveKind::Plunge, 12.0, 7.0, -2.803, Some(90.0)),
        mv(MoveKind::Rapid, 12.0, 7.0, 12.0, None),
        Record::Section { begin: false },
    ]);
    let out1 = engine::run(&cps(), &m, &first_is_cycle).expect("engine");
    assert!(out1.warnings.is_empty(), "{:?}", out1.warnings);
    let cyc1_pos = out1.program.find("CYCLE81(12,12,0,-2.803)").expect("CYCLE81 written");
    let xy1_pos = out1.program[..cyc1_pos].find("X12 Y7").expect("X12 Y7 must precede CYCLE81");
    assert!(out1.program[..xy1_pos].contains("Z12"), "clearance Z must precede X12 Y7:\n{}", out1.program);
    assert_no_iso_cycles(&out1.program);

    // Case 2: second section with the SAME tool (xyUnknown == false) whose first record is Cycle.
    let same_tool_second_section = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(12.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(12.0) },
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 12.0, y: 7.0, r_z: 12.0, bottom_z: -2.803,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(90.0),
        }),
        mv(MoveKind::Plunge, 12.0, 7.0, -2.803, Some(90.0)),
        Record::Section { begin: false },
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(15.0) },
        Record::Param { name: "RetractPlane".into(), value: json!(12.0) },
        Record::Section { begin: true },
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 30.0, y: 40.0, r_z: 12.0, bottom_z: -5.0,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(110.0),
        }),
        mv(MoveKind::Plunge, 30.0, 40.0, -5.0, Some(110.0)),
        Record::Section { begin: false },
    ]);
    let out2 = engine::run(&cps(), &m, &same_tool_second_section).expect("engine");
    assert!(out2.warnings.is_empty(), "{:?}", out2.warnings);
    let cyc2_pos = out2.program.find("CYCLE81(12,12,0,-5)").expect("second CYCLE81 written");
    let after_first = out2.program.find("CYCLE81(12,12,0,-2.803)").unwrap();
    let sec2 = &out2.program[after_first..cyc2_pos];
    assert!(sec2.contains("G0 Z15\n"), "second section clearance before X/Y:\n{}", out2.program);
    assert!(sec2.contains("G0 X30 Y40\n"), "second section must write X30 Y40 before CYCLE81:\n{}", out2.program);
    assert!(sec2.contains("G0 Z12\n"), "second section descend to R before CYCLE81:\n{}", out2.program);
    assert_no_iso_cycles(&out2.program);

    // Case 3: back-to-back away hole without RetractPlane refuses and writes no CYCLE81 for the unseated hole.
    let no_hop_away = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(12.0) },
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -5.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(90.0),
        }),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 30.0, y: 40.0, r_z: 2.0, bottom_z: -5.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(90.0),
        }),
        Record::Section { begin: false },
    ]);
    let out3 = engine::run(&cps(), &m, &no_hop_away).expect("engine");
    assert!(out3.warnings.iter().any(|w| w.contains("no RetractPlane to traverse at")), "{:?}", out3.warnings);
    assert_eq!(out3.program.matches("CYCLE81(").count(), 1, "must not emit second unseated CYCLE81:\n{}", out3.program);

    // Case 4: section starts with Cycle and has neither ClearancePlane nor RetractPlane -> refuses and emits no CYCLE81.
    let no_planes = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 12.0, y: 7.0, r_z: 12.0, bottom_z: -2.803,
            entry_z: 10.0, peck: 0.0, dwell: 0.0, first_move: 0, feed: Some(90.0),
        }),
        mv(MoveKind::Plunge, 12.0, 7.0, -2.803, Some(90.0)),
        Record::Section { begin: false },
    ]);
    let out4 = engine::run(&cps(), &m, &no_planes).expect("engine");
    assert!(!out4.warnings.is_empty(), "must refuse missing clearance height");
    assert!(!out4.program.contains("CYCLE81"), "must not emit CYCLE81 without X/Y:\n{}", out4.program);
    assert!(!out4.program.contains("Z-2.803"), "must not leak raw plunge:\n{}", out4.program);
}

#[test]
fn iso_mode_away_no_hop_cycle_refusal_swallows_expanded_plunge() {
    let stream = cnc::serialize(&[
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "ClearancePlane".into(), value: json!(12.0) },
        Record::Tool { number: 1, name: "DRILL 6".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 10.0, y: 10.0, r_z: 2.0, bottom_z: -5.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
        }),
        mv(MoveKind::Plunge, 10.0, 10.0, -5.0, Some(120.0)),
        mv(MoveKind::Rapid, 10.0, 10.0, 2.0, None),
        Record::Cycle(CycleRec {
            kind: CycleKind::Drill, x: 30.0, y: 40.0, r_z: 2.0, bottom_z: -12.0,
            entry_z: 0.0, peck: 0.0, dwell: 0.0, first_move: 3, feed: Some(120.0),
        }),
        mv(MoveKind::Plunge, 30.0, 40.0, -12.0, Some(120.0)),
        mv(MoveKind::Rapid, 30.0, 40.0, 2.0, None),
        mv(MoveKind::Rapid, 30.0, 40.0, 12.0, None),
        Record::Section { begin: false },
    ]);
    let out = engine::run(&cps(), &json!({}), &stream).expect("engine");
    assert!(out.warnings.iter().any(|w| w.contains("no RetractPlane to traverse at")), "{:?}", out.warnings);
    assert_eq!(out.program.matches("G81").count(), 1, "refused hole must emit no second G81:\n{}", out.program);
    assert!(!out.program.contains("G1 "), "refused hole must not leak raw G1 plunge:\n{}", out.program);
    assert!(!out.program.contains("Z-12"), "refused hole must not leak cut depth:\n{}", out.program);
}
