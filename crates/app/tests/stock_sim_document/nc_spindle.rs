//! #7966: a feed, an arc or a canned cycle that cuts stock while the
//! spindle is stopped is a finding on its NC line. A cut with the
//! spindle turning stays clean. A feed in air stays clean.
//! Provenance: the issue's synthetic programs. No vendor material.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::nc_sim::{NcSimOptions, NcSimReport, simulate_nc_text};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_gcode::ParseOptions;

const TOOL: &str = "EM-0400-2FL";

fn stock_world() -> World {
    let world = new_world();
    let mut h = History::default();
    let loc = Location {
        pos: Point3::new(0.0, 0.0, 0.0),
        rot: IDENTITY_Q,
    };
    h.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 60.0,
                dy: 60.0,
                dz: 20.0,
            },
            loc,
        )
        .expect("stock"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog entry");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(
        &world,
        SetWcsOrigin::new(
            &world,
            Location {
                pos: Point3::ZERO,
                rot: IDENTITY_Q,
            },
        )
        .expect("wcs"),
    );
    world
}

fn program(body: &[&str]) -> String {
    let mut lines = vec!["G21 G17 G90 G94 G54".to_string(), "T1 M6".to_string()];
    lines.extend(body.iter().map(|s| (*s).to_string()));
    lines.push("M30".to_string());
    lines.join("\n")
}

fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("missing {needle}"))
        + 1
}

fn run(text: &str) -> NcSimReport {
    run_in(text, camcraft_gcode::Dialect::default())
}

fn run_in(text: &str, dialect: camcraft_gcode::Dialect) -> NcSimReport {
    let mut parse = ParseOptions { dialect, ..ParseOptions::default() };
    parse.dialect.initial_position = Point3::new(-34.0, 0.0, 40.0);
    let opts = NcSimOptions {
        initial_position_known: true,
        target: Some(Vec::new()),
        fixtures: Some(Vec::new()),
        ..Default::default()
    };
    simulate_nc_text(&stock_world(), text, &parse, &opts).expect("simulates")
}

fn spindle_lines(r: &NcSimReport) -> Vec<usize> {
    r.findings
        .iter()
        .filter(|f| f.message.to_ascii_lowercase().contains("spindle"))
        .map(|f| f.line)
        .collect()
}

fn assert_cut(text: &str, hits: &[&str], clear: &[&str]) {
    let r = run(text);
    let lines = spindle_lines(&r);
    for n in hits {
        let line = line_of(text, n);
        assert!(
            lines.contains(&line),
            "line {line} ({n}) is a stopped-spindle cut: {lines:?} {:?}",
            r.findings
        );
    }
    for n in clear {
        let line = line_of(text, n);
        assert!(
            !lines.contains(&line),
            "line {line} ({n}) does not cut stock: {lines:?} {:?}",
            r.findings
        );
    }
}

const CUT: &[&str] = &["G0 X-34 Y0 Z25", "G1 Z19 F300", "G1 X34 F600", "G0 Z25"];

#[test]
fn a_cut_with_the_spindle_turning_stays_clean() {
    let mut body = vec!["S8000 M3"];
    body.extend(CUT);
    let r = run(&program(&body));
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert!(spindle_lines(&r).is_empty());
}

#[test]
fn a_feed_above_the_stock_with_the_spindle_stopped_stays_clean() {
    let text = program(&["G0 X-34 Y0 Z25", "G1 X34 Z25 F600", "G0 Z30"]);
    let r = run(&text);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
}

#[test]
fn a_cut_with_no_spindle_word_is_a_finding_on_the_cut_line() {
    // The 4 mm tool at X-34 stands clear of the stock (X-30 to X30). The plunge cuts nothing.
    // The feed across X cuts the stock.
    let text = program(CUT);
    assert_cut(&text, &["G1 X34"], &["G1 Z19"]);
}

#[test]
fn a_cut_after_m5_is_a_finding_on_the_cut_line() {
    let mut body = vec!["S8000 M3", "M5"];
    body.extend(CUT);
    let text = program(&body);
    assert_cut(&text, &["G1 X34"], &["G1 Z19"]);
}

/// RS-274/NGC §3.7.3: the spindle is stopped after a tool change.
#[test]
fn a_cut_after_a_tool_change_with_no_new_spindle_word_is_a_finding() {
    let mut lines = vec!["G21 G17 G90 G94 G54", "S8000 M3", "T1 M6"];
    lines.extend(CUT);
    lines.push("M30");
    let text = lines.join("\n");
    assert_cut(&text, &["G1 X34"], &["G1 Z19"]);
}

/// Review of #7979: a cut thinner than the stock grid is not a silent pass.
#[test]
fn a_side_cut_thinner_than_the_stock_grid_is_named_not_judged() {
    // 0.05 mm of the 4 mm tool in the stock (its side is at Y30).
    let text = program(&["G0 X-34 Y31.95 Z25", "G1 Z10 F300", "G1 X34 F600", "G0 Z25"]);
    let r = run(&text);
    let line = line_of(&text, "G1 X34");
    let named = format!("line {line}:");
    assert!(
        r.notes.iter().any(|n| n.starts_with(&named) && n.contains("spindle") && n.contains("not judged")),
        "{:?} {:?}",
        r.notes,
        r.findings
    );
}

#[test]
fn a_drill_cycle_with_the_spindle_stopped_is_a_finding_on_the_cycle_line() {
    let text = program(&["G0 X0 Y0 Z25", "G81 X0 Y0 Z10 R22 F100", "G80", "G0 Z25"]);
    assert_cut(&text, &["G81"], &[]);
}

#[test]
fn an_arc_with_the_spindle_stopped_is_a_finding_on_the_arc_line() {
    // "G2" is a prefix of "G21", so the arc needle is the whole arc word.
    let text = program(&[
        "G0 X-20 Y0 Z25",
        "G1 Z19 F300",
        "G2 X20 Y0 I20 J0 F600",
        "G0 Z25",
    ]);
    assert_cut(&text, &["G1 Z19", "G2 X20"], &[]);
}

/// #8015: a Haas tap ("The canned cycle starts and stops the spindle as needed", Haas
/// AP-602 X1, G84, p. 2) with a stated speed is not a stopped-spindle cut, and the cut
/// after it is. With no `S` word, `S0`, a `G74` or another control, the tap is a finding.
#[test]
fn a_haas_tap_with_a_speed_starts_the_spindle_and_no_other_tap_does() {
    let tap = |speed: &str, word: &str| {
        let mut body = vec![speed, "G0 X0 Y0 Z25"];
        let cycle = format!("{word} X0 Y0 Z10 R22 F500");
        body.push(&cycle);
        body.extend(["G80", "G0 X-34 Y0 Z25", "G1 Z19 F300", "G1 X34 F600", "G0 Z25"]);
        program(&body)
    };
    let haas = camcraft_gcode::Dialect::haas;
    let text = tap("S500", "G84");
    let lines = spindle_lines(&run_in(&text, haas()));
    assert!(!lines.contains(&line_of(&text, "G84")), "{lines:?}");
    assert!(lines.contains(&line_of(&text, "G1 X34")), "{lines:?}");
    for (speed, word, dialect) in [
        ("G4 P1.", "G84", haas()),
        ("S0", "G84", haas()),
        ("S500", "G74", haas()),
        ("S500", "G84", camcraft_gcode::Dialect::fanuc()),
    ] {
        let text = tap(speed, word);
        let lines = spindle_lines(&run_in(&text, dialect));
        assert!(lines.contains(&line_of(&text, word)), "{speed} {word}: {lines:?}");
    }
}
