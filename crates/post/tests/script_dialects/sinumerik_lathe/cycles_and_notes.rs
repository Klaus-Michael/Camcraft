//! Cycle output (metric & G700 inch pitch) and wrapped long program notes (#6332).

use super::{lathe_mch, run, run_id, simple_turn};
use camcraft_post::cl::{Cycle, CycleKind, MoveKind, PathBuilder, ThreadCycle, ThreadHand};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, ProgramId, cnc, dump};
use serde_json::json;

fn single_hole(kind: CycleKind, peck: f64, dwell: f64, feed: f64, rpm: f64) -> String {
    let mut b = PathBuilder::new(Point3::new(15.0, 0.0, 10.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -12.0), Some(feed));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    b.push_cycle(Cycle {
        kind,
        xy: Point2::new(0.0, 0.0),
        r_z: 2.0,
        bottom_z: -12.0,
        entry_z: 0.0,
        peck,
        dwell,
        first_move: fm,
        deep: None,
    });
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), None);
    let d = Dump {
        op_name: "Cyc",
        tool_number: 2,
        tool_name: "DRILL",
        rpm,
        clearance_z: 10.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        ..Dump::default()
    };
    cnc::serialize(&dump(&b.finish(), &d))
}

#[test]
fn cycles_on_808d_and_g33_threading_with_g94_restoration() {
    let mch = lathe_mch();
    let cycle_cases: &[(CycleKind, f64, f64, &str)] = &[
        (
            CycleKind::Drill,
            0.0,
            0.0,
            "CYCLE81(10.000,2.000,0.000,-12.000)",
        ),
        (
            CycleKind::Spot,
            0.0,
            0.5,
            "CYCLE82(10.000,2.000,0.000,-12.000,,0.5)",
        ),
        (
            CycleKind::Peck,
            3.0,
            0.0,
            "CYCLE83(10.000,2.000,0.000,-12.000,,-1.000,,0,0,0,1,0,3,,0,0,0)",
        ),
        (
            CycleKind::Tap,
            0.0,
            0.0,
            "CYCLE84(10.000,2.000,0.000,-12.000,,0,3,,1.5,0,500,0,3,0,0,0,0,0)",
        ),
        (
            CycleKind::FloatingTap,
            0.0,
            0.0,
            "CYCLE840(10.000,2.000,0.000,-12.000,,0,0,3,0,,1.5,3)",
        ),
    ];
    for (kind, peck, dwell, expect) in cycle_cases {
        let out = run(
            &mch,
            &single_hole(*kind, *peck, *dwell, 750.0, 500.0),
            &json!({"variant": "808d"}),
        );
        assert!(out.warnings.is_empty(), "{kind:?}: {:?}", out.warnings);
        assert!(
            out.program.contains(expect),
            "{kind:?}: expected {expect} in:\n{}",
            out.program
        );
    }

    // CYCLE99 on 808D + G33 with G94 configured (verifies switch to G95 and restore to G94).
    let mut b = PathBuilder::new(Point3::new(12.0, 0.0, 5.0));
    let start = Point3::new(11.0, 0.0, 2.0);
    b.push(MoveKind::Rapid, start, None);
    b.push(MoveKind::Feed, Point3::new(9.5, 0.0, 2.0), Some(600.0));
    b.push_arc(
        MoveKind::Feed,
        Point3::new(-9.5, 0.0, 1.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push_arc(
        MoveKind::Feed,
        Point3::new(9.5, 0.0, 0.0),
        Some(600.0),
        Point2::new(0.0, 0.0),
        false,
    );
    b.push(MoveKind::Feed, Point3::new(11.0, 0.0, 0.0), Some(600.0));
    let mut tp = b.finish();
    let last = tp.moves.len() - 1;
    tp.threads.push(ThreadCycle {
        start,
        end: Point3::new(9.08, 0.0, -15.0),
        major_diameter: 20.0,
        minor_diameter: 18.16,
        lead: 2.0,
        height: 0.92,
        first_depth: 0.3,
        min_depth: 0.3,
        finish_allowance: 0.05,
        infeed_angle: 0.0,
        spring_passes: 1,
        pull_out: 0.0,
        taper: 0.0,
        hand: ThreadHand::Right,
        alternating: false,
        repeat_each_depth: false,
        chip_break_dips: false,
        start_in_air: true,
        first: 0,
        last,
    });
    let d = Dump {
        op_name: "Thread",
        tool_number: 4,
        tool_name: "THRD",
        rpm: 400.0,
        wcs: 1,
        ..Dump::default()
    };
    let stream = cnc::serialize(&dump(&tp, &d));

    let out99 = run(
        &mch,
        &stream,
        &json!({"variant": "808d", "threadingMode": "cycle99"}),
    );
    assert!(out99.warnings.is_empty(), "{:?}", out99.warnings);
    assert!(
        out99.program.contains("CYCLE99(")
            && out99
                .program
                .contains(",300101,1,0,0,0,0,0,0,0,0,1,0,0,0,0)"),
        "{}",
        out99.program
    );

    let out33 = run(
        &mch,
        &stream,
        &json!({"variant": "801t", "feedMode": "g94"}),
    );
    assert!(out33.warnings.is_empty(), "{:?}", out33.warnings);
    assert!(out33.program.contains("G94"), "{}", out33.program);
    assert!(out33.program.contains("G95\n"), "{}", out33.program);
    assert!(
        out33.program.contains("G33 Z0.000 K2.000\n"),
        "{}",
        out33.program
    );
    let g33_pos = out33.program.find("G33 Z0.000 K2.000").unwrap();
    assert!(
        out33.program[g33_pos..].contains("G94\n") && out33.program[g33_pos..].contains("F600.000"),
        "{}",
        out33.program
    );
}

#[test]
fn inch_g700_tapping_refuses_cycle84_and_cycle840_pit_and_allows_plain_moves() {
    let mch = lathe_mch();
    // 16 TPI = 1.5875 mm/rev at 400 rpm => 635.0 mm/min => 0.0625 in/rev under G700.
    // The 808D sheet (808T p. 175, p. 177) states PIT in mm without confirming G700
    // scaling, so inch CYCLE84 and inch CYCLE840 (ENC=0) are refused by name.
    let tap = run(
        &mch,
        &single_hole(CycleKind::Tap, 0.0, 0.0, 635.0, 400.0),
        &json!({"variant": "808d", "Units": "inch"}),
    );
    assert!(
        tap.warnings
            .iter()
            .any(|w| w.contains("CYCLE84") && w.contains("G700") && w.contains("useCycles=false")),
        "expected inch CYCLE84 refusal, got: {:?}",
        tap.warnings
    );
    assert!(!tap.program.contains("CYCLE84("), "{}", tap.program);

    let ftap = run(
        &mch,
        &single_hole(CycleKind::FloatingTap, 0.0, 0.0, 635.0, 400.0),
        &json!({"variant": "808d", "Units": "inch"}),
    );
    assert!(
        ftap.warnings
            .iter()
            .any(|w| w.contains("CYCLE840") && w.contains("G700") && w.contains("useCycles=false")),
        "expected inch CYCLE840 refusal, got: {:?}",
        ftap.warnings
    );
    assert!(!ftap.program.contains("CYCLE840("), "{}", ftap.program);

    // Way out: useCycles=false posts plain G1 moves under G700 G95 with 0.0625 in/rev,
    // spindle reversal (M4), synchronized withdrawal (G1 to RFP), and M3 restore.
    for kind in [CycleKind::Tap, CycleKind::FloatingTap] {
        let plain = run(
            &mch,
            &single_hole(kind, 0.0, 0.0, 635.0, 400.0),
            &json!({"variant": "808d", "Units": "inch", "useCycles": false}),
        );
        assert!(plain.warnings.is_empty(), "{kind:?}: {:?}", plain.warnings);
        assert!(plain.program.contains("G700"), "{kind:?}:\n{}", plain.program);
        assert!(
            plain.program.contains("G1 Z-0.4724 F0.0625\n")
                && plain.program.contains("M4\n")
                && plain.program.contains("G1 Z0.0787 F0.0625\n")
                && plain.program.contains("M3\n"),
            "{kind:?}: expected synchronized feed-in, M4 reversal, feed-out, and M3 restore:\n{}",
            plain.program
        );
    }
}

#[test]
fn long_program_note_wraps_without_truncation_on_both_variants() {
    let mch = lathe_mch();
    let long_note = "VERIFY CHUCK CLAMPING PRESSURE AND TAILSTOCK CENTER ENGAGEMENT BEFORE RUNNING THIS PROGRAM AT FULL SPINDLE SPEED ON THE SHOP FLOOR TAIL_MARKER_99";
    assert!(long_note.len() > 130);
    let id = ProgramId {
        notes: vec![long_note.into()],
        ..Default::default()
    };
    for variant in ["808d", "801t"] {
        let out = run_id(
            &mch,
            &simple_turn(vec![]),
            &json!({"variant": variant}),
            &id,
        );
        assert!(out.warnings.is_empty(), "{variant}: {:?}", out.warnings);
        for line in out.program.lines() {
            assert!(
                line.len() < 127,
                "{variant}: line exceeds 126 chars + LF: {line}"
            );
        }
        assert!(
            out.program.contains("TAIL_MARKER_99"),
            "{variant}: long note was truncated:\n{}",
            out.program
        );
    }
}

#[test]
fn g75_after_css_without_spindle_speed_refuses_instead_of_inventing_s100() {
    let mch = lathe_mch();
    let probe = format!(
        "{}\nfunction onOpen() {{ variant = \"808d\"; cssOn = true; sRpm = 0; emitG75ToolChangeMove(); }}\nfunction onClose() {{}}\n",
        super::cps()
    );
    let out = camcraft_post::post::engine::run(&probe, &mch, "").expect("runs");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("G97 needs a stated spindle speed before the tool change")),
        "{:?}",
        out.warnings
    );
    assert!(!out.program.contains("S100"), "{}", out.program);
}
