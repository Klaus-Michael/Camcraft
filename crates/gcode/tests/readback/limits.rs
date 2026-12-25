//! Tests of the bounds of one read-back: the line cap before the parse, the work cap, the cancel probe,
//! determinism, a plan that disagrees with its operation data, and the time of a long and an arc-heavy program.

use std::time::Instant;

use camcraft_cl::cl::{Move, MoveKind, Toolpath};
use camcraft_cl::geo2d::Point2;
use camcraft_cl::geometry::Point3;
use camcraft_gcode::readback::{check, plan_op, Cancelled, Limits, OpFacts, PlanFrame, RuleId, Status, Unit};
use camcraft_gcode::Dialect;

use super::{assert_clean, fanuc_pocket, has, in_time, mutate, status, Case};

#[test]
fn plan_matcher_does_not_infer_execution_order_from_a_subprograms_source_lines() {
    let nc = "G21 G91\nM98 P1 L2\nM30\nO1\nG0 X1\nM99";
    let case = fanuc_pocket().with_text(nc.into());
    assert!(camcraft_gcode::parse_with(nc, &case.options).is_ok());
    assert!(matches!(status(&case.run(), RuleId::Readable), Status::NotChecked(why) if why.contains("M98")));
    let nc = "G21\n#1=0\nWHILE[#1 LT 2]DO1\n#1=#1+1\nG0 X#1\nEND1\nM30";
    let case = fanuc_pocket().with_text(nc.into());
    assert!(camcraft_gcode::parse_with(nc, &case.options).is_ok());
    assert!(matches!(status(&case.run(), RuleId::Readable), Status::NotChecked(_)));
}

#[test]
fn a_program_over_the_line_cap_is_not_checked_before_the_parse() {
    let case = fanuc_pocket();
    let n = case.text.lines().count();
    let r = case.run_with(Limits { max_lines: 10, ..Limits::DEFAULT });
    assert!(r.findings.is_empty());
    let why = r.unjudged().expect("nothing judged");
    assert!(why.contains(&n.to_string()) && why.contains("10"), "{why}");
    // The cap comes before the parse: a malformed program over the cap is not a readable finding.
    let bad = case.with_text(mutate(&case.text, 15, "Y4.01", "Y"));
    assert!(bad.run_with(Limits { max_lines: 10, ..Limits::DEFAULT }).findings.is_empty());
}

#[test]
fn a_program_over_the_work_cap_is_not_checked_and_keeps_its_findings() {
    let tight = Limits { max_work: 50, ..Limits::DEFAULT };
    let case = fanuc_pocket();
    let deep = case.with_text(mutate(&case.text, 15, "Z-2.", "Z-2.5")).run_with(tight);
    assert!(has(&deep, RuleId::PlanMatch, 15), "{:#?}", deep.findings);
    assert!(deep.blocks_post());
    let clean = case.run_with(tight);
    assert!(clean.findings.is_empty() && clean.passed());
    for rule in [RuleId::PlanMatch, RuleId::Coverage] {
        match status(&clean, rule) {
            Status::NotChecked(why) => assert!(why.starts_with("read-back stopped at its work limit"), "{why}"),
            other => panic!("{rule:?} is {other:?}"),
        }
    }
    assert_eq!(status(&clean, RuleId::Readable), Status::Pass);
}

#[test]
fn cancel_returns_cancelled_and_no_report() {
    let case = fanuc_pocket();
    let got = check(&case.input(Limits::DEFAULT), &|| true);
    assert!(matches!(got, Err(Cancelled { done: 0, .. })), "{got:?}");
}

#[test]
fn the_same_program_gives_the_same_report_twice() {
    let tight = Limits { max_work: 2_000, ..Limits::DEFAULT };
    let case = fanuc_pocket();
    let text = mutate(&case.text, 15, "Z-2.", "Z-2.5");
    let mutated = case.with_text(text);
    assert_eq!(mutated.run_with(tight), mutated.run_with(tight));
    assert_eq!(mutated.run(), mutated.run());
}

#[test]
fn a_plan_and_context_of_different_lengths_are_not_checked() {
    let mut case = fanuc_pocket();
    case.ops.clear();
    let r = case.run();
    assert!(r.findings.is_empty() && r.passed());
    assert!(r.unjudged().is_some_and(|w| w.contains("do not agree")));
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn facts() -> OpFacts<'static> {
    OpFacts { name: "Long", tool_number: 1, clearance_z: 5.0, retract_z: 5.0, work_offset: Some(1) }
}

const HEAD: &str = "%\nO0004\nG21\nG90 G17 G94 G54\nT01 M6\nG43 H01\nG00 Z5.\nG00 X0. Y0.\nG01 Z-1. F100.\n";

/// 50,000 straight lines: X alternates 0 and 40, Y steps 0.01 mm.
fn long_case() -> Case {
    let mut text = HEAD.to_string();
    let mut moves = vec![Move::new(MoveKind::Plunge, p(0.0, 0.0, 5.0), p(0.0, 0.0, -1.0), Some(100.0))];
    let mut last = p(0.0, 0.0, -1.0);
    for i in 1..=50_000u32 {
        let x = if i % 2 == 1 { 40.0 } else { 0.0 };
        let y = f64::from(i / 2) * 0.01;
        text.push_str(&format!("G01 X{x:.3} Y{y:.3} F500.\n"));
        let next = p(x, y, -1.0);
        moves.push(Move::new(MoveKind::Feed, last, next, Some(500.0)));
        last = next;
    }
    text.push_str("M30\n%\n");
    let plan = plan_op(&Toolpath::new(moves), &facts(), &PlanFrame::IDENTITY).expect("plans");
    Case::new(&text, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

/// 20,000 clockwise arcs of radius 50 over a chord of 50 mm (60 degrees, about 60 chords of 0.002 mm
/// sagitta each), alternately over and under their chord, joined by steps of 0.02 mm in Y.
/// Centre words I25 J-43.301 (over) and I-25 J43.301 (under): both radii sqrt(25^2 + 43.301^2).
fn arc_case() -> Case {
    arc_case_n(20_000)
}

fn arc_case_n(n: u32) -> Case {
    let mut text = HEAD.replace("G00 X0. Y0.", "G00 X-25. Y0.");
    let mut moves = vec![Move::new(MoveKind::Plunge, p(-25.0, 0.0, 5.0), p(-25.0, 0.0, -1.0), Some(100.0))];
    let mut last = p(-25.0, 0.0, -1.0);
    for i in 0..n {
        let y = f64::from(i) * 0.02;
        let over = i % 2 == 0;
        let (x, i_word, j_word) = if over { (25.0, 25.0, -43.301) } else { (-25.0, -25.0, 43.301) };
        text.push_str(&format!("G02 X{x:.3} Y{y:.3} I{i_word:.3} J{j_word:.3} F500.\n"));
        let centre = Point2::new(last.x + i_word, last.y + j_word);
        let next = p(x, y, -1.0);
        moves.push(Move::new(MoveKind::Feed, last, next, Some(500.0)).with_arc(centre, false));
        last = next;
        if i + 1 < n {
            let step = p(x, y + 0.02, -1.0);
            text.push_str(&format!("G01 X{x:.3} Y{:.3}\n", y + 0.02));
            moves.push(Move::new(MoveKind::Feed, last, step, Some(500.0)));
            last = step;
        }
    }
    text.push_str("M30\n%\n");
    let plan = plan_op(&Toolpath::new(moves), &facts(), &PlanFrame::IDENTITY).expect("plans");
    Case::new(&text, Dialect::fanuc(), Unit::Millimeters, vec![plan])
}

#[test]
fn a_long_program_finishes_in_time() {
    let case = long_case();
    let ms = in_time(move || {
        let t = Instant::now();
        assert_clean(&case.run());
        t.elapsed().as_millis()
    });
    println!("50,000 straight lines read back in {ms} ms");
}

#[test]
fn an_arc_heavy_program_finishes_in_time() {
    let case = arc_case();
    let ms = in_time(move || {
        let t = Instant::now();
        assert_clean(&case.run());
        t.elapsed().as_millis()
    });
    println!("20,000 arcs of radius 50 read back in {ms} ms");
}
