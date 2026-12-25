//! Doosan / DN Solutions Puma lathe post refusal tests (#6331).
//! Pins every item listed in the "Refusals" section of #6331.
//!
//! Gate map (M4.4): covers assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{ArcPlane, CompSide, MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{ProgramId, cnc, cnc_thread::ThreadRec, engine};
use serde_json::{Value, json};

#[path = "doosan_puma_refusals_ops.rs"]
mod ops;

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

fn valid_opts() -> Value {
    json!({
        "gcodeSystem": "A",
        "machineUnits": "mm",
        "dpiMode": "0",
        "leastInputIncrement": "0.001mm",
        "tWordDigits": "4",
        "spindlePWord": "none",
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

fn simple_section() -> Vec<cnc::Record> {
    vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(1000.0),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        cnc::Record::Tool {
            number: 1,
            name: "CNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 0.0, 2.0, None),
        cnc::Record::Section { begin: false },
    ]
}

fn run_opts(records: Vec<cnc::Record>, opts: Value) -> engine::PostOutput {
    engine::run_with(PUMA_CPS, &puma_mch(), &cnc::serialize(&records), &opts).expect("post runs")
}

fn assert_refused(out: &engine::PostOutput, needle: &str) {
    assert!(
        out.warnings
            .iter()
            .any(|w| w.to_lowercase().contains(&needle.to_lowercase())),
        "expected refusal containing `{needle}`, got warnings={:?}\nprogram:\n{}",
        out.warnings,
        out.program
    );
}

#[test]
fn missing_or_invalid_machine_file_properties_are_refused() {
    for (key, bad, needle) in [
        ("gcodeSystem", "unset", "G-code system"),
        ("gcodeSystem", "B", "system B"),
        ("gcodeSystem", "C", "system C"),
        ("machineUnits", "unset", "units"),
        ("dpiMode", "unset", "DPI"),
        ("leastInputIncrement", "unset", "least input increment"),
        ("leastInputIncrement", "0.0001in", "does not match metric"),
        ("tWordDigits", "unset", "T-word digit"),
        ("spindlePWord", "unset", "spindle P-word"),
        ("extendedOffsets", "unset", "extended work offset"),
        ("g76Format", "unset", "G76 format"),
        ("g76Format", "one-block", "TAPE-F"),
    ] {
        let mut opts = valid_opts();
        opts[key] = json!(bad);
        let out = run_opts(simple_section(), opts);
        assert_refused(&out, needle);
        assert!(
            out.program.is_empty(),
            "refused open must emit no NC for {key}={bad}:\n{}",
            out.program
        );
    }
}

#[test]
fn program_number_8000_and_up_and_extended_offset_overflow_are_refused() {
    let stream = cnc::serialize(&simple_section());
    for num in [8000_u32, 9001, 10000] {
        let info = ProgramId {
            number: num,
            numbered: true,
            comment: String::new(),
            notes: Vec::new(),
        };
        let out = engine::run_program_with(PUMA_CPS, &puma_mch(), &stream, &valid_opts(), &info)
            .expect("post runs");
        assert_refused(&out, "O0001-O7999");
        assert!(out.program.is_empty(), "{}", out.program);
    }

    let mut r = simple_section();
    r[1] = cnc::Record::Param {
        name: "WorkOffset".into(),
        value: json!(55),
    }; // 6 + 48 = 54 max
    assert_refused(
        &run_opts(r, valid_opts()),
        "exceeds the machine file's offset count",
    );
}

#[test]
fn all_zero_t_word_is_refused() {
    let mut r = simple_section();
    r[2] = cnc::Record::Tool {
        number: 0,
        name: "BAD".into(),
    };
    assert_refused(&run_opts(r, valid_opts()), "T0000");
}

#[test]
fn arc_refusals_full_circle_over_180_helical_g17_g19_and_radius_mismatch() {
    let arc_case = |end: [f64; 3], center: (f64, f64), ccw: bool, plane: ArcPlane| {
        let r = vec![
            cnc::Record::Param {
                name: "SpindleSpeed".into(),
                value: json!(1000.0),
            },
            cnc::Record::Tool {
                number: 1,
                name: "CNMG".into(),
            },
            cnc::Record::Section { begin: true },
            mv(MoveKind::Rapid, 10.0, 0.0, 0.0, None),
            cnc::Record::Move(cnc::MoveRec {
                kind: MoveKind::Feed,
                x: end[0],
                y: end[1],
                z: end[2],
                feed: Some(200.0),
                center: Some(center),
                ccw,
                plane,
                abc: None,
            }),
            cnc::Record::Section { begin: false },
        ];
        run_opts(r, valid_opts())
    };
    // Full circle in XZ
    assert_refused(
        &arc_case([10.0, 0.0, 0.0], (15.0, 0.0), false, ArcPlane::Xz),
        "full-circle",
    );
    // > 180 deg in XZ (270 deg)
    assert_refused(
        &arc_case([15.0, 0.0, -5.0], (15.0, 0.0), true, ArcPlane::Xz),
        "exceeds 180",
    );
    // Helical in XZ (Y changes)
    assert_refused(
        &arc_case([15.0, 1.0, -5.0], (15.0, 0.0), false, ArcPlane::Xz),
        "Y-axis",
    );
    // G19 (YZ) arc
    assert_refused(
        &arc_case([0.0, 15.0, -5.0], (15.0, 0.0), false, ArcPlane::Yz),
        "G19",
    );
    // G17 (XY) non-thread arc
    assert_refused(
        &arc_case([0.0, 10.0, 0.0], (0.0, 0.0), true, ArcPlane::Xy),
        "G17",
    );
    // Helical XY arc
    assert_refused(
        &arc_case([0.0, 10.0, -2.0], (0.0, 0.0), true, ArcPlane::Xy),
        "helical",
    );
    // Start and end radii disagree (> 0.001 mm)
    assert_refused(
        &arc_case([15.0, 0.0, -5.05], (15.0, 0.0), false, ArcPlane::Xz),
        "radii disagree",
    );
}

#[test]
fn nose_comp_short_departure_and_contour_cycle_are_refused() {
    let r = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(1000.0),
        },
        cnc::Record::Tool {
            number: 1,
            name: "CNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 22.0, 0.0, 2.0, None),
        cnc::Record::Comp {
            side: Some(CompSide::Right),
            radius_mm: 0.8,
            wear: false,
        },
        mv(MoveKind::Feed, 20.0, 0.0, 0.0, Some(200.0)),
        cnc::Record::Comp {
            side: None,
            radius_mm: 0.0,
            wear: false,
        },
        mv(MoveKind::Feed, 20.5, 0.0, 0.0, Some(200.0)), // 0.5 mm < 2 * 0.8 = 1.6 mm
        cnc::Record::Section { begin: false },
    ];
    assert_refused(
        &run_opts(r, valid_opts()),
        "shorter than twice the nose radius",
    );

    let mut r2 = simple_section();
    r2.insert(
        3,
        cnc::Record::Param {
            name: "ContourCycle".into(),
            value: json!("G71"),
        },
    );
    assert_refused(&run_opts(r2, valid_opts()), "G71-G73");
}

#[test]
fn g76_and_multistart_g92_refuse_start_in_air_false_and_unsupported_thread_flags() {
    let make_thread = |start_in_air: bool, alternating: bool, repeat_each_depth: bool, chip_break_dips: bool| {
        cnc::Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 4.0],
            end: [9.0, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.0,
            lead: 2.0,
            height: 1.0,
            first_depth: 0.35,
            min_depth: 0.1,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 1,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating,
            repeat_each_depth,
            chip_break_dips,
            start_in_air,
            taper: 0.0,
        }))
    };
    let g92_case = |start_in_air: bool, alternating: bool, repeat_each_depth: bool, chip_break_dips: bool| {
        let r = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
            cnc::Record::Param { name: "ThreadStarts".into(), value: json!(2) },
            cnc::Record::Tool { number: 7, name: "TH".into() },
            cnc::Record::Section { begin: true },
            make_thread(start_in_air, alternating, repeat_each_depth, chip_break_dips),
            cnc::Record::Thread(None),
            cnc::Record::Section { begin: false },
        ];
        run_opts(r, valid_opts())
    };
    for (flags, needle) in [
        ((false, false, false, false), "above material"),
        ((true, true, false, false), "alternating flank infeed"),
        ((true, false, true, false), "repeat each roughing depth"),
        ((true, false, false, true), "chip-break dips"),
    ] {
        let out = g92_case(flags.0, flags.1, flags.2, flags.3);
        assert_refused(&out, needle);
        assert!(!out.program.contains("G92"), "refused G92 must emit no G92 block:\n{}", out.program);
    }

    let mut g76_opts = valid_opts();
    g76_opts["Threading"] = json!("G76");
    let g76_r = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        cnc::Record::Tool { number: 7, name: "TH".into() },
        cnc::Record::Section { begin: true },
        make_thread(false, false, false, false),
        cnc::Record::Thread(None),
        cnc::Record::Section { begin: false },
    ];
    let g76_out = run_opts(g76_r, g76_opts);
    assert_refused(&g76_out, "above material");
    assert!(!g76_out.program.contains("G76"), "refused G76 must emit no G76 block:\n{}", g76_out.program);
}
