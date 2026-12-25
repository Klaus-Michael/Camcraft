//! #7966: `camcraft-sim check` names a cut made with the spindle stopped.
//! Provenance: the issue's fanuc program. No vendor material.

use super::args::{self, Parsed};
use super::judge;
use super::stock::samples;
use crate::{EXIT_FAILED, EXIT_NOT_JUDGED};
use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::Point3;

fn judge_text(tag: &str, text: &str, tools: &str) -> super::report::Report {
    judge_text_in("fanuc", tag, text, tools)
}

/// `judge_text` with the dialect `dialect`.
fn judge_text_in(dialect: &str, tag: &str, text: &str, tools: &str) -> super::report::Report {
    let path = std::env::temp_dir().join(format!("camcraft-7966-{dialect}-{tag}-{}.nc", std::process::id()));
    std::fs::write(&path, text).expect("write program");
    let args = vec![
        path.display().to_string(),
        "--dialect".into(),
        dialect.into(),
        "--stock".into(),
        "-40,-20,-10,40,20,0".into(),
        "--tools".into(),
        tools.into(),
        "--wcs".into(),
        "G54=0,0,50".into(),
        "--start".into(),
        "-30,0,100".into(),
    ];
    let parsed = args::parse(&args).expect("arguments");
    let Parsed::Run(a) = parsed else {
        panic!("help");
    };
    let report = judge(&a).unwrap_or_else(|e| panic!("judge: {e}"));
    let _ = std::fs::remove_file(&path);
    report
}

const CUT: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_stopped_spindle_cut_fails_on_the_nc_line() {
    let report = judge_text("cut", CUT, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(
        text.contains("line 7") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(
        text.contains("line 8") && text.to_ascii_lowercase().contains("spindle"),
        "{text}"
    );
    assert!(text.contains("PASS        stock"), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

const SPINNING: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
S8000 M3
G43 H1
G0 X-30. Y0. Z10.
G0 Z2.
G1 Z-2. F300.
G1 X30. F600.
G0 Z10.
M30
";

#[test]
fn a_running_spindle_is_not_a_stopped_cut() {
    let report = judge_text("run", SPINNING, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

/// The spindle lines of a report that name NC line `n`.
fn spindle_lines(text: &str, n: usize) -> Vec<&str> {
    let needle = format!("line {n}:");
    text.lines().filter(|l| l.contains("spindle") && l.contains(&needle)).collect()
}

/// The program `CUT` with other cut lines 5 to 8 (the approach, the plunge and the feed).
fn cut_with(approach: &str, plunge: &str, feed: &str) -> String {
    format!("G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\n{approach}\nG0 Z2.\n{plunge}\n{feed}\nG0 Z10.\nM30\n")
}

/// Review of #7979: a cut thinner than the rapid probe's tolerance (one cell, 0.625 mm
/// for this tool) is never `PASS spindle`. It is a finding, or it is named not judged.
fn assert_never_passes(tag: &str, nc: &str, lines: &[usize], exit: u8) {
    let report = judge_text(tag, nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(!text.contains("PASS        spindle"), "{text}");
    for &n in lines {
        let named = spindle_lines(&text, n);
        assert!(named.iter().any(|l| l.starts_with("FAIL") || l.starts_with("NOT JUDGED")), "line {n}: {text}");
    }
    assert_eq!(report.exit_code(), exit, "{text}");
}

#[test]
fn a_half_millimetre_slot_with_the_spindle_stopped_never_passes() {
    let nc = cut_with("G0 X-30. Y0. Z10.", "G1 Z-0.5 F300.", "G1 X30. F600.");
    // 0.5 mm is under one cell: the field reads the centre of a cell and cannot prove the
    // cut, so each line is named not judged.
    assert_never_passes("shallow", &nc, &[7, 8], EXIT_NOT_JUDGED);
}

#[test]
fn a_one_millimetre_side_cut_with_the_spindle_stopped_never_passes() {
    // Y-24 puts 1 mm of the 10 mm tool in the stock (its edge is at Y-20). The plunge
    // at X-30 is in the stock too: the stock starts at X-40.
    let nc = cut_with("G0 X-30. Y-24. Z10.", "G1 Z-5. F300.", "G1 X30. F600.");
    // The rim reads a cell whose centre is 1.5 cells in the stock: a finding.
    assert_never_passes("side", &nc, &[7, 8], EXIT_FAILED);
}

#[test]
fn a_cut_below_the_stock_resolution_is_not_judged_on_its_line() {
    // 0.05 mm of the tool in the stock: the field cannot tell it from a touch.
    let nc = cut_with("G0 X-50. Y-24.95 Z10.", "G1 Z-5. F300.", "G1 X30. F600.");
    let report = judge_text("sliver", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(!text.contains("PASS        spindle"), "{text}");
    assert!(spindle_lines(&text, 8).iter().any(|l| l.starts_with("NOT JUDGED")), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

#[test]
fn a_feed_clear_of_the_stock_with_the_spindle_stopped_passes() {
    // The feed runs 2 mm over the stock top: more than one cell clear.
    let nc = cut_with("G0 X-30. Y0. Z10.", "G1 Z2. F300.", "G1 X30. F600.");
    let report = judge_text("air", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("NOT JUDGED  spindle"), "{text}");
}

/// RS-274/NGC §3.7.3: the spindle is stopped after a tool change.
#[test]
fn a_cut_after_a_tool_change_with_no_new_spindle_word_fails() {
    let nc = CUT.replace("T1 M6\n", "S8000 M3\nT1 M6\n");
    let report = judge_text("m6", &nc, "T1=10:flute=20:holder=40x50");
    let text = report.text();
    assert!(spindle_lines(&text, 9).iter().any(|l| l.starts_with("FAIL")), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

#[test]
fn a_touch_probe_with_the_spindle_stopped_is_exempt() {
    let report = judge_text("probe", CUT, "T1=10:probe:flute=20:holder=40x50");
    let text = report.text();
    assert!(text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("FAIL        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

/// Review of #7979 (#8015 finding 4): a tap with `S500` and no `M3` (line 7), then a slot
/// (lines 9 and 10) with no spindle word.
const TAP_THEN_CUT: &str = "\
G21
G90 G17 G94 G54 G40 G49 G80
T1 M6
G43 H1
S500
G0 X0. Y0. Z10.
G99 G84 X0. Y0. Z-5. R2. F500.
G80
G0 X-30. Y0. Z2.
G1 Z-2. F300.
G0 Z10.
M30
";

/// The Haas tapping cycle starts the spindle itself (Haas Mill NGC Operator's Manual, G84),
/// so its tap is not a stopped-spindle cut. The spindle is stopped again after the cycle.
/// On a FANUC program the same tap is a stopped-spindle cut.
#[test]
fn a_haas_tap_with_no_m3_is_not_a_stopped_cut_and_the_cut_after_it_is() {
    let report = judge_text_in("haas", "tap", TAP_THEN_CUT, "T1=6:flute=20:holder=40x50");
    let text = report.text();
    assert!(spindle_lines(&text, 7).is_empty(), "{text}");
    assert!(spindle_lines(&text, 10).iter().any(|l| l.starts_with("FAIL")), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
    let fanuc = judge_text("tap", TAP_THEN_CUT, "T1=6:flute=20:holder=40x50").text();
    assert!(spindle_lines(&fanuc, 7).iter().any(|l| l.starts_with("FAIL")), "{fanuc}");
}

/// The pre-review of #8122: a Haas tap with no `S` word, or `S0`, has no speed to start, so
/// it stays a stopped-spindle cut. So does a `G74`, which no public Haas mill text gives
/// a spindle start.
#[test]
fn a_haas_tap_with_no_speed_or_a_left_hand_tap_is_a_stopped_cut() {
    let no_s = TAP_THEN_CUT.replace("S500\n", "G4 P1.\n");
    let s0 = TAP_THEN_CUT.replace("S500", "S0");
    let left = TAP_THEN_CUT.replace("G84", "G74");
    for (tag, nc) in [("nos", no_s), ("s0", s0), ("g74", left)] {
        let report = judge_text_in("haas", tag, &nc, "T1=6:flute=20:holder=40x50");
        let text = report.text();
        assert!(spindle_lines(&text, 7).iter().any(|l| l.starts_with("FAIL")), "{tag}: {text}");
        assert_eq!(report.exit_code(), EXIT_FAILED, "{tag}: {text}");
    }
}

// #8015: a move that needs more sample points than the limit is read in part only.

/// A 1 mm tool: the cell is small, and a move of some metres is past the limit.
const SMALL: &str = "T1=1:flute=20:holder=40x50";

/// Whether a line of kind `kind` of `check` names NC line `n`.
fn names(text: &str, kind: &str, check: &str, n: usize) -> bool {
    let start = format!("{kind:<12}{check}: line {n}:");
    text.lines().any(|l| l.starts_with(&start))
}

/// Review of #7979: a helical arc, R300, 350 degrees, Z8 to Z-2, with the spindle stopped.
/// It puts the 1 mm tool 0.3 mm into the stock side X-40 near 322 degrees, Z-1.2: past
/// the last sample point.
#[test]
fn a_long_arc_with_the_spindle_stopped_is_not_judged_on_its_line() {
    let nc = cut_with("G0 X23.397 Y-184.698 Z10.", "G0 Z8.", "G3 X-5.084 Y-140.841 Z-2. I236.403 J184.698 F600.");
    let report = judge_text("longarc", &nc, SMALL);
    let text = report.text();
    assert!(names(&text, "NOT JUDGED", "spindle", 8), "{text}");
    assert!(names(&text, "NOT JUDGED", "holder law", 8), "{text}");
    assert!(!text.contains("PASS        spindle"), "{text}");
    assert!(!text.contains("PASS        holder law"), "{text}");
    assert!(text.contains("PASS        stock"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

/// One straight feed of 2030 mm: its points are more than one cell apart. The cut that
/// they show still fails.
#[test]
fn a_cut_found_on_a_move_read_in_part_still_fails() {
    let nc = cut_with("G0 X-30. Y0. Z10.", "G1 Z-2. F300.", "G1 X2000. F600.");
    let report = judge_text("longcut", &nc, SMALL);
    let text = report.text();
    assert!(names(&text, "FAIL", "spindle", 8), "{text}");
    assert!(names(&text, "NOT JUDGED", "spindle", 8), "{text}");
    assert!(!text.contains("PASS        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_FAILED, "{text}");
}

#[test]
fn a_long_rapid_is_not_judged_for_the_stock_and_the_holder() {
    let nc = cut_with("G0 X-30. Y0. Z10.", "G0 X2000.", "G0 X-30.");
    let report = judge_text("longrapid", &nc, SMALL);
    let text = report.text();
    for n in [7, 8] {
        assert!(names(&text, "NOT JUDGED", "stock", n), "{text}");
        assert!(names(&text, "NOT JUDGED", "holder law", n), "{text}");
    }
    assert!(!text.contains("PASS        stock"), "{text}");
    assert!(!text.contains("PASS        holder law"), "{text}");
    assert!(text.contains("PASS        spindle"), "{text}");
    assert_eq!(report.exit_code(), EXIT_NOT_JUDGED, "{text}");
}

/// With the spindle running, only the holder law reads the points of a feed.
#[test]
fn a_long_feed_is_not_judged_for_the_holder_law() {
    let nc = cut_with("S8000 M3\nG0 X-30. Y0. Z10.", "G1 Z2. F300.", "G1 X2000. F600.");
    let report = judge_text("longfeed", &nc, SMALL);
    let text = report.text();
    assert!(names(&text, "NOT JUDGED", "holder law", 9), "{text}");
    assert!(!text.contains("PASS        holder law"), "{text}");
    assert!(text.contains("PASS        stock"), "{text}");
    assert!(text.contains("PASS        spindle"), "{text}");
}

#[test]
fn a_move_within_the_sample_limit_is_judged_whole() {
    let nc = cut_with("G0 X-30. Y0. Z10.", "G0 X1400.", "G0 X-30.");
    let report = judge_text("within", &nc, SMALL);
    let text = report.text();
    assert!(!text.contains("sample points"), "{text}");
    assert!(text.contains("PASS        stock"), "{text}");
    assert!(text.contains("PASS        holder law"), "{text}");
    assert!(text.contains("PASS        spindle"), "{text}");

    let step = 0.5;
    let line = |len: f64| Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 0.0), Point3::new(len, 0.0, 0.0), None);
    assert!(samples(&line(10_000.0), step).1);
    assert!(!samples(&line(10_000.5), step).1);
}
