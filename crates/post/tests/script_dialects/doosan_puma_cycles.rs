//! Doosan / DN Solutions Puma lathe canned-cycle & threading dialect tests (#6331).
//! Split from `doosan_puma_post.rs` to keep every file under 400 lines.

use super::{assert_one_m_per_block, base_opts, mv, preface, run_with};
use camcraft_post::cl::{CycleKind, MoveKind, ThreadHand};
use camcraft_post::post::{cnc, cnc_thread::ThreadRec};
use serde_json::json;

#[test]
fn canned_cycles_g83_plain_peck_and_m29_g84_rigid_tap() {
    // Plain G83 (no Q), peck G83 (integer Q), and M29 + G84 in G98 + G80.
    let mut r = preface(4, 800.0);
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Drill,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -15.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 1,
        feed: Some(120.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.push(cnc::Record::Param {
        name: "SpindleSpeed".into(),
        value: json!(800.0),
    });
    r.push(cnc::Record::Tool {
        number: 5,
        name: "DRILL-8".into(),
    });
    r.push(cnc::Record::Section { begin: true });
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Peck,
        x: 0.0,
        y: 0.0,
        r_z: 2.0,
        bottom_z: -25.0,
        entry_z: 0.0,
        peck: 3.0,
        dwell: 0.25,
        first_move: 3,
        feed: Some(120.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    r.push(cnc::Record::Param {
        name: "SpindleSpeed".into(),
        value: json!(500.0),
    });
    r.push(cnc::Record::Tool {
        number: 6,
        name: "TAP-M10x1.5".into(),
    });
    r.push(cnc::Record::Section { begin: true });
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Cycle(cnc::CycleRec {
        kind: CycleKind::Tap,
        x: 0.0,
        y: 0.0,
        r_z: 3.0,
        bottom_z: -15.0,
        entry_z: 0.0,
        peck: 0.0,
        dwell: 0.0,
        first_move: 5,
        feed: Some(750.0),
    }));
    r.push(mv(MoveKind::Rapid, 0.0, 0.0, 10.0, None));
    r.push(cnc::Record::Section { begin: false });

    let out = run_with(r, base_opts());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_one_m_per_block(&out.program);
    assert!(
        out.program.contains("G83 Z-15. R-8. F0.15\nG80\n"),
        "{}",
        out.program
    );
    assert!(
        out.program
            .contains("G83 Z-25. R-8. Q3000 P250 F0.15\nG80\n"),
        "{}",
        out.program
    );
    assert!(
        out.program
            .contains("G98\nM29 S500\nG84 Z-15. R-7. F750.\nG80\nG99\n"),
        "{}",
        out.program
    );
}

#[test]
fn two_block_g76_with_integer_words_forces_g99_and_restores_g98() {
    let mut opts = base_opts();
    opts["Threading"] = json!("G76");
    opts["feedMode"] = json!("G98");
    let mut r = preface(7, 800.0);
    r.push(cnc::Record::Thread(Some(ThreadRec {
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
        pull_out: 2.0,
        hand: ThreadHand::Right,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        start_in_air: true,
        taper: 0.0,
    })));
    r.push(cnc::Record::Thread(None));
    r.push(mv(MoveKind::Feed, 12.0, 0.0, 4.0, Some(200.0)));
    r.push(cnc::Record::Section { begin: false });

    let out = run_with(r, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains(
            "G99\nG00 X22. Z4.\nG76 P021060 Q100 R50\nG76 X18. Z-20. P1000 Q350 F2.\nG98\n"
        ),
        "{}",
        out.program
    );
    assert!(
        out.program.contains("G01 X24. Z4. F200.\n"),
        "{}",
        out.program
    );
}

#[test]
fn multi_start_thread_writes_g92_with_integer_q_angles_and_inch_units() {
    let mut opts = base_opts();
    opts["Units"] = json!("inch");
    opts["machineUnits"] = json!("inch");
    opts["leastInputIncrement"] = json!("0.0001in");
    let r = vec![
        cnc::Record::Param {
            name: "SpindleSpeed".into(),
            value: json!(600.0),
        },
        cnc::Record::Param {
            name: "WorkOffset".into(),
            value: json!(1),
        },
        cnc::Record::Param {
            name: "ThreadStarts".into(),
            value: json!(2),
        },
        cnc::Record::Tool {
            number: 7,
            name: "THREAD-60".into(),
        },
        cnc::Record::Section { begin: true },
        cnc::Record::Thread(Some(ThreadRec {
            start: [13.97, 0.0, 5.08],
            end: [11.43, 0.0, -25.4],
            major_diameter: 25.4,
            minor_diameter: 22.86,
            lead: 2.54,
            height: 1.27,
            first_depth: 0.635,
            min_depth: 0.254,
            finish_allowance: 0.127,
            infeed_angle: 60.0,
            spring_passes: 0,
            pull_out: 0.0,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        })),
        cnc::Record::Thread(None),
        cnc::Record::Section { begin: false },
    ];
    let out = run_with(r, opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains("G18 G20 G40 G80 G97 G99\n"),
        "{}",
        out.program
    );
    assert!(
        out.program.contains("G92 X") && out.program.contains("F0.1 Q0\n"),
        "{}",
        out.program
    );
    assert!(out.program.contains("F0.1 Q180000\n"), "{}", out.program);
}

#[test]
fn thread_diameter_rounding_boundary_accepts_stream_rounding_and_refuses_mismatch() {
    let make_thread = |start_x: f64, end_x: f64, major: f64, minor: f64, pull_out: f64| {
        cnc::Record::Thread(Some(ThreadRec {
            start: [start_x, 0.0, 4.0],
            end: [end_x, 0.0, -20.0],
            major_diameter: major,
            minor_diameter: minor,
            lead: 2.0,
            height: 1.0,
            first_depth: 0.35,
            min_depth: 0.1,
            finish_allowance: 0.05,
            infeed_angle: 60.0,
            spring_passes: 1,
            pull_out,
            hand: ThreadHand::Right,
            alternating: false,
            repeat_each_depth: false,
            chip_break_dips: false,
            start_in_air: true,
            taper: 0.0,
        }))
    };

    // Odd-micron diameters (20.003 / 18.003) round end radius and diameter separately
    // to 0.001 mm: 9.0015 -> 9.002 (2 * 9.002 - 18.003 = 0.0010000000000012221 > 2 * EPS),
    // and 10.0015 -> 10.002 (2 * 10.002 - 20.003 > 2 * EPS), both <= 3 * EPS. All three forms post.
    let mut g76_opts = base_opts();
    g76_opts["Threading"] = json!("G76");
    let mut g76_od = preface(7, 800.0);
    g76_od.push(make_thread(11.0, 9.0015, 20.003, 18.003, 2.0));
    g76_od.push(cnc::Record::Thread(None));
    g76_od.push(cnc::Record::Section { begin: false });
    let out_g76 = run_with(g76_od, g76_opts.clone());
    assert!(out_g76.warnings.is_empty(), "{:?}", out_g76.warnings);
    assert!(out_g76.program.contains("G76 X18.004 Z-20."), "{}", out_g76.program);

    let g92_stream = |start_x: f64, end_x: f64, major: f64, minor: f64| {
        let mut r = vec![cnc::Record::Param {
            name: "ThreadStarts".into(),
            value: json!(2),
        }];
        r.extend(preface(7, 800.0));
        r.push(make_thread(start_x, end_x, major, minor, 0.0));
        r.push(cnc::Record::Thread(None));
        r.push(cnc::Record::Section { begin: false });
        r
    };

    let out_g92_od = run_with(g92_stream(11.0, 9.0015, 20.003, 18.003), base_opts());
    assert!(out_g92_od.warnings.is_empty(), "{:?}", out_g92_od.warnings);
    assert!(
        out_g92_od.program.contains("G92 X") && out_g92_od.program.contains("Q180000\n"),
        "{}",
        out_g92_od.program
    );

    let out_g92_id = run_with(g92_stream(8.0, 10.0015, 20.003, 18.003), base_opts());
    assert!(out_g92_id.warnings.is_empty(), "{:?}", out_g92_id.warnings);
    assert!(
        out_g92_id.program.contains("G92 X") && out_g92_id.program.contains("Q180000\n"),
        "{}",
        out_g92_id.program
    );

    // Genuine 0.002 mm mismatch (> 3 * EPS) stays refused by name in all three forms.
    let mut bad_g76 = preface(7, 800.0);
    bad_g76.push(make_thread(11.0, 9.001, 20.0, 18.0, 2.0));
    bad_g76.push(cnc::Record::Thread(None));
    bad_g76.push(cnc::Record::Section { begin: false });
    let out_bad_g76 = run_with(bad_g76, g76_opts);
    assert!(
        out_bad_g76.warnings.iter().any(|w| w.contains("minor diameter")),
        "{:?}",
        out_bad_g76.warnings
    );
    assert!(!out_bad_g76.program.contains("G76"), "{}", out_bad_g76.program);

    let out_bad_g92_od = run_with(g92_stream(11.0, 9.001, 20.0, 18.0), base_opts());
    assert!(
        out_bad_g92_od.warnings.iter().any(|w| w.contains("minor diameter")),
        "{:?}",
        out_bad_g92_od.warnings
    );
    assert!(!out_bad_g92_od.program.contains("G92"), "{}", out_bad_g92_od.program);

    let out_bad_g92_id = run_with(g92_stream(8.0, 10.001, 20.0, 18.0), base_opts());
    assert!(
        out_bad_g92_id.warnings.iter().any(|w| w.contains("major diameter")),
        "{:?}",
        out_bad_g92_id.warnings
    );
    assert!(!out_bad_g92_id.program.contains("G92"), "{}", out_bad_g92_id.program);
}
