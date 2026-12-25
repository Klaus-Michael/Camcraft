//! #7967: a straight plunge into standing stock that the tool cannot make is
//! a finding on its NC line: a tool that is not centre-cutting, or a plunge
//! deeper than the flute.
//! Gate map: camcraft_app::nc_sim::entry, camcraft_sim::verify::nc_plunge.
//! Provenance: our own programs, from the probe of issue #7967.

use super::*;

/// The 3 lines before each body.
const HEAD: &str = "G21 G17 G90 G94 G54\nT1 M6\nS8000 M3\n";

/// Run `body` with no target model and T1 as `change` makes it.
fn report(body: &str, change: impl Fn(&mut camcraft_app::tools::Tool)) -> camcraft_app::nc_sim::NcSimReport {
    let mut t = tool(TOOL);
    change(&mut t);
    let opts = NcSimOptions {
        target: Some(Vec::new()),
        tool_map: vec![(1, "LIB-4".into())],
        library: vec![LibraryTool::bare("LIB-4", t)],
        ..Default::default()
    };
    run(&world(), &format!("{HEAD}{body}G0 Z25\nM30"), &opts).expect("simulates")
}

fn findings(body: &str, center_cutting: bool) -> Vec<(usize, NcFindingKind, String)> {
    let r = report(body, |t| t.center_cutting = center_cutting);
    assert_eq!(r.is_clean(), r.findings.is_empty(), "{:?}", r.findings);
    r.findings.into_iter().map(|f| (f.line, f.kind, f.message)).collect()
}

#[test]
fn nc_plunge_after_a_ramp_that_stops_is_found_on_its_line() {
    let f = findings("G0 X-10 Y0 Z21\nG1 X0 Z19 F300\nG1 Z2 F5000\n", true);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!((f[0].0, f[0].1), (6, NcFindingKind::Plunge), "{f:?}");
    assert!(f[0].2.contains("17.000 mm into standing stock") && f[0].2.contains("flute length"), "{f:?}");
}

#[test]
fn nc_plunge_deeper_than_the_flute_is_found_on_its_line() {
    let f = findings("G0 X0 Y0 Z25\nG1 Z0.5 F8000\n", true);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!((f[0].0, f[0].1), (5, NcFindingKind::Plunge), "{f:?}");
    assert!(f[0].2.contains("19.500 mm into standing stock"), "{f:?}");
}

#[test]
fn nc_plunge_by_a_tool_that_is_not_centre_cutting_is_found_on_its_line() {
    let body = "G0 X0 Y0 Z25\nG1 Z17 F300\n";
    let f = findings(body, false);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!((f[0].0, f[0].1), (5, NcFindingKind::Plunge), "{f:?}");
    assert!(f[0].2.contains("not centre-cutting"), "{f:?}");
    assert!(findings(body, true).is_empty(), "a centre-cutting tool inside its flute is clean");
}

#[test]
fn nc_plunge_of_the_issue_table_has_both_faults_for_a_tool_that_is_not_centre_cutting() {
    let f = findings("G0 X0 Y0 Z25\nG1 Z0.5 F8000\n", false);
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f.iter().all(|(line, kind, _)| (*line, *kind) == (5, NcFindingKind::Plunge)), "{f:?}");
}

#[test]
fn nc_helix_entry_of_a_tool_that_is_not_centre_cutting_is_clean() {
    let turn = "I-1.5 J0 F300\n";
    let f = findings(&format!("G0 X1.5 Y0 Z20.5\nG3 X1.5 Y0 Z19 {turn}G3 X1.5 Y0 Z18 {turn}G3 X1.5 Y0 {turn}"), false);
    assert!(f.is_empty(), "{f:?}");
}

#[test]
fn nc_plunge_depth_that_is_not_judged_is_said() {
    let body = "G0 X0 Y0 Z26\n";
    let says = |r: &camcraft_app::nc_sim::NcSimReport| r.notes.iter().any(|n| n.starts_with("T1 'LIB-4'") && n.contains("plunge depth is not judged"));
    assert!(says(&report(body, |t| t.kind = camcraft_app::tools::ToolKind::Bore)));
    assert!(!says(&report(body, |_| ())));
}

#[test]
fn nc_boring_bar_in_a_pre_drilled_hole_is_clean_and_in_solid_stock_fails() {
    let mut drill = tool("DR-0600");
    drill.diameter = 9.5;
    drill.shank_d = 9.5;
    drill.flute_len = 30.0;
    let mut bore = tool(TOOL);
    bore.kind = camcraft_app::tools::ToolKind::Bore;
    bore.diameter = 10.0;
    bore.shank_d = 10.0;
    bore.flute_len = 30.0;
    bore.center_cutting = false;
    let opts = NcSimOptions {
        target: Some(Vec::new()),
        tool_map: vec![(1, "DR-95".into()), (2, "BORE-10".into())],
        library: vec![LibraryTool::bare("DR-95", drill), LibraryTool::bare("BORE-10", bore)],
        ..Default::default()
    };
    let bored = "G21 G17 G90 G94 G54\nT1 M6\nS3000 M3\nG0 X0 Y0 Z25\nG1 Z5 F300\nG0 Z25\nT2 M6\nS1200 M3\nG0 X0 Y0 Z25\nG1 Z6 F150\nG0 Z25\nM30";
    let r = run(&world(), bored, &opts).expect("simulates");
    assert!(r.findings.is_empty(), "{:?}", r.findings);

    let solid = "G21 G17 G90 G94 G54\nT2 M6\nS1200 M3\nG0 X0 Y0 Z25\nG1 Z6 F150\nG0 Z25\nM30";
    let r = run(&world(), solid, &opts).expect("simulates");
    assert_eq!(r.findings.len(), 1, "{:?}", r.findings);
    assert_eq!((r.findings[0].line, r.findings[0].kind), (5, NcFindingKind::Plunge), "{:?}", r.findings);
}

#[test]
fn nc_plunge_across_coolant_speed_and_spindle_changes_keeps_the_hole_open() {
    // Stock top Z20, flute 12 mm: 10 mm plunge + 8 mm continuation after M8/M9/S/M5-M3 is 18 mm deep.
    for (label, between, expect_line) in [
        ("m8", "M8\nG1 Z2 F300\n", 7),
        ("m9", "M8\nG1 Z12 F300\nM9\nG1 Z2 F300\n", 9),
        ("s-between", "S3000\nG1 Z2 F300\n", 7),
        ("s-on-feed", "G1 Z2 S3000 F300\n", 6),
        ("peck-spindle", "G0 Z25\nM5\nM0\nM3\nG0 Z11\nG1 Z2 F300\n", 11),
    ] {
        let body = format!("G0 X0 Y0 Z25\nG1 Z10 F300\n{between}");
        let f = findings(&body, true);
        assert_eq!(f.len(), 1, "{label}: {f:?}");
        assert_eq!((f[0].0, f[0].1), (expect_line, NcFindingKind::Plunge), "{label}: {f:?}");
        assert!(f[0].2.contains("18.000 mm into standing stock"), "{label}: {f:?}");
    }

    // Coolant on before the first contact: the first section feeds only in air (Z25 to Z22),
    // so only the read across the section change shows the 18 mm of stock (review of fda80ded5).
    let f = findings("G0 X0 Y0 Z25\nG1 Z22 F300\nM8\nG1 Z2 F300\n", true);
    assert_eq!(f.len(), 1, "air-first: {f:?}");
    assert_eq!((f[0].0, f[0].1), (7, NcFindingKind::Plunge), "air-first: {f:?}");
    assert!(f[0].2.contains("18.000 mm into standing stock"), "air-first: {f:?}");

    // A tool change to a second tool starts a new hole from the lowered floor.
    let mut t1 = tool(TOOL);
    t1.center_cutting = true;
    let mut t2 = tool(TOOL);
    t2.center_cutting = true;
    let opts = NcSimOptions {
        target: Some(Vec::new()),
        tool_map: vec![(1, "EM-1".into()), (2, "EM-2".into())],
        library: vec![LibraryTool::bare("EM-1", t1), LibraryTool::bare("EM-2", t2)],
        ..Default::default()
    };
    let two_tools = "G21 G17 G90 G94 G54\nT1 M6\nS8000 M3\nG0 X0 Y0 Z25\nG1 Z10 F300\nG0 Z25\nT2 M6\nS8000 M3\nG0 X0 Y0 Z25\nG0 Z11\nG1 Z2 F300\nG0 Z25\nM30";
    let r = run(&world(), two_tools, &opts).expect("simulates");
    assert!(r.findings.is_empty(), "{:?}", r.findings);
}

#[test]
fn nc_plunge_with_spindle_stopped_names_both_findings_on_the_same_line() {
    let mut t = tool(TOOL);
    t.center_cutting = false;
    let opts = NcSimOptions {
        target: Some(Vec::new()),
        tool_map: vec![(1, "LIB-4".into())],
        library: vec![LibraryTool::bare("LIB-4", t)],
        ..Default::default()
    };
    // No M3: line 4 cuts stock with the spindle stopped and is a disallowed plunge.
    let nc = "G21 G17 G90 G94 G54\nT1 M6\nG0 X0 Y0 Z25\nG1 Z2 F300\nG0 Z25\nM30";
    let r = run(&world(), nc, &opts).expect("simulates");
    let line4: Vec<_> = r.findings.iter().filter(|f| f.line == 4).map(|f| f.kind).collect();
    assert!(line4.contains(&NcFindingKind::SpindleStopped), "{:?}", r.findings);
    assert!(line4.contains(&NcFindingKind::Plunge), "{:?}", r.findings);
}

#[test]
fn nc_steep_feed_into_stock_by_a_tool_that_is_not_centre_cutting_is_not_judged() {
    // Review of cfcf5aa03: 11 mm down and 1 mm sideways from Z1 over the stock top.
    let body = "G0 X0 Y0 Z21\nG1 X1 Y0 Z10 F300\n";
    let f = findings(body, false);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!((f[0].0, f[0].1), (5, NcFindingKind::PlungeNotJudged), "{f:?}");
    assert!(f[0].2.contains("steeper than 30 degrees"), "{f:?}");
    assert!(findings(body, true).is_empty(), "a centre-cutting tool can make the descent");
    // A ramp of 5.7 degrees from level into the stock stays clean.
    let ramp = findings("G0 X-5 Y0 Z20.5\nG1 X5 Z19.5 F300\n", false);
    assert!(ramp.is_empty(), "{ramp:?}");
}

#[test]
fn nc_steep_feed_in_1000_tiny_steps_is_not_judged() {
    // #8576: 9 mm down at 37 degrees from level, in steps of X +0.012, Z -0.009,
    // through the real program path at its default tolerance.
    let steps: String = (1..=1000).map(|k| format!("X{:.3} Z{:.3}\n", -5.0 + 0.012 * f64::from(k), 20.0 - 0.009 * f64::from(k))).collect();
    let body = format!("G0 X-5 Y0 Z20\nG1 F300\n{steps}");
    let f = findings(&body, false);
    assert_eq!(f.len(), 1, "{f:?}");
    assert_eq!(f[0].1, NcFindingKind::PlungeNotJudged, "{f:?}");
    assert!(findings(&body, true).is_empty(), "a centre-cutting tool can make the descent");
}
