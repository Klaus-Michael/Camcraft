//! Doosan / DN Solutions Puma lathe operation & out-of-scope refusal tests (#6331).
//! Split from `doosan_puma_refusals.rs` to keep every file under 400 lines.

use super::{PUMA_CPS, assert_refused, mv, puma_mch, run_opts, simple_section, valid_opts};
use camcraft_post::cl::{CycleKind, MoveKind, ThreadHand};
use camcraft_post::post::{cnc, cnc_thread::ThreadRec, engine};
use serde_json::json;

#[test]
fn threading_and_cycle_refusals_css_fx_s_multistart_peck_and_tap() {
    let thread_rec = |lead: f64| {
        cnc::Record::Thread(Some(ThreadRec {
            start: [11.0, 0.0, 4.0],
            end: [9.0, 0.0, -20.0],
            major_diameter: 20.0,
            minor_diameter: 18.0,
            lead,
            height: 1.0,
            first_depth: 0.35,
            min_depth: 0.1,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 1,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        }))
    };
    // Threading in G96
    let r = vec![
        cnc::Record::Param {
            name: "SurfaceSpeed".into(),
            value: json!(150.0),
        },
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(800.0),
        },
        cnc::Record::Tool {
            number: 7,
            name: "TH".into(),
        },
        cnc::Record::Section { begin: true },
        thread_rec(2.0),
        cnc::Record::Thread(None),
        cnc::Record::Section { begin: false },
    ];
    let mut opts = valid_opts();
    opts["Threading"] = json!("G76");
    assert_refused(&run_opts(r, opts.clone()), "threading in G96");

    // Thread with F * S > 4800 (lead 3.0 * 2000 rpm = 6000)
    let r = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(2000.0),
        },
        cnc::Record::Tool {
            number: 7,
            name: "TH".into(),
        },
        cnc::Record::Section { begin: true },
        thread_rec(3.0),
        cnc::Record::Thread(None),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(r, opts.clone()), "4800");

    // Multi-start G76
    let r = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(800.0),
        },
        cnc::Record::Param {
            name: "ThreadStarts".into(),
            value: json!(2),
        },
        cnc::Record::Tool {
            number: 7,
            name: "TH".into(),
        },
        cnc::Record::Section { begin: true },
        thread_rec(2.0),
        cnc::Record::Thread(None),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(r, opts), "multi-start G76");

    // Peck drill with zero peck
    let r = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(800.0),
        },
        cnc::Record::Tool {
            number: 5,
            name: "DR".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Peck,
            x: 0.0,
            y: 0.0,
            r_z: 2.0,
            bottom_z: -15.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 0.0,
            first_move: 1,
            feed: Some(100.0),
        }),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(r, valid_opts()), "zero or negative peck");

    // Sub-increment peck (0.001 mm = 0.000039 in rounds to Q0 under 0.0001in) and DEEP under high-speed RTR
    let mut inch_opts = valid_opts();
    inch_opts["Units"] = json!("inch");
    inch_opts["machineUnits"] = json!("inch");
    inch_opts["leastInputIncrement"] = json!("0.0001in");
    let peck_q0 = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(800.0),
        },
        cnc::Record::Tool {
            number: 5,
            name: "DR".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Peck,
            x: 0.0,
            y: 0.0,
            r_z: 2.0,
            bottom_z: -15.0,
            entry_z: 0.0,
            peck: 0.001,
            dwell: 0.0,
            first_move: 1,
            feed: Some(100.0),
        }),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(peck_q0, inch_opts), "Q0");

    let mut hs_opts = valid_opts();
    hs_opts["g83PeckMode"] = json!("high-speed");
    let deep_hs = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(800.0),
        },
        cnc::Record::Tool {
            number: 5,
            name: "DR".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Deep,
            x: 0.0,
            y: 0.0,
            r_z: 2.0,
            bottom_z: -15.0,
            entry_z: 0.0,
            peck: 2.0,
            dwell: 0.0,
            first_move: 1,
            feed: Some(100.0),
        }),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(deep_hs, hs_opts), "high-speed");

    // Tap without rigid tap option, left-hand tap, rigid tap in G96
    let tap_stream = |css: bool, left: bool| {
        let mut v = vec![
            cnc::Record::Param {
                name: "SpindleSpeed".into(),
                value: json!(500.0),
            },
            cnc::Record::Tool {
                number: 6,
                name: "TAP".into(),
            },
        ];
        if css {
            v.insert(
                0,
                cnc::Record::Param {
                    name: "SurfaceSpeed".into(),
                    value: json!(100.0),
                },
            );
        }
        if left {
            v.insert(
                0,
                cnc::Record::Param {
                    name: "SpindleDirection".into(),
                    value: json!("reverse"),
                },
            );
        }
        v.push(cnc::Record::Section { begin: true });
        v.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
        v.push(cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Tap,
            x: 0.0,
            y: 0.0,
            r_z: 3.0,
            bottom_z: -15.0,
            entry_z: 0.0,
            peck: 0.0,
            dwell: 0.0,
            first_move: 1,
            feed: Some(750.0),
        }));
        v.push(cnc::Record::Section { begin: false });
        v
    };
    let mut no_rt = valid_opts();
    no_rt["rigidTapOption"] = json!("unset");
    assert_refused(
        &run_opts(tap_stream(false, false), no_rt),
        "rigid tap option",
    );
    assert_refused(
        &run_opts(tap_stream(false, true), valid_opts()),
        "left-hand tapping",
    );
    assert_refused(&run_opts(tap_stream(true, false), valid_opts()), "G96");
}

#[test]
fn out_of_scope_features_and_unlisted_optional_mcodes_are_refused() {
    // Multi-spindle machine
    let mut mch = puma_mch();
    mch["kinematics"]["static"]["head"]["spindleCount"] = json!(2);
    let out = engine::run_with(
        PUMA_CPS,
        &mch,
        &cnc::serialize(&simple_section()),
        &valid_opts(),
    )
    .expect("runs");
    assert_refused(&out, "multi-spindle");

    // Parameter-driven out-of-scope refusals
    for (param, val, needle) in [
        ("MultiPath", json!(true), "multi-path"),
        ("WaitingMCode", json!("M900"), "multi-path"),
        ("BalanceCut", json!(true), "multi-path"),
        ("SubSpindle", json!(true), "sub-spindle"),
        ("PartTransfer", json!(true), "sub-spindle"),
        ("TorqueSkip", json!(true), "sub-spindle"),
        ("CutOffConfirm", json!(true), "G350"),
        ("PolarInterpolation", json!(true), "G12.1"),
        ("PolygonTurning", json!(true), "polygon"),
        ("VariableLead", json!(true), "G34"),
        ("CircularThread", json!(true), "G35"),
        ("EzGuide", json!("G1100"), "eZ Guide i"),
        ("Coolant", json!("through-tool"), "through-tool"),
        ("BarFeeder", json!("M50"), "BarFeeder"),
        ("SteadyRest", json!("M36"), "SteadyRest"),
        ("Tailstock", json!("M78"), "Tailstock"),
        ("PartsCatcher", json!("M10"), "PartsCatcher"),
    ] {
        let mut r = simple_section();
        r.insert(
            2,
            cnc::Record::Param {
                name: param.into(),
                value: val,
            },
        );
        assert_refused(&run_opts(r, valid_opts()), needle);
    }

    // Posed A/B/C move & off-meridian Y-axis move
    let mut r = simple_section();
    r.insert(
        4,
        cnc::Record::Move(cnc::MoveRec {
            kind: MoveKind::Rapid,
            x: 20.0,
            y: 0.0,
            z: 2.0,
            feed: None,
            center: None,
            ccw: false,
            plane: Default::default(),
            abc: Some([0.0, 0.0, 45.0]),
        }),
    );
    assert_refused(&run_opts(r, valid_opts()), "A/B/C");

    let mut r2 = simple_section();
    r2.insert(4, mv(MoveKind::Feed, 10.0, 5.0, 0.0, Some(200.0)));
    assert_refused(&run_opts(r2, valid_opts()), "Y-axis");

    // Part loading without M50/M51 in optionalMCodes
    let mut r3 = simple_section();
    r3.insert(
        4,
        cnc::Record::Part {
            loading: true,
            advance: 25.0,
        },
    );
    assert_refused(&run_opts(r3, valid_opts()), "bar feeder");

    // M07 meaning mismatch (high-pressure ask on bed-shower profile)
    let mut m07_opts = valid_opts();
    m07_opts["m07Meaning"] = json!("bed-shower");
    let mut r4 = simple_section();
    r4.insert(
        2,
        cnc::Record::Param {
            name: "Coolant".into(),
            value: json!("high-pressure"),
        },
    );
    assert_refused(&run_opts(r4, m07_opts), "m07Meaning=high-pressure-coolant");

    // B3: real Record::Transfer and Record::Part { loading: false }
    let mut r5 = simple_section();
    r5.insert(4, cnc::Record::Transfer { from: 1, to: 2 });
    assert_refused(&run_opts(r5, valid_opts()), "sub-spindle part transfer");

    let mut r6 = simple_section();
    r6.insert(
        4,
        cnc::Record::Part {
            loading: false,
            advance: 0.0,
        },
    );
    assert_refused(&run_opts(r6, valid_opts()), "parts catcher unload");

    // B2: cutting with spindle stopped under G98, and in a second section after M05
    let mut g98_opts = valid_opts();
    g98_opts["feedMode"] = json!("G98");
    let stopped_g98 = vec![
        cnc::Record::Tool {
            number: 1,
            name: "CNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Feed, 10.0, 0.0, -5.0, Some(200.0)),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(&run_opts(stopped_g98, g98_opts), "spindle stopped");

    let mut after_m05 = simple_section();
    after_m05.push(cnc::Record::Section { begin: true });
    after_m05.push(mv(MoveKind::Feed, 10.0, 0.0, -5.0, Some(200.0)));
    after_m05.push(cnc::Record::Section { begin: false });
    assert_refused(&run_opts(after_m05, valid_opts()), "spindle stopped");

    // Stopped spindle with an X+Y feed move is refused as off-meridian milling first.
    let stopped_xy = vec![
        cnc::Record::Tool {
            number: 1,
            name: "CNMG".into(),
        },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Feed, 10.0, 5.0, -5.0, Some(200.0)),
        cnc::Record::Section { begin: false },
    ];
    assert_refused(
        &run_opts(stopped_xy, valid_opts()),
        "off the spindle axis meridian",
    );
}
