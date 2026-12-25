//! Safety-floor pinning tests for CYCLE99 record completeness and centre-line
//! drilling/tapping G17/G18 plane selection (#6332).

use super::{lathe_mch, run};
use camcraft_post::cl::{Cycle, CycleKind, MoveKind, PathBuilder, ThreadCycle, ThreadHand};
use camcraft_post::geo2d::Point2;
use camcraft_post::geometry::Point3;
use camcraft_post::post::{Dump, cnc, dump};
use serde_json::json;

fn base_thread() -> ThreadCycle {
    ThreadCycle {
        start: Point3::new(11.0, 0.0, 2.0),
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
        last: 4,
    }
}

fn thread_stream_with(rec: ThreadCycle) -> String {
    let mut b = PathBuilder::new(Point3::new(12.0, 0.0, 5.0));
    b.push(MoveKind::Rapid, rec.start, None);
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
    let mut r = rec;
    r.last = tp.moves.len() - 1;
    tp.threads.push(r);
    let d = Dump {
        op_name: "Thread",
        tool_number: 4,
        tool_name: "THRD",
        rpm: 400.0,
        wcs: 1,
        ..Dump::default()
    };
    cnc::serialize(&dump(&tp, &d))
}

fn assert_cycle99_refused(rec: ThreadCycle, opts: serde_json::Value, needle: &str) {
    let mch = lathe_mch();
    let out = run(&mch, &thread_stream_with(rec), &opts);
    assert!(
        out.warnings.iter().any(|w| {
            let l = w.to_lowercase();
            l.contains(needle) && l.contains("threadingmode=g33")
        }),
        "expected refusal containing '{needle}' and 'threadingMode=g33', got: {:?}",
        out.warnings
    );
    assert!(
        !out.program.contains("CYCLE99("),
        "refused CYCLE99 must not emit a CYCLE99 block:\n{}",
        out.program
    );
}

#[test]
fn cycle99_refuses_each_unsupported_or_unsafe_record_field() {
    let opts = json!({"variant": "808d", "threadingMode": "cycle99"});

    // 1. StartInAir == false (rapid infeed above solid bar, #2878)
    let mut r = base_thread();
    r.start_in_air = false;
    assert_cycle99_refused(r, opts.clone(), "startinair");

    // 2. Alternating flank infeed
    let mut r = base_thread();
    r.alternating = true;
    assert_cycle99_refused(r, opts.clone(), "alternating");

    // 3. RepeatEachDepth
    let mut r = base_thread();
    r.repeat_each_depth = true;
    assert_cycle99_refused(r, opts.clone(), "repeateachdepth");

    // 4. ChipBreakDips
    let mut r = base_thread();
    r.chip_break_dips = true;
    assert_cycle99_refused(r, opts.clone(), "chipbreakdips");

    // 5. Taper != 0 (refused by host/CYCLE99; post does not declare taperThreading)
    let mut r = base_thread();
    r.taper = 0.0625;
    let out_taper = run(&lathe_mch(), &thread_stream_with(r), &opts);
    assert!(
        out_taper
            .warnings
            .iter()
            .any(|w| w.to_lowercase().contains("taper")),
        "expected taper refusal, got: {:?}",
        out_taper.warnings
    );
    assert!(
        !out_taper.program.contains("CYCLE99("),
        "{}",
        out_taper.program
    );

    // 6. Hand disagrees with spindle direction (right-hand toward -Z needs M3, force spindle M4)
    let mut r = base_thread();
    r.hand = ThreadHand::Right;
    let mut s_hand = thread_stream_with(r);
    s_hand = format!("PARAM SpindleDirection reverse\n{s_hand}");
    let out_hand = run(&lathe_mch(), &s_hand, &opts);
    assert!(
        out_hand.warnings.iter().any(|w| {
            let l = w.to_lowercase();
            l.contains("hand") && l.contains("threadingmode=g33")
        }),
        "expected hand refusal with threadingMode=g33, got: {:?}",
        out_hand.warnings
    );
    assert!(!out_hand.program.contains("CYCLE99("), "{}", out_hand.program);

    // 7. InfeedAngle exceeds tool flank angle (70 deg => IANG=35 > 30)
    let mut r = base_thread();
    r.infeed_angle = 70.0;
    assert_cycle99_refused(r, opts.clone(), "infeedangle");

    // 8. cycle99Iang option disagrees with record InfeedAngle
    let mut r = base_thread();
    r.infeed_angle = 58.0;
    assert_cycle99_refused(
        r,
        json!({"variant": "808d", "threadingMode": "cycle99", "cycle99Iang": 15.0}),
        "disagrees",
    );

    // 9. MinimumDepth clamps constant-area roughing ladder (CYCLE99 has no min-depth word)
    let mut r = base_thread();
    r.first_depth = 0.3;
    r.min_depth = 0.08;
    assert_cycle99_refused(r, opts.clone(), "minimumdepth");

    // 10. One-pass thread (FinishAllowance >= ThreadHeight)
    let mut r = base_thread();
    r.finish_allowance = r.height;
    assert_cycle99_refused(r, opts.clone(), "finishallowance");

    // 11. APP + ROP >= checked thread span (short 1.5 mm span with 2.0 mm lead)
    let mut r = base_thread();
    r.start = Point3::new(11.0, 0.0, 2.0);
    r.end = Point3::new(9.08, 0.0, 0.5);
    assert_cycle99_refused(r, opts.clone(), "app");
}

#[test]
fn cycle99_writes_iang_from_record_bounds_app_and_selects_vari() {
    let mch = lathe_mch();
    let opts = json!({"variant": "808d", "threadingMode": "cycle99"});

    // External flank infeed (58 deg included => IANG=29), constant area (VARI=300103).
    // roughDepth = 0.87, first_depth = 0.435 => nrc = 4, minStep = 0.116 >= 0.05.
    // start Z = 2.0, lead = 2.0 => APP = 2.0, SPL = 0.0 so physical start SPL + APP == 2.0.
    let mut ext_area = base_thread();
    ext_area.infeed_angle = 58.0;
    ext_area.first_depth = 0.435;
    ext_area.min_depth = 0.05;
    let out = run(&mch, &thread_stream_with(ext_area), &opts);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(
        out.program.contains(
            "CYCLE99(0.000,20.000,-15.000,20.000,2.000,0.000,0.920,0.050,29,0,4,1,2,300103,"
        ),
        "expected SPL=0.000, APP=2.000, IANG=29, VARI=300103:\n{}",
        out.program
    );

    // Internal constant-depth thread => VARI=300102, DM1=DM2=minor_diameter.
    let mut int_depth = base_thread();
    int_depth.start = Point3::new(8.0, 0.0, 2.0);
    int_depth.end = Point3::new(10.0, 0.0, -15.0);
    int_depth.first_depth = 0.3;
    int_depth.min_depth = 0.3;
    let out_int = run(&mch, &thread_stream_with(int_depth), &opts);
    assert!(out_int.warnings.is_empty(), "{:?}", out_int.warnings);
    assert!(
        out_int.program.contains("CYCLE99(0.000,18.160,-15.000,18.160,")
            && out_int.program.contains(",300102,"),
        "expected internal DM=18.160 and VARI=300102:\n{}",
        out_int.program
    );
}

fn hole_stream(kind: CycleKind, peck: f64) -> String {
    let mut b = PathBuilder::new(Point3::new(15.0, 0.0, 10.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), None);
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    let fm = b.moves_len();
    b.push(MoveKind::Plunge, Point3::new(0.0, 0.0, -12.0), Some(500.0));
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 2.0), None);
    b.push_cycle(Cycle {
        kind,
        xy: Point2::new(0.0, 0.0),
        r_z: 2.0,
        bottom_z: -12.0,
        entry_z: 0.0,
        peck,
        dwell: 0.0,
        first_move: fm,
        deep: None,
    });
    b.push(MoveKind::Rapid, Point3::new(0.0, 0.0, 10.0), None);
    let d = Dump {
        op_name: "CentreOp",
        tool_number: 2,
        tool_name: "DRILL",
        rpm: 500.0,
        clearance_z: 10.0,
        retract_z: 10.0,
        top_z: 0.0,
        wcs: 1,
        ..Dump::default()
    };
    cnc::serialize(&dump(&b.finish(), &d))
}

fn assert_g17_brackets_all_z_moves(program: &str, label: &str) {
    let lines: Vec<&str> = program
        .lines()
        .filter(|l| !l.trim_start().starts_with(';'))
        .collect();
    let is_motion_z = |l: &&str| {
        !l.contains("G75")
            && (l.contains(" G0 ") || l.contains(" G1 "))
            && l.split_whitespace().any(|w| w.starts_with('Z'))
    };
    let first_z = lines
        .iter()
        .position(is_motion_z)
        .unwrap_or_else(|| panic!("{label}: no Z motion in:\n{program}"));
    let last_z = lines
        .iter()
        .rposition(is_motion_z)
        .unwrap_or_else(|| panic!("{label}: no Z motion in:\n{program}"));
    let g17 = lines
        .iter()
        .position(|l| l.split_whitespace().any(|w| w == "G17"))
        .unwrap_or_else(|| panic!("{label}: missing G17 in:\n{program}"));
    let g18_after = lines[last_z + 1..]
        .iter()
        .position(|l| l.split_whitespace().any(|w| w == "G18"));
    assert!(
        g17 < first_z,
        "{label}: G17 (line {g17}) must precede first Z move (line {first_z}):\n{program}"
    );
    assert!(
        g18_after.is_some(),
        "{label}: G18 must follow last Z retract (line {last_z}):\n{program}"
    );
}

#[test]
fn centre_line_drill_and_tap_select_g17_before_first_z_move_and_g18_after_retract() {
    let mch = lathe_mch();
    let cases = [
        ("801t drill", CycleKind::Drill, 0.0, json!({"variant": "801t"})),
        ("801t tap", CycleKind::Tap, 0.0, json!({"variant": "801t"})),
        (
            "808d useCycles=false drill",
            CycleKind::Drill,
            0.0,
            json!({"variant": "808d", "useCycles": false}),
        ),
        (
            "808d useCycles=false tap",
            CycleKind::Tap,
            0.0,
            json!({"variant": "808d", "useCycles": false}),
        ),
        ("808d CYCLE81", CycleKind::Drill, 0.0, json!({"variant": "808d"})),
        ("808d CYCLE83", CycleKind::Peck, 3.0, json!({"variant": "808d"})),
        ("808d CYCLE84", CycleKind::Tap, 0.0, json!({"variant": "808d"})),
        (
            "808d CYCLE840",
            CycleKind::FloatingTap,
            0.0,
            json!({"variant": "808d"}),
        ),
        ("808d CYCLE85", CycleKind::Ream, 0.0, json!({"variant": "808d"})),
    ];
    for (label, kind, peck, opts) in cases {
        let out = run(&mch, &hole_stream(kind, peck), &opts);
        assert!(out.warnings.is_empty(), "{label}: {:?}", out.warnings);
        assert_g17_brackets_all_z_moves(&out.program, label);
    }
}
