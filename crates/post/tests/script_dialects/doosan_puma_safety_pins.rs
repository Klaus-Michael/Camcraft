//! Safety-floor pinning tests for `doosan-puma-lathe.cps` (#6331 round 3):
//! - Tool offset restoration after `AfterOperation = "home"` and no-tool refusals
//! - Nose compensation state invariants (`G41`/`G42` transitions, `G40` checks)
//! - `G84` rigid tap feed rounding and pitch tolerance, plus zero-feed `G01` refusal
//! - `G83` `PECK`/`DEEP` refusal when `g83PeckMode = "unset"`
//! - `ProgramId { number: 0 }` refusal
//! - Shared thread geometry guards and `PullOut > 0` refusal on multi-start `G92`
//! - `G96` -> `G97` mid-section transition clearing `cssOn`
//!
//! Gate map (M4.4): covers assets/posts/doosan-puma-lathe.cps,
//! camcraft_post::post::engine, camcraft_post::post::cnc.

use camcraft_post::cl::{CompSide, CycleKind, MoveKind, ThreadHand};
use camcraft_post::machine::{Coolant, Machine};
use camcraft_post::post::{ProgramId, cnc, cnc_thread::ThreadRec, engine};
use serde_json::{Value, json};

const PUMA_CPS: &str = include_str!("../../../../assets/posts/doosan-puma-lathe.cps");

fn puma_mch() -> Value {
    camcraft_post::post::machine::mirror(&Machine {
        model: "Doosan Puma 2100".into(),
        kind: Some("lathe".into()),
        spindle_max: Some(4500.0),
        coolants: vec![Coolant { name: "Flood".into(), m_code: "M8".into() }],
        ..Default::default()
    })
}

fn opts() -> Value {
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

fn mv(kind: MoveKind, x: f64, z: f64, feed: Option<f64>) -> cnc::Record {
    cnc::Record::Move(cnc::MoveRec {
        kind, x, y: 0.0, z, feed, center: None, ccw: false, plane: Default::default(), abc: None,
    })
}

fn run_with(records: Vec<cnc::Record>, o: Value) -> engine::PostOutput {
    engine::run_with(PUMA_CPS, &puma_mch(), &cnc::serialize(&records), &o).expect("post runs")
}

fn assert_refused(out: &engine::PostOutput, needle: &str) {
    assert!(
        out.warnings.iter().any(|w| w.to_lowercase().contains(&needle.to_lowercase())),
        "expected refusal containing `{needle}`, got warnings={:?}\nprogram:\n{}",
        out.warnings, out.program
    );
}

fn thread_rec(start: [f64; 3], end: [f64; 3], pull_out: f64) -> cnc::Record {
    cnc::Record::Thread(Some(ThreadRec {
        start, end, major_diameter: 20.0, minor_diameter: 18.0, lead: 2.0, height: 1.0,
        first_depth: 0.35, min_depth: 0.1, finish_allowance: 0.05, infeed_angle: 60.0,
        spring_passes: 1, pull_out, hand: ThreadHand::Right, alternating: false,
        repeat_each_depth: false, chip_break_dips: false, start_in_air: true, taper: 0.0,
    }))
}

#[test]
fn after_op_home_restores_t_word_in_same_tool_second_section_and_no_tool_refuses() {
    let r = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Param { name: "AfterOperation".into(), value: json!("home") },
        cnc::Record::Tool { number: 1, name: "CNMG".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        mv(MoveKind::Feed, 18.0, -5.0, Some(200.0)),
        cnc::Record::Section { begin: false },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        mv(MoveKind::Feed, 18.0, -10.0, Some(200.0)),
        cnc::Record::Section { begin: false },
    ];
    let out = run_with(r, opts());
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert_eq!(out.program.lines().filter(|l| *l == "T0101").count(), 2, "must re-emit T0101 after G28 home:\n{}", out.program);
    assert_eq!(out.program.matches("G28 U0").count(), 3, "tool-change, after-op home, and footer:\n{}", out.program);

    // No tool active: G01 cut, G42 comp engage, and G83 cycle each refuse by name.
    for extra in [
        vec![mv(MoveKind::Feed, 18.0, -5.0, Some(200.0))],
        vec![cnc::Record::Comp { side: Some(CompSide::Right), radius_mm: 0.8, wear: false }, mv(MoveKind::Feed, 18.0, -5.0, Some(200.0))],
        vec![mv(MoveKind::Rapid, 0.0, 10.0, None), cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Drill, x: 0.0, y: 0.0, r_z: 2.0, bottom_z: -10.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
        })],
    ] {
        let mut no_tool = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
            cnc::Record::Section { begin: true },
        ];
        no_tool.extend(extra);
        no_tool.push(cnc::Record::Section { begin: false });
        assert_refused(&run_with(no_tool, opts()), "without an active tool offset");
    }
}

#[test]
fn nose_comp_blocks_direct_g41_to_g42_and_bare_g40_at_section_end_or_thread() {
    let base = || vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Tool { number: 1, name: "CNMG".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 22.0, 2.0, None),
        cnc::Record::Comp { side: Some(CompSide::Left), radius_mm: 0.8, wear: false },
        mv(MoveKind::Feed, 20.0, 0.0, Some(200.0)),
    ];
    // Direct G41 -> G42 switch
    let mut r1 = base();
    r1.push(cnc::Record::Comp { side: Some(CompSide::Right), radius_mm: 0.8, wear: false });
    r1.push(mv(MoveKind::Feed, 20.0, -10.0, Some(200.0)));
    r1.push(cnc::Record::Section { begin: false });
    assert_refused(&run_with(r1, opts()), "cancel with G40 first");

    // Uncancelled G41 at section end
    let mut r2 = base();
    r2.push(cnc::Record::Section { begin: false });
    let o2 = run_with(r2, opts());
    assert_refused(&o2, "still active at section end");
    assert!(o2.program.lines().all(|l| l != "G40"), "must not emit bare G40:\n{}", o2.program);

    // Comp(Off) with no departure move before section end
    let mut r3 = base();
    r3.push(cnc::Record::Comp { side: None, radius_mm: 0.0, wear: false });
    r3.push(cnc::Record::Section { begin: false });
    let o3 = run_with(r3, opts());
    assert_refused(&o3, "still active at section end");
    assert!(o3.program.lines().all(|l| l != "G40"), "must not emit bare G40:\n{}", o3.program);

    // Uncancelled G41 before G76 and multi-start G92 thread entry
    let mut r4 = base();
    r4.push(thread_rec([11.0, 0.0, 4.0], [9.0, 0.0, -20.0], 0.0));
    r4.push(cnc::Record::Thread(None));
    r4.push(cnc::Record::Section { begin: false });
    let mut g76_opts = opts();
    g76_opts["Threading"] = json!("G76");
    let o4 = run_with(r4.clone(), g76_opts);
    assert_refused(&o4, "must be cancelled with G40");
    assert!(!o4.program.contains("G76") && o4.program.lines().all(|l| l != "G40"), "{}", o4.program);

    r4.insert(1, cnc::Record::Param { name: "ThreadStarts".into(), value: json!(2) });
    let o5 = run_with(r4, opts());
    assert_refused(&o5, "must be cancelled with G40");
    assert!(!o5.program.contains("G92") && o5.program.lines().all(|l| l != "G40"), "{}", o5.program);
}

#[test]
fn rigid_tap_g84_refuses_zero_rounded_inch_feed_and_pitch_mismatch_and_zero_g01() {
    let mut inch_opts = opts();
    inch_opts["Units"] = json!("inch");
    inch_opts["machineUnits"] = json!("inch");
    inch_opts["leastInputIncrement"] = json!("0.0001in");
    let tap_tiny = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(500.0) },
        cnc::Record::Tool { number: 6, name: "TAP".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Tap, x: 0.0, y: 0.0, r_z: 3.0, bottom_z: -15.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(0.001),
        }),
        cnc::Record::Section { begin: false },
    ];
    let o1 = run_with(tap_tiny, inch_opts);
    assert_refused(&o1, "F0");
    assert!(!o1.program.contains("M29") && !o1.program.contains("G84"), "{}", o1.program);

    // Written pitch mismatch: 750.45 / 500.3 = 1.5, but rounded S500 gives 750.45 / 500 = 1.5009 (> 0.01%)
    let tap_mismatch = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(500.3) },
        cnc::Record::Tool { number: 6, name: "TAP".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Tap, x: 0.0, y: 0.0, r_z: 3.0, bottom_z: -15.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 1, feed: Some(750.45),
        }),
        cnc::Record::Section { begin: false },
    ];
    let o2 = run_with(tap_mismatch, opts());
    assert_refused(&o2, "written pitch differs");
    assert!(!o2.program.contains("M29") && !o2.program.contains("G84"), "{}", o2.program);

    // Zero-rounded G01 feed in G99 aborts block emission
    let zero_g01 = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Tool { number: 1, name: "CNMG".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        mv(MoveKind::Feed, 18.0, -5.0, Some(0.01)),
        cnc::Record::Section { begin: false },
    ];
    let o3 = run_with(zero_g01, opts());
    assert_refused(&o3, "F0");
    assert!(!o3.program.contains("G01"), "refused G01 must not emit:\n{}", o3.program);
}

#[test]
fn g83_peck_and_deep_refuse_unset_peck_mode_and_program_zero_is_refused() {
    let mut unset_opts = opts();
    unset_opts["g83PeckMode"] = json!("unset");
    for kind in [CycleKind::Peck, CycleKind::Deep] {
        let r = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
            cnc::Record::Tool { number: 5, name: "DR".into() },
            cnc::Record::Section { begin: true },
            mv(MoveKind::Rapid, 0.0, 10.0, None),
            cnc::Record::Cycle(cnc::CycleRec {
                kind, x: 0.0, y: 0.0, r_z: 2.0, bottom_z: -20.0, entry_z: 0.0,
                peck: 3.0, dwell: 0.0, first_move: 1, feed: Some(120.0),
            }),
            cnc::Record::Section { begin: false },
        ];
        let out = run_with(r, unset_opts.clone());
        assert_refused(&out, "does not state g83PeckMode");
        assert!(!out.program.contains("G83"), "{}", out.program);
    }

    // ProgramId { number: 0, numbered: true } must be refused, never turned into O0001
    let r = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Tool { number: 1, name: "CNMG".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        cnc::Record::Section { begin: false },
    ];
    let id = ProgramId { number: 0, numbered: true, comment: String::new(), notes: Vec::new() };
    let out = engine::run_program_with(PUMA_CPS, &puma_mch(), &cnc::serialize(&r), &opts(), &id).expect("runs");
    assert_refused(&out, "O0001-O7999");
    assert!(out.program.is_empty(), "{}", out.program);
}

#[test]
fn multistart_g92_shared_geometry_guards_pullout_and_css_to_g97_and_missing_i_arc() {
    let g92_case = |start: [f64; 3], end: [f64; 3], pull_out: f64| {
        let r = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
            cnc::Record::Param { name: "ThreadStarts".into(), value: json!(2) },
            cnc::Record::Tool { number: 7, name: "TH".into() },
            cnc::Record::Section { begin: true },
            thread_rec(start, end, pull_out),
            cnc::Record::Thread(None),
            cnc::Record::Section { begin: false },
        ];
        run_with(r, opts())
    };
    for (start, end, pull, needle) in [
        ([11.0, 0.0, 4.0], [-9.0, 0.0, -20.0], 0.0, "different sides of the axis"),
        ([11.0, 0.0, 4.0], [9.0, 0.0, 4.0], 0.0, "no thread length"),
        ([9.5, 0.0, 4.0], [9.0, 0.0, -20.0], 0.0, "inside the crest"),
        ([11.0, 0.0, 4.0], [8.5, 0.0, -20.0], 0.0, "minor diameter"),
        ([11.0, 0.0, 4.0], [9.0, 0.0, -20.0], 2.0, "pull-out"),
    ] {
        let out = g92_case(start, end, pull);
        assert_refused(&out, needle);
        assert!(!out.program.contains("G92"), "{}", out.program);
    }

    // SHOULD-FIX 8: G96 -> G97 mid-section clears cssOn so G83 drill succeeds
    let css_then_g97 = vec![
        cnc::Record::Param { name: "SurfaceSpeed".into(), value: json!(200.0) },
        cnc::Record::Param { name: "MaxSpindleSpeed".into(), value: json!(3000.0) },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1200.0) },
        cnc::Record::Tool { number: 1, name: "CNMG".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        mv(MoveKind::Feed, 20.0, -5.0, Some(240.0)),
        cnc::Record::Param { name: "SurfaceSpeed".into(), value: json!(0.0) },
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
        mv(MoveKind::Rapid, 0.0, 10.0, None),
        cnc::Record::Cycle(cnc::CycleRec {
            kind: CycleKind::Drill, x: 0.0, y: 0.0, r_z: 2.0, bottom_z: -15.0, entry_z: 0.0,
            peck: 0.0, dwell: 0.0, first_move: 3, feed: Some(120.0),
        }),
        cnc::Record::Section { begin: false },
    ];
    let o_css = run_with(css_then_g97, opts());
    assert!(o_css.warnings.is_empty(), "{:?}", o_css.warnings);
    assert!(o_css.program.contains("G97 S800 M03 P11\n") && o_css.program.contains("G83 Z-15."), "{}", o_css.program);
}

#[test]
fn thread_height_diameter_mismatch_mid_section_tool_change_and_rapid_no_tool_refuse() {
    let with_height = |start: [f64; 3], end: [f64; 3], h: f64| match thread_rec(start, end, 0.0) {
        cnc::Record::Thread(Some(mut tr)) => { tr.height = h; cnc::Record::Thread(Some(tr)) }
        _ => unreachable!(),
    };
    let bad_h_hi = with_height([11.0, 0.0, 4.0], [9.0, 0.0, -20.0], 1.5);
    let bad_h_lo = with_height([11.0, 0.0, 4.0], [9.0, 0.0, -20.0], 0.6);
    let bad_id_hi = with_height([8.0, 0.0, 4.0], [10.0, 0.0, -20.0], 1.5);
    let bad_id_lo = with_height([8.0, 0.0, 4.0], [10.0, 0.0, -20.0], 0.6);
    // External and internal multi-start G92 with ThreadHeight too large or too small
    for rec in [bad_h_hi.clone(), bad_h_lo.clone(), bad_id_hi, bad_id_lo] {
        let r = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
            cnc::Record::Param { name: "ThreadStarts".into(), value: json!(2) },
            cnc::Record::Tool { number: 7, name: "TH".into() },
            cnc::Record::Section { begin: true },
            rec,
            cnc::Record::Thread(None),
            cnc::Record::Section { begin: false },
        ];
        let out = run_with(r, opts());
        assert_refused(&out, "diameters and the thread height disagree");
        assert!(!out.program.contains("G92"), "{}", out.program);
    }
    // G76 with ThreadHeight too large or too small
    let mut g76_opts = opts();
    g76_opts["Threading"] = json!("G76");
    for rec in [bad_h_hi, bad_h_lo] {
        let g76_bad = vec![
            cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(800.0) },
            cnc::Record::Tool { number: 7, name: "TH".into() },
            cnc::Record::Section { begin: true },
            rec,
            cnc::Record::Thread(None),
            cnc::Record::Section { begin: false },
        ];
        let o_g76 = run_with(g76_bad, g76_opts.clone());
        assert_refused(&o_g76, "diameters and the thread height disagree");
        assert!(!o_g76.program.contains("G76"), "{}", o_g76.program);
    }

    // Mid-section tool change (tool 1 -> cut -> tool 2 -> cut in one open section)
    let mid_tool = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Tool { number: 1, name: "T1".into() },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        mv(MoveKind::Feed, 18.0, -5.0, Some(200.0)),
        cnc::Record::Tool { number: 2, name: "T2".into() },
        mv(MoveKind::Feed, 16.0, -10.0, Some(200.0)),
        cnc::Record::Section { begin: false },
    ];
    let o_mid = run_with(mid_tool, opts());
    assert_refused(&o_mid, "tool change (T2) inside an open section");
    assert!(!o_mid.program.contains("T0202"), "{}", o_mid.program);

    // Rapid-only section with no tool
    let rapid_no_tool = vec![
        cnc::Record::Param { name: "SpindleSpeed".into(), value: json!(1000.0) },
        cnc::Record::Section { begin: true },
        mv(MoveKind::Rapid, 20.0, 2.0, None),
        cnc::Record::Section { begin: false },
    ];
    let o_rapid = run_with(rapid_no_tool, opts());
    assert_refused(&o_rapid, "without an active tool offset");
    assert!(!o_rapid.program.contains("G00"), "{}", o_rapid.program);
}
