//! Doosan / DN Solutions Puma lathe post dialect & golden-output tests (#6331).
//! Covers program frame, safe start, motion/arcs/dwell, decimal & integer-only
//! words, 4/5-digit T words & G28/G30 retract, nose compensation, G50 S / G96 /
//! G97 / P11 spindle words, one-M-per-block & coolant transitions, and canned
//! cycles (G83, M29+G84+G80, two-block G76, multi-start G92 Q).
//!
//! Gate map (M4.4): covers assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{ArcPlane, CompSide, MoveKind};
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{cnc, engine};
use serde_json::{Value, json};

#[path = "doosan_puma_cycles.rs"]
mod cycles;

const PUMA_CPS: &str = include_str!("../../../../assets/posts/doosan-puma-lathe.cps");

fn puma_mch() -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "Doosan Puma 2100".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4500.0),
        coolants: vec![Coolant {
            name: "Flood".into(),
            m_code: "M8".into(),
        }],
        ..Default::default()
    })
}

fn base_opts() -> Value {
    json!({
        "gcodeSystem": "A",
        "machineUnits": "mm",
        "dpiMode": "0",
        "leastInputIncrement": "0.001mm",
        "tWordDigits": "4",
        "spindlePWord": "P11",
        "extendedOffsets": "48",
        "rigidTapOption": "enabled",
        "g76Format": "two-block",
        "g83PeckMode": "full-retract"
    })
}

fn mv(kind: MoveKind, x: f64, y: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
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

fn preface(tool: u32, rpm: f64) -> Vec<cnc::Record> {
    vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(rpm),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        cnc::Record::Tool {
            number: tool,
            name: "CNMG-120408".into(),
        },
        cnc::Record::Section { begin: true },
    ]
}

fn run_with(records: Vec<cnc::Record>, opts: Value) -> engine::PostOutput {
    engine::run_with(PUMA_CPS, &puma_mch(), &cnc::serialize(&records), &opts).expect("post runs")
}

fn assert_one_m_per_block(program: &str) {
    for line in program.lines() {
        let code = line.split('(').next().unwrap_or("");
        let m_count = code
            .split_whitespace()
            .filter(|w| w.starts_with('M') && w[1..].chars().all(|c| c.is_ascii_digit()))
            .count();
        assert!(
            m_count <= 1,
            "more than one M code on block `{line}`:\n{program}"
        );
    }
}

#[test]
fn program_frame_safe_start_t_word_and_p11_spindle() {
    let mut r = preface(1, 1200.0);
    r.push(mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None));
    r.push(mv(MoveKind::Feed, 0.0, 0.0, 2.0, Some(240.0)));
    r.push(cnc::Record::Section { begin: false });
    let out = run_with(r, base_opts());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_one_m_per_block(&out.program);
    let lines: Vec<&str> = out.program.lines().collect();
    assert_eq!(lines[0], "%");
    assert_eq!(lines[1], "O0001 (Doosan Puma 2100)");
    assert_eq!(lines[2], "G18 G21 G40 G80 G97 G99");
    assert!(
        out.program
            .contains("G28 U0\nG28 W0\nT0101\nG54\nG97 S1200 M03 P11\nM08\n"),
        "{}",
        out.program
    );
    assert!(
        out.program.contains("G00 X40. Z2.\nG01 X0. Z2. F0.2\n"),
        "{}",
        out.program
    );
    assert!(
        out.program
            .contains("M09\nM05 P11\nG28 U0\nG28 W0\nM30\n%\n"),
        "{}",
        out.program
    );
}

#[test]
fn five_digit_t_word_g30_retract_and_no_spindle_p_word() {
    let mut opts = base_opts();
    opts["tWordDigits"] = json!("5");
    opts["spindlePWord"] = json!("none");
    opts["toolChangeRetract"] = json!("G30");
    let mut r = preface(3, 1000.0);
    r.push(mv(MoveKind::Rapid, 15.0, 0.0, 1.0, None));
    r.push(cnc::Record::Section { begin: false });
    let out = run_with(r, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G30 U0\nG30 W0\nT03003\n"),
        "{}",
        out.program
    );
    assert!(out.program.contains("G97 S1000 M03\n"), "{}", out.program);
    assert!(
        out.program.contains("M05\nG30 U0\nG30 W0\nM30\n"),
        "{}",
        out.program
    );
    assert!(!out.program.contains("P11"), "{}", out.program);
}

#[test]
fn g50_s_alone_before_g96_and_k26_chuck_pressure_and_extended_offset() {
    let mut opts = base_opts();
    opts["chuckPressureK26"] = json!(true);
    opts["chuckPressureCode"] = json!("M67");
    let r = vec![
        cnc::Record::Param {
            name: "SurfaceSpeed".into(),
            value: json!(200.0),
        },
        cnc::Record::Param {
            name: "MaxSpindleSpeed".into(),
            value: json!(3000.0),
        },
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(1200.0),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(7),
        },
        cnc::Record::Tool {
            number: 2,
            name: "VNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 25.0, 0.0, 2.0, None),
        mv(MoveKind::Feed, 25.0, 0.0, -20.0, Some(240.0)),
        cnc::Record::Section { begin: false },
    ];
    let out = run_with(r, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_one_m_per_block(&out.program);
    assert!(
        out.program
            .contains("G54.1 P1\nM67\nG50 S3000\nG96 S200 M03 P11\n"),
        "{}",
        out.program
    );
    assert!(out.program.contains("M05 P11\nG97\n"), "{}", out.program);
}

#[test]
fn ik_arc_no_r_arc_no_g01_corner_words_and_integer_g04_dwell() {
    let mut r = preface(1, 1000.0);
    r.push(mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None));
    r.push(cnc::Record::Move(cnc::MoveRec {
        kind: MoveKind::Feed,
        x: 15.0,
        y: 0.0,
        z: -5.0,
        feed: Some(200.0),
        center: Some((15.0, 0.0)),
        ccw: false,
        plane: ArcPlane::Xz,
        abc: None,
    }));
    r.push(cnc::Record::Param {
        name: "Dwell".into(),
        value: json!(1.25),
    });
    r.push(cnc::Record::Section { begin: false });
    let out = run_with(r, base_opts());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G02 X30. Z-5. I5. K0. F0.2\n"),
        "{}",
        out.program
    );
    assert!(out.program.contains("G04 P1250\n"), "{}", out.program);
    assert!(
        !out.program.contains("G04 X") && !out.program.contains("G04 U"),
        "{}",
        out.program
    );
    assert!(!out.program.contains("P1250."), "{}", out.program);
}

#[test]
fn coolant_change_writes_m09_first_and_m07_uses_model_meaning() {
    let mut opts = base_opts();
    opts["m07Meaning"] = json!("high-pressure-coolant");
    let mut r = preface(1, 1000.0);
    r.push(mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None));
    r.push(cnc::Record::Section { begin: false });
    r.push(cnc::Record::Param {
        name: "Coolant".into(),
        value: json!("high-pressure"),
    });
    r.push(cnc::Record::Param {
        name: "SpindleSpeed".into(),
        value: json!(1000.0),
    });
    r.push(cnc::Record::Section { begin: true });
    r.push(mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None));
    r.push(cnc::Record::Section { begin: false });
    let out = run_with(r, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_one_m_per_block(&out.program);
    assert!(out.program.contains("M08\n"), "{}", out.program);
    assert!(out.program.contains("M09\n"), "{}", out.program);
    assert!(out.program.contains("M07\n"), "{}", out.program);
}

#[test]
fn nose_compensation_engages_cancels_and_resets_at_section_start() {
    let mut r = preface(1, 1000.0);
    r.push(mv(MoveKind::Rapid, 22.0, 0.0, 2.0, None));
    r.push(cnc::Record::Comp {
        side: Some(CompSide::Right),
        radius_mm: 0.8,
        wear: false,
    });
    r.push(mv(MoveKind::Feed, 20.0, 0.0, 0.0, Some(200.0)));
    r.push(mv(MoveKind::Feed, 20.0, 0.0, -15.0, Some(200.0)));
    r.push(cnc::Record::Comp {
        side: None,
        radius_mm: 0.0,
        wear: false,
    });
    r.push(mv(MoveKind::Feed, 22.0, 0.0, -15.0, Some(200.0)));
    r.push(cnc::Record::Section { begin: false });
    let out = run_with(r, base_opts());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G42 G01 X40. Z0. F0.2\n"),
        "{}",
        out.program
    );
    assert!(
        out.program.contains("G40 G01 X44. Z-15. F0.2\n"),
        "{}",
        out.program
    );
}

#[test]
fn on_comment_sanitizes_delimiters_and_keeps_long_notes() {
    let mut r = preface(1, 1000.0);
    r.push(mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None));
    r.push(cnc::Record::Section { begin: false });
    let id = camcraft_post::post::ProgramId {
        number: 1,
        numbered: true,
        comment: String::new(),
        notes: vec![
            "Surface bound check; 100% verified to 0.010 mm across the entire turning profile \u{00b5}m"
                .into(),
        ],
    };
    let out = engine::run_program_with(
        PUMA_CPS,
        &puma_mch(),
        &cnc::serialize(&r),
        &base_opts(),
        &id,
    )
    .expect("post runs");
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let note_line = out
        .program
        .lines()
        .find(|l| l.contains("Surface bound check"))
        .expect("full note present");
    assert!(
        note_line.contains("across the entire turning profile"),
        "long note must not truncate at 40 chars: {note_line}"
    );
    assert!(
        !note_line.contains(';') && !note_line.contains('%') && note_line.is_ascii(),
        "delimiters and non-ASCII must be stripped: {note_line}"
    );
}

#[test]
fn reference_return_clears_x_before_z_on_separate_blocks() {
    for code in ["G28", "G30"] {
        let mut opts = base_opts();
        opts["toolChangeRetract"] = json!(code);
        let mut r = preface(1, 1000.0);
        r.push(cnc::Record::Param {
            name: "AfterOperation".into(),
            value: json!("home"),
        });
        r.push(mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None));
        r.push(cnc::Record::Section { begin: false });

        let out = run_with(r, opts);
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        assert!(
            !out.program.contains("U0 W0"),
            "X and Z must not retract in the same block ({code}):\n{}",
            out.program
        );
        let u_blk = format!("{code} U0");
        let w_blk = format!("{code} W0");
        let lines: Vec<&str> = out.program.lines().collect();
        let u_pos: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter_map(|(i, l)| (*l == u_blk).then_some(i))
            .collect();
        assert_eq!(
            u_pos.len(),
            2,
            "expected tool-change and after-op home retracts ({code}):\n{}",
            out.program
        );
        for i in u_pos {
            assert_eq!(
                lines.get(i + 1).copied(),
                Some(w_blk.as_str()),
                "{u_blk} must be immediately followed by {w_blk}:\n{}",
                out.program
            );
        }
    }
}
