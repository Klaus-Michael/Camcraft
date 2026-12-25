//! Golden-output and dialect tests for `assets/posts/haas-lathe.cps` (#6330):
//! program frame, classic vs NGC safe start, motion (I/K arcs, no R arcs, no
//! G01 corner words, G98/G99, G04 P seconds), units & decimal points & integer-
//! only words, T word / home move / nose comp, G50 S + G96/G97, one M code per
//! block + M88/M89 before turret index, and canned cycles (G81, G82, G83 Q,
//! G84, G74 centre drill, one-block G76).
//!
//! Gate map: covers assets/posts/haas-lathe.cps, camcraft_post::post::engine.

use camcraft_post::cl::{ArcPlane, CompSide, CycleKind, MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, HaasControl, Machine};
use camcraft_post::post::cnc::{self, CycleRec, MoveRec, Record};
use camcraft_post::post::cnc_thread::ThreadRec;
use camcraft_post::post::engine;
use serde_json::{json, Value};

const CPS: &str = include_str!("../../../../assets/posts/haas-lathe.cps");

fn haas_lathe_mch(control: Option<HaasControl>) -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "Haas ST-10".into(),
        kind: Some("lathe".into()),
        haas_control: control,
        spindle_max: Some(6000.0),
        max_tool_number: Some(12),
        coolants: vec![
            Coolant { name: "Flood".into(), m_code: "M08".into() },
            Coolant { name: "High-Pressure".into(), m_code: "M88".into() },
            Coolant { name: "Air".into(), m_code: "M12".into() },
        ],
        ..Default::default()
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

fn arc_xz(x: f64, z: f64, cx: f64, cz: f64, ccw: bool, feed: f64) -> Record {
    Record::Move(MoveRec {
        kind: MoveKind::Feed,
        x,
        y: 0.0,
        z,
        feed: Some(feed),
        center: Some((cx, cz)),
        ccw,
        plane: ArcPlane::Xz,
        abc: None,
    })
}

fn preface(rpm: f64, tool: u32) -> Vec<Record> {
    vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(rpm) },
        Record::Param { name: "WorkOffset".into(), value: json!(1) },
        Record::Tool { number: tool, name: "CNMG 432".into() },
        Record::Section { begin: true },
    ]
}

fn post(recs: &[Record], control: Option<HaasControl>, opts: Value) -> engine::PostOutput {
    let out = engine::run_with(CPS, &haas_lathe_mch(control), &cnc::serialize(recs), &opts)
        .expect("haas-lathe runs");
    assert!(out.warnings.is_empty(), "unexpected warnings: {:?}", out.warnings);
    out
}

fn blocks(prog: &str) -> Vec<&str> {
    prog.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
}

#[test]
fn program_frame_and_safe_start_ngc_and_classic() {
    let mut r = preface(1200.0, 1);
    r.push(mv(MoveKind::Rapid, 15.0, 0.0, 2.0, None));
    r.push(mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(240.0)));
    r.push(Record::Section { begin: false });

    let ngc = post(&r, Some(HaasControl::Ngc), Value::Null);
    let ngc_lines = blocks(&ngc.program);
    assert_eq!(ngc_lines[0], "%");
    assert_eq!(ngc_lines[1], "O00001");
    assert_eq!(ngc_lines[2], "(Haas ST-10)");
    assert!(ngc_lines.contains(&"G00 G18 G21 G40 G80 G99 G172"), "{}", ngc.program);
    assert_eq!(ngc_lines[ngc_lines.len() - 2], "M30");
    assert_eq!(ngc_lines[ngc_lines.len() - 1], "%");

    let classic = post(&r, Some(HaasControl::Classic), json!({ "programNumberDigits": "4" }));
    let cl_lines = blocks(&classic.program);
    assert_eq!(cl_lines[0], "%");
    assert_eq!(cl_lines[1], "O0001");
    assert!(cl_lines.contains(&"G00 G18 G21 G40 G80 G99"), "{}", classic.program);
    assert!(!classic.program.contains("G172"), "classic writes no G172:\n{}", classic.program);
}

#[test]
fn motion_ik_arcs_no_r_no_g01_corner_words_and_g98_g99() {
    let mut r = preface(1000.0, 1);
    r.push(mv(MoveKind::Rapid, 10.0, 0.0, 5.0, None));
    r.push(mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(200.0)));
    r.push(arc_xz(12.0, -2.0, 12.0, 0.0, false, 200.0));
    r.push(Record::Section { begin: false });

    let out = post(&r, Some(HaasControl::Ngc), Value::Null);
    let arc_line = out.program.lines().find(|l| l.starts_with("G02 ") || l.starts_with("G03 ")).expect("arc line");
    assert!(arc_line.contains("I2.") && arc_line.contains("K0."), "I/K arc expected: {arc_line}");
    assert!(!arc_line.split_whitespace().any(|w| w.starts_with('R')), "no R arc: {arc_line}");
    for line in out.program.lines().filter(|l| l.starts_with("G01 ")) {
        for forbidden in ["I", "K", "R", "A", ",C", ",R"] {
            assert!(
                !line.split_whitespace().any(|w| w.starts_with(forbidden)),
                "G01 must not carry corner word {forbidden}: {line}"
            );
        }
    }

    let g98 = post(&r, Some(HaasControl::Ngc), json!({ "feedMode": "G98" }));
    assert!(g98.program.contains("G00 G18 G21 G40 G80 G98 G172"), "{}", g98.program);
    assert!(g98.program.contains("F200."), "G98 writes mm/min with decimal point:\n{}", g98.program);
}

#[test]
fn units_decimal_points_and_work_offsets() {
    let mut r = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        Record::Param { name: "WorkOffset".into(), value: json!(7) },
        Record::Tool { number: 1, name: "T1".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.4, 0.0, 25.4, None),
        mv(MoveKind::Feed, 12.7, 0.0, 0.0, Some(254.0)),
        Record::Section { begin: false },
    ];
    let inch = post(&r, Some(HaasControl::Ngc), json!({ "Units": "inch" }));
    assert!(inch.program.contains("G00 G18 G20 G40 G80 G99 G172"), "{}", inch.program);
    assert!(inch.program.contains("G154 P1\n"), "offset 7 -> G154 P1:\n{}", inch.program);
    assert!(inch.program.contains("G00 X2. Z1."), "diameter X=2., Z=1. with decimal points:\n{}", inch.program);
    assert!(inch.program.contains("F0.01"), "in/rev with decimal point:\n{}", inch.program);

    r[1] = Record::Param { name: "WorkOffset".into(), value: json!(105) };
    let classic_ext = post(&r, Some(HaasControl::Classic), json!({ "classicExtendedOffsets": true }));
    assert!(classic_ext.program.contains("G154 P99\n"), "offset 105 -> G154 P99:\n{}", classic_ext.program);
}

#[test]
fn t_word_home_move_and_nose_compensation() {
    let r = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1200.0) },
        Record::Param { name: "ToolOffset".into(), value: json!(15) },
        Record::Tool { number: 2, name: "FINISHER".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 5.0, None),
        Record::Comp { side: Some(CompSide::Right), radius_mm: 0.8, wear: false },
        mv(MoveKind::Feed, 16.0, 0.0, 0.0, Some(180.0)),
        mv(MoveKind::Feed, 16.0, 0.0, -20.0, Some(180.0)),
        Record::Comp { side: None, radius_mm: 0.8, wear: false },
        mv(MoveKind::Feed, 20.0, 0.0, -20.0, Some(180.0)),
        Record::Section { begin: false },
    ];
    let g28 = post(&r, Some(HaasControl::Ngc), Value::Null);
    assert!(g28.program.contains("T0215\n"), "station 02 offset 15:\n{}", g28.program);
    assert!(g28.program.contains("G01 G42 X32. Z0. F0.15\n"), "G42 engage:\n{}", g28.program);
    assert!(g28.program.contains("G01 G40 X40. Z-20. F0.15\n"), "G40 depart >= 2*R:\n{}", g28.program);
    assert!(g28.program.contains("G28 U0\nG28 W0\n"), "G28 U0 / W0 home:\n{}", g28.program);

    let g53 = post(&r, Some(HaasControl::Ngc), json!({ "safeRetract": "G53" }));
    assert!(g53.program.contains("G53 G00 X0.\nG53 G00 Z0.\n"), "G53 home:\n{}", g53.program);
}

#[test]
fn g50_s_alone_then_g96_g97_and_one_m_per_block_with_m89_before_turret_index() {
    let r = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(1500.0) },
        Record::Param { name: "SurfaceSpeed".into(), value: json!(180.0) },
        Record::Param { name: "MaxSpindleSpeed".into(), value: json!(3000.0) },
        Record::Param { name: "Coolant".into(), value: json!("high-pressure") },
        Record::Tool { number: 1, name: "ROUGH".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(300.0)),
        Record::Section { begin: false },
        Record::Param { name: "SpindleSpeed".into(), value: json!(1200.0) },
        Record::Param { name: "Coolant".into(), value: json!("flood") },
        Record::Tool { number: 2, name: "FINISH".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None),
        mv(MoveKind::Feed, 10.0, 0.0, 0.0, Some(180.0)),
        Record::Section { begin: false },
    ];
    let out = post(&r, Some(HaasControl::Ngc), Value::Null);
    for line in out.program.lines() {
        let code = line.split('(').next().unwrap_or("");
        let m_count = code.split_whitespace().filter(|w| w.starts_with('M')).count();
        assert!(m_count <= 1, "more than one M code in block: {line}");
        if code.contains("G50") {
            let words: Vec<&str> = code.split_whitespace().collect();
            assert_eq!(words.len(), 2, "G50 S must stand alone: {line}");
            assert!(words[0] == "G50" && words[1].starts_with('S'), "{line}");
        }
    }
    let m88_idx = out.program.find("M88\n").expect("M88 on");
    let m89_idx = out.program.find("M89\n").expect("M89 off");
    let t02_idx = out.program.find("T0202\n").expect("T0202");
    assert!(m88_idx < m89_idx && m89_idx < t02_idx, "M89 must precede turret index:\n{}", out.program);
    assert!(out.program.contains("G50 S3000\nG96 S180 M03\n"), "{}", out.program);
    assert!(out.program.contains("M05\nG97\n"), "G97 restored after G96:\n{}", out.program);
}

#[test]
fn canned_cycles_g81_g82_g83_g84_g74_and_one_block_g76() {
    let hole = |kind: CycleKind, peck: f64, dwell: f64| -> Vec<Record> {
        let mut r = preface(1000.0, 3);
        r.push(mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None));
        r.push(mv(MoveKind::Rapid, 0.0, 0.0, 2.0, None));
        r.push(Record::Cycle(CycleRec {
            kind,
            x: 0.0,
            y: 0.0,
            r_z: 2.0,
            bottom_z: -15.0,
            entry_z: 0.0,
            peck,
            dwell,
            first_move: 2,
            feed: Some(150.0),
        }));
        r.push(mv(MoveKind::Plunge, 0.0, 0.0, -15.0, Some(150.0)));
        r.push(mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None));
        r.push(Record::Section { begin: false });
        r
    };

    let g81 = post(&hole(CycleKind::Drill, 0.0, 0.0), Some(HaasControl::Ngc), Value::Null);
    assert!(g81.program.contains("G81 X0. Z-15. R2. F0.15\nG80\n"), "{}", g81.program);

    let g82 = post(&hole(CycleKind::Drill, 0.0, 0.5), Some(HaasControl::Ngc), Value::Null);
    assert!(g82.program.contains("G82 X0. Z-15. R2. P0.5 F0.15\nG80\n"), "{}", g82.program);

    let g83 = post(&hole(CycleKind::Peck, 3.0, 0.0), Some(HaasControl::Classic), Value::Null);
    assert!(g83.program.contains("G83 X0. Z-15. R2. Q3. F0.15\nG80\n"), "{}", g83.program);

    let g74 = post(&hole(CycleKind::Peck, 3.0, 0.0), Some(HaasControl::Ngc), json!({ "peckDrillCycle": "G74" }));
    assert!(g74.program.contains("G74 X0. Z-15. K3. F0.15\n"), "{}", g74.program);
    let g74_line = g74.program.lines().find(|l| l.starts_with("G74 ")).unwrap();
    assert!(!g74_line.contains(" I") && !g74_line.contains(" D"), "G74 centre drill has no I or D: {g74_line}");

    let mut tap = preface(500.0, 4);
    tap.push(mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None));
    tap.push(mv(MoveKind::Rapid, 0.0, 0.0, 2.0, None));
    tap.push(Record::Cycle(CycleRec {
        kind: CycleKind::Tap,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -12.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 2,
        feed: Some(625.0), // 1.25 mm pitch at 500 rpm
    }));
    tap.push(mv(MoveKind::Plunge, 0.0, 0.0, -12.0, Some(625.0)));
    tap.push(mv(MoveKind::Rapid, 0.0, 0.0, 5.0, None));
    tap.push(Record::Section { begin: false });
    let g84 = post(&tap, Some(HaasControl::Ngc), json!({ "rigidTapping": true }));
    assert!(g84.program.contains("G84 X0. Z-12. R2. F1.25\nG80\n"), "{}", g84.program);

    let g76_recs = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        Record::Tool { number: 5, name: "THREAD".into() },
        Record::Section { begin: true },
        Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 3.0],
            end: [9.08, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.16,
            lead: 1.5,
            height: 0.92,
            first_depth: 0.25,
            min_depth: 0.05,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 2,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        })),
        Record::Thread(None),
        Record::Section { begin: false },
    ];
    let g76 = post(&g76_recs, Some(HaasControl::Ngc), json!({ "Threading": "G76" }));
    assert!(g76.program.contains("M23\nG00 X22. Z3.\nG76 X18.16 Z-20. K0.92 D0.25 A60 P1 F1.5\n"), "{}", g76.program);
}

#[test]
fn threading_g32_and_g76_force_g99_under_g98_feed_mode() {
    // G32 under feedMode: "G98": forces G99 before the first G32 pass, then restores G98 for G01.
    let g32_recs = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        Record::Tool { number: 5, name: "THREAD".into() },
        Record::Section { begin: true },
        mv(MoveKind::Rapid, 9.5, 0.0, 3.0, None),
        Record::Move(MoveRec {
            kind: MoveKind::Feed,
            x: -9.5,
            y: 0.0,
            z: 2.25,
            feed: Some(1200.0),
            center: Some((0.0, 0.0)),
            ccw: false,
            plane: ArcPlane::Xy,
            abc: None,
        }),
        mv(MoveKind::Rapid, 12.0, 0.0, 2.25, None),
        mv(MoveKind::Feed, 12.0, 0.0, 5.0, Some(200.0)),
        Record::Section { begin: false },
    ];
    let g32 = post(&g32_recs, Some(HaasControl::Ngc), json!({ "feedMode": "G98" }));
    assert!(g32.program.contains("G00 G18 G21 G40 G80 G98 G172\n"), "{}", g32.program);
    assert!(g32.program.contains("G99\nG32 Z2.25 F1.5\n"), "G99 before G32:\n{}", g32.program);
    assert!(g32.program.contains("G98\nG01 X24. Z5. F200.\n"), "G98 restored after G32:\n{}", g32.program);

    // G76 under feedMode: "G98": forces G99 before G76.
    let g76_recs = vec![
        Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        Record::Tool { number: 5, name: "THREAD".into() },
        Record::Section { begin: true },
        Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 3.0],
            end: [9.08, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.16,
            lead: 1.5,
            height: 0.92,
            first_depth: 0.25,
            min_depth: 0.05,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 2,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        })),
        Record::Thread(None),
        Record::Section { begin: false },
    ];
    let g76 = post(&g76_recs, Some(HaasControl::Ngc), json!({ "feedMode": "G98", "Threading": "G76" }));
    assert!(g76.program.contains("G00 G18 G21 G40 G80 G98 G172\n"), "{}", g76.program);
    let g99_pos = g76.program.find("G99\n").expect("G99 before G76");
    let g76_pos = g76.program.find("G76 X18.16").expect("G76 block");
    assert!(g99_pos < g76_pos, "G99 must precede G76:\n{}", g76.program);
}
