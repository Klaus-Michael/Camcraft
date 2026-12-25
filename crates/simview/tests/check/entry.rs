//! #7967: a straight plunge into material that the tool cannot make is a
//! finding of `camcraft-sim check` on its NC line, and a property that the
//! T map does not state is not judged.
//! Gate map: camcraft_simview::check::entry, camcraft_sim::verify::nc_plunge.
//! Provenance: our own program, from the probe of issue #7967.

use super::{check, text, tmp, STOCK};

/// The issue's program: a ramp that stops at Z-1, then a plunge to Z-9 on line 9.
const NC: &str = "G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\nG0 X-30. Y0. Z10.\nG0 Z1.\n\
G1 X-20. Z-1. F300.\nG1 Z-9. F5000.\nG0 Z10.\nM5\nM30\n";

fn run(name: &str, tools: &str) -> (Option<i32>, String) {
    let nc = tmp(&format!("entry-{name}.nc"), NC);
    let args = [&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_entry_names_a_plunge_by_a_tool_with_no_centre_edge() {
    let (code, out) = run("nocentre", "T1=10:flute=20:holder=40x50:no-center-cut");
    assert_eq!(code, Some(2), "{out}");
    let want = "FAIL        entry: line 9: T1 plunges straight into material at X-20.000 Y0.000 Z-9.000, and it does not cut at its centre";
    assert!(out.contains(want), "{out}");
}

#[test]
fn check_entry_names_a_plunge_past_the_flute() {
    let (code, out) = run("deep", "T1=10:flute=6:holder=40x50:center-cut");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        entry: line 9: T1 plunges straight into material"), "{out}");
    assert!(out.contains("past its 6.000 mm flute"), "{out}");
}

#[test]
fn check_entry_passes_a_plunge_that_the_tool_can_make() {
    let (_, out) = run("clean", "T1=10:flute=20:holder=40x50:center-cut");
    assert!(out.contains("PASS        entry: each straight plunge into material (1)"), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
}

#[test]
fn check_entry_is_not_judged_where_the_t_map_does_not_state_the_tool() {
    let (code, out) = run("unstated", "T1=10:flute=20:holder=40x50");
    assert_eq!(code, Some(3), "{out}");
    let line = "NOT JUDGED  entry: line 9: T1 plunges straight into material, and the T map does not state";
    assert!(out.contains(&format!("{line} if it cuts at its centre")), "{out}");
    assert!(!out.contains("PASS        entry"), "{out}");
    let (_, out) = run("noflute", "T1=10:center-cut");
    assert!(out.contains(&format!("{line} its flute length")), "{out}");
    // A ball tool cuts at its centre without the word.
    let (_, out) = run("ball", "T1=10:ball:flute=20:holder=40x50");
    assert!(out.contains("PASS        entry"), "{out}");
}

#[test]
fn check_entry_words_that_disagree_are_refused() {
    let (code, out) = run("both", "T1=10:center-cut:no-center-cut");
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("T1 states center-cut or no-center-cut two times"), "{out}");
}

fn run_body(name: &str, body: &str, tools: &str) -> (Option<i32>, String) {
    let nc_text = format!(
        "G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\nG0 X-30. Y0. Z10.\n{body}G0 Z10.\nM5\nM30\n"
    );
    let nc = tmp(&format!("entry-{name}.nc"), &nc_text);
    let args = [&nc, "--dialect", "fanuc", "--stock", STOCK, "--tools", tools, "--wcs", "G54=0,0,50", "--start", "-30,0,100"];
    let o = check(&args);
    (o.status.code(), text(&o))
}

#[test]
fn check_entry_accumulates_steps_thinner_than_the_stock_cell() {
    use std::fmt::Write;
    let mut body = String::from("G0 X-20. Y0. Z10.\nG0 Z0.\n");
    for k in 1..=90 {
        let _ = writeln!(body, "G1 Z-{:.1} F300.", 0.1 * f64::from(k));
    }
    let (code, out) = run_body("thin-nocentre", &body, "T1=10:flute=20:holder=40x50:no-center-cut");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        entry:"), "{out}");
    assert!(!out.contains("PASS        entry"), "{out}");

    let (code, out) = run_body("thin-deep", &body, "T1=10:flute=6:holder=40x50:center-cut");
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        entry: line 69:"), "{out}");
    assert!(out.contains("6.100 mm deep, past its 6.000 mm flute"), "{out}");

    let (_, out) = run_body("thin-clean", &body, "T1=10:flute=20:holder=40x50:center-cut");
    assert!(out.contains("PASS        entry: each straight plunge into material (1)"), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
}

/// A ramp that leaves a 1.5 mm floor (line 8), then a feed through it (line 9).
const THIN_FLOOR: &str = "G0 Z1.\nG1 X-10. Z-8.5 F300.\nG1 Z-10. F300.\n";
const OPEN: &str = "a thin floor, a rim or a wall that the stock probe cannot tell from air";

#[test]
fn check_entry_does_not_pass_a_plunge_through_a_floor_that_the_probe_cannot_read() {
    for (name, tool) in [("floor-nocentre", "flute=30:holder=40x50:no-center-cut"), ("floor-deep", "flute=1:center-cut")] {
        let (code, out) = run_body(name, THIN_FLOOR, &format!("T1=20:{tool}"));
        assert_eq!(code, Some(3), "{out}");
        assert!(out.contains(&format!("NOT JUDGED  entry: line 9: T1 feeds straight down at {OPEN}")), "{out}");
        assert!(!out.contains("PASS        entry"), "{out}");
    }
    // A tool that can make the plunge, whatever the probe cannot read, has a verdict.
    let (_, out) = run_body("floor-fit", THIN_FLOOR, "T1=20:flute=30:holder=40x50:center-cut");
    assert!(out.contains("PASS        entry: each straight plunge into material (0), or too near to it for the probe (1)"), "{out}");
}

/// T1 feeds to `z1` at X0 Y0, then T2 feeds to `z2` there (line 15).
fn two_tools(name: &str, z1: &str, z2: &str, tools: &str) -> String {
    let body = format!("G0 X0. Y0.\nG1 {z1} F300.\nG0 Z10.\nT2 M6\nG43 H2\nS8000 M3\nG0 X0. Y0. Z10.\nG0 Z1.\nG1 {z2} F300.\n");
    run_body(name, &body, tools).1
}

#[test]
fn check_entry_does_not_pass_a_rim_that_the_probe_cannot_read() {
    // The 18 mm hole leaves a 1 mm rim to the 20 mm tool: under one stock cell.
    for (name, z1) in [("rim-deep", "Z-9."), ("rim-blind", "Z-6.")] {
        let out = two_tools(name, z1, "Z-5.", "T1=18:flute=30:holder=40x50:center-cut,T2=20:flute=30:holder=40x50:no-center-cut");
        assert!(out.contains(&format!("NOT JUDGED  entry: line 15: T2 feeds straight down at {OPEN}")), "{name}: {out}");
        assert!(!out.contains("PASS        entry"), "{name}: {out}");
    }
}

#[test]
fn check_entry_passes_a_feed_down_an_open_hole_that_is_proved_clear() {
    // T1 breaks through the bottom (Z-10): no skin is left to doubt.
    let out = two_tools("open-hole", "Z-11.", "Z-11.","T1=20:flute=30:holder=40x50:center-cut,T2=10:flute=6:holder=20x50:no-center-cut");
    assert!(out.contains("PASS        entry: each straight plunge into material (1) is"), "{out}");
}

#[test]
fn check_entry_names_the_lines_that_the_stock_check_leaves_out() {
    let body = "G0 X-20. Y0. Z10.\nG55\nG0 X0. Y0. Z10.\nG1 Z-9. F300.\n";
    let (code, out) = run_body("left-out", body, "T1=10:flute=20:holder=40x50:no-center-cut");
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("the stock check leaves these lines out, so a plunge in them is not judged"), "{out}");
    assert!(!out.contains("PASS        entry"), "{out}");
}

#[test]
fn check_entry_does_not_pass_a_plunge_under_the_probe_resolution() {
    let body = "G0 X-20. Y0. Z10.\nG0 Z0.\nG1 Z-0.1 F300.\nG1 X0. F300.\n";
    let (code, out) = run_body("under-res", body, "T1=10:flute=20:holder=40x50:center-cut");
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  entry:"), "{out}");
    assert!(out.contains("stock probe resolution"), "{out}");
    assert!(!out.contains("PASS        entry"), "{out}");
}

/// A program with no `--wcs` and no `--start`. `body` starts on line 6.
fn run_bare(name: &str, body: &str, stock: &str, tools: &str) -> (Option<i32>, String) {
    let nc = tmp(&format!("entry-{name}.nc"), &format!("G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\n{body}G0 Z30.\nM5\nM30\n"));
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", stock, "--tools", tools]);
    (o.status.code(), text(&o))
}

/// A stock with the work zero at its bottom.
const BOTTOM_ZERO: &str = "-40,-20,0,40,20,20";
const NO_CENTRE: &str = "T1=10:flute=30:holder=40x50:no-center-cut";
const BLIND: &str = "a feed along Z starts or ends at a position (X, Y or Z) that this run does not know";

fn assert_blind(name: &str, out: &str, line: usize) {
    assert!(out.contains(&format!("NOT JUDGED  entry: line {line}: {BLIND}")), "{name}: {out}");
    assert!(!out.contains("PASS        entry"), "{name}: {out}");
}

/// The X Y move on line 9 states no Z: the plunge on line 10 starts at a height not known.
fn after_home(name: &str, home: &str) {
    let body = format!("G0 X0. Y0. Z30.\n{home}G0 X10. Y0.\nG1 Z8. F300.\n");
    let (code, out) = run_bare(name, &body, BOTTOM_ZERO, NO_CENTRE);
    assert_eq!(code, Some(3), "{name}: {out}");
    assert_blind(name, &out, 10);
    // The depth is not measured from the assumed height: no pass "inside its flute".
    let body = format!("G0 X0. Y0. Z30.\n{home}G0 X10. Y0.\nG1 Z-1. F300.\n");
    let (_, out) = run_bare(&format!("{name}-deep"), &body, BOTTOM_ZERO, "T1=10:flute=6:holder=40x50:center-cut");
    assert_blind(name, &out, 10);
}

#[test]
fn check_entry_does_not_pass_a_plunge_after_a_g28_move_with_no_wcs() {
    after_home("g28", "G91 G28 Z0.\nG90\n");
    after_home("g30", "G91 G30 Z0.\nG90\n");
}

#[test]
fn check_entry_does_not_pass_a_plunge_after_a_g53_move_with_no_wcs() {
    after_home("g53", "G53 G0 Z0.\nG90\n");
}

#[test]
fn check_entry_judges_a_plunge_again_after_a_move_that_states_z() {
    let body = "G0 X0. Y0. Z30.\nG91 G28 Z0.\nG90\nG0 X10. Y0.\nG0 Z30.\nG1 Z8. F300.\n";
    let (code, out) = run_bare("restated", body, BOTTOM_ZERO, NO_CENTRE);
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        entry: line 11: T1 plunges straight into material at X10.000 Y0.000 Z8.000"), "{out}");
    assert!(!out.contains(BLIND), "{out}");
}

#[test]
fn check_entry_does_not_pass_a_plunge_that_the_stock_check_skips() {
    // Line 9 is the move after the reference move: the stock check skips it.
    let body = "G0 X10. Y0. Z30.\nG91 G28 Z0.\nG90\nG1 Z-9. F300.\nG1 X20.\n";
    let (code, out) = run_bare("skipped", body, STOCK, NO_CENTRE);
    assert_eq!(code, Some(3), "{out}");
    assert_blind("skipped", &out, 9);
}

#[test]
fn check_entry_does_not_pass_a_first_feed_with_no_start() {
    let (code, out) = run_bare("no-start", "G1 X10. Y0. Z8. F300.\n", BOTTOM_ZERO, NO_CENTRE);
    assert_eq!(code, Some(3), "{out}");
    assert_blind("no-start", &out, 6);
    assert!(out.contains("X, Y and Z must each be stated before the feed, by --start or by a G0 or G1 line in G90"), "{out}");
    // `--start` states the height: the same feed is judged.
    let nc = tmp("entry-with-start.nc", "G21\nG90 G17 G94 G54 G40 G49 G80\nT1 M6\nG43 H1\nS8000 M3\nG1 X10. Y0. Z8. F300.\nG0 Z30.\nM5\nM30\n");
    let out = text(&check(&[&nc, "--dialect", "fanuc", "--stock", BOTTOM_ZERO, "--tools", NO_CENTRE, "--start", "10,0,50"]));
    assert!(out.contains("FAIL        entry: line 6: T1 plunges straight into material"), "{out}");
    assert!(!out.contains(BLIND), "{out}");
}

#[test]
fn check_entry_keeps_the_hole_open_across_coolant_speed_and_spindle_words() {
    // Stock top Z0 (bottom Z-10), flute 6 mm: 4 mm plunge + 4 mm continuation is 8 mm deep.
    let tools = "T1=10:flute=6:shank=10x20:holder=40x50:center-cut";
    for (label, between) in [
        ("m8", "M8\nG1 Z-8. F300.\n"),
        ("m9", "M8\nG1 Z-5. F300.\nM9\nG1 Z-8. F300.\n"),
        ("s-between", "S3000\nG1 Z-8. F300.\n"),
        ("s-on-feed", "G1 Z-8. S3000 F300.\n"),
        ("peck-spindle", "G0 Z10.\nM5\nM0\nM3\nG0 Z-3.\nG1 Z-8. F300.\n"),
    ] {
        let body = format!("G0 X-20. Y0. Z10.\nG0 Z1.\nG1 Z-4. F300.\n{between}");
        let (code, out) = run_body(label, &body, tools);
        assert_eq!(code, Some(2), "{label}: {out}");
        assert!(out.contains("FAIL        entry:"), "{label}: {out}");
        assert!(out.contains("8.000 mm deep, past its 6.000 mm flute"), "{label}: {out}");
    }

    // A tool change starts a new hole from the lowered floor.
    let two_tools = "G0 X-20. Y0. Z10.\nG0 Z1.\nG1 Z-4. F300.\nG0 Z10.\nT2 M6\nG43 H2\nS8000 M3\nG0 X-20. Y0. Z10.\nG0 Z-3.\nG1 Z-8. F300.\n";
    let (_, out) = run_body(
        "two-tools",
        two_tools,
        "T1=10:flute=6:shank=10x20:holder=40x50:center-cut,T2=6:flute=6:shank=6x20:holder=40x50:center-cut",
    );
    assert!(out.contains("PASS        entry: each straight plunge into material (2)"), "{out}");
    assert!(!out.contains("FAIL"), "{out}");
}

#[test]
fn check_entry_does_not_pass_a_skipped_reference_feed_or_unknown_xy() {
    // (1) G53 G1 feed with no --wcs: skipped by stock check, must be blind in entry.
    let g53 = "G0 X10. Y0. Z30.\nG53 G1 Z-60. F300.\n";
    let (code, out) = run_bare("g53-feed", g53, BOTTOM_ZERO, NO_CENTRE);
    assert_eq!(code, Some(3), "{out}");
    assert_blind("g53-feed", &out, 7);

    // (2) Y unknown after G28 X0 Y0 Z0, even on stock placed off Y0.
    let off_y = "-40,10,0,40,30,20";
    let no_y = "G91 G28 X0. Y0. Z0.\nG90\nG0 X10.\nG0 Z30.\nG1 Z8. F300.\n";
    let (code, out) = run_bare("no-y", no_y, off_y, NO_CENTRE);
    assert_eq!(code, Some(3), "{out}");
    assert_blind("no-y", &out, 10);

    // Program with no X or Y word at all on off-zero stock.
    let no_xy = "G0 Z30.\nG1 Z8. F300.\n";
    let (code, out) = run_bare("no-xy", no_xy, off_y, NO_CENTRE);
    assert_eq!(code, Some(3), "{out}");
    assert_blind("no-xy", &out, 7);
}

#[test]
fn check_entry_does_not_ask_for_cutting_words_on_a_touch_probe() {
    let body = "G0 X-20. Y0. Z10.\nG0 Z1.\nG1 Z-2. F100.\n";
    let (code, out) = run_body("probe-entry", body, "T1=6:probe");
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  entry: line 9: T1 is a touch probe and feeds straight into material"), "{out}");
    assert!(!out.contains("center-cut") && !out.contains("PASS        entry"), "{out}");
}

#[test]
fn check_entry_does_not_pass_a_steep_feed_by_a_tool_with_no_centre_edge() {
    // Review of cfcf5aa03: from Z1 over the stock top, 10 mm down and 1 mm sideways
    // (5.7 degrees from vertical) into solid stock. No straight plunge, and no ramp.
    let steep = "G0 X-20. Y0. Z1.\nG1 X-19. Y0. Z-9. F300.\n";
    let named = "NOT JUDGED  entry: line 8: T1 is not stated as centre-cutting and feeds down steeper than 30 degrees from level";
    for (name, tools) in [("steep-nocentre", "T1=10:flute=20:holder=40x50:no-center-cut"), ("steep-unstated", "T1=10:flute=20:holder=40x50")] {
        let (code, out) = run_body(name, steep, tools);
        assert!(out.contains(named), "{name}: {code:?} {out}");
        assert!(!out.contains("PASS        entry"), "{name}: {out}");
    }
    // A centre-cutting tool can make the descent; the pass says what it covers.
    let (_, out) = run_body("steep-centre", steep, "T1=10:flute=20:holder=40x50:center-cut");
    assert!(out.contains("PASS        entry: no straight plunge goes into material; a feed down that is not straight is read only"), "{out}");
    // The same feed beside the stock, and a ramp of 11 degrees from level into it, are not named.
    let ramps = [("steep-air", "G0 X-60. Y0. Z1.\nG1 X-59. Y0. Z-9. F300.\n"), ("ramp", "G0 Z1.\nG1 X-20. Z-1. F300.\nG1 X0.\n")];
    for (name, body) in ramps {
        let (_, out) = run_body(name, body, "T1=10:flute=20:holder=40x50:no-center-cut");
        assert!(out.contains("PASS        entry: no straight plunge goes into material"), "{name}: {out}");
        assert!(!out.contains("NOT JUDGED  entry"), "{name}: {out}");
    }
}
