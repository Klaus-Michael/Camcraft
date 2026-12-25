//! Local O programs (#2225). Provenance: FANUC B-64304EN/03 §13.3 and
//! the execution limits of #2225. Programs and expected paths written by hand.

use super::parse_in_time;
use camcraft_gcode::{Dialect, ParseOptions, parse_with_move_limit};

fn fanuc() -> ParseOptions {
    ParseOptions { dialect: Dialect::fanuc(), ..Default::default() }
}

const NESTED: &str = "\
%
O100
G21 G90 G0 X1
N10 M98 P0200 L2
Y3
M30
O200
G91 G1 X2 F60
M98 P300
M99
O300
Y1
M99
%";

#[test]
fn nested_calls_preserve_modal_state_and_map_repeated_moves_to_their_source() {
    let expanded = "O100\nG21 G90 G0 X1\nG91 G1 X2 F60\nY1\nG91 G1 X2 F60\nY1\nY3\nM30";
    let p = parse_in_time(NESTED, &fanuc()).unwrap();
    let straight = parse_in_time(expanded, &fanuc()).unwrap();
    assert_eq!(p, parse_with_move_limit(NESTED, &fanuc(), 6).unwrap());
    assert_eq!(p.program_number, Some(100));
    assert_eq!(p.ended, straight.ended);
    assert_eq!(p.final_modal, straight.final_modal);
    assert_eq!(p.sections.len(), 1);
    assert_eq!(p.sections[0].toolpath, straight.sections[0].toolpath);
    let lines = [3, 8, 12, 8, 12, 5];
    assert_eq!(p.sections[0].move_lines, lines);
    for (i, line) in lines.into_iter().enumerate() {
        assert_eq!(p.line_map.line_for(0, i), Some(line));
    }
    assert_eq!(p.line_map.moves_on_line(12).collect::<Vec<_>>(), [(0, 2), (0, 4)]);
    let end = p.sections[0].toolpath.moves[5].to;
    assert_eq!((end.x, end.y), (5.0, 5.0));
}

#[test]
fn definitions_are_not_inline_and_calls_can_target_an_earlier_definition() {
    let nc = "G21 G91\nm098 p3\nM2\nO1\nG0 X90\nM99\nO2\nG0 X1\nM99\nO3\nM98 P2 L2\nM99";
    let p = parse_in_time(nc, &fanuc()).unwrap();
    assert_eq!(p.program_number, None);
    assert_eq!(p.sections[0].move_lines, [8, 8]);
    assert_eq!(p.sections[0].toolpath.moves[1].to.x, 2.0);
}

#[test]
fn subprogram_tool_change_and_passive_events_stay_in_execution_order() {
    let nc = "G21 G90\nT1 M6\nG0 Z20\nM98 P2\nX5\nM10\nM30\nO2\nT2 M6\nM11\nG0 X3\nM99";
    let options = ParseOptions { passive_m: vec![10, 11], ..fanuc() };
    let p = parse_in_time(nc, &options).unwrap();
    assert_eq!(p.sections.len(), 2);
    assert_eq!(p.sections[0].tool_number, Some(1));
    assert_eq!(p.sections[1].tool_number, Some(2));
    assert_eq!(p.sections[1].move_lines, [11, 5]);
    assert_eq!(p.passive_m.iter().map(|m| m.line).collect::<Vec<_>>(), [10, 6]);
}

#[test]
fn tenth_call_level_is_reachable_and_the_eleventh_is_refused() {
    let mut nc = String::from("G21\nM98 P1\nM30\n");
    for i in 1..10 {
        nc.push_str(&format!("O{i}\nM98 P{}\nM99\n", i + 1));
    }
    let ok = format!("{nc}O10\nG0 X5\nM99");
    let p = parse_in_time(&ok, &fanuc()).unwrap();
    assert_eq!(p.sections[0].move_lines, [32]);
    let deep = format!("{nc}O10\nM98 P11\nM99\nO11\nM99");
    let e = parse_in_time(&deep, &fanuc()).unwrap_err();
    assert_eq!(e.line(), 32);
    assert!(e.to_string().contains("10 call levels"));
}

#[test]
fn repetition_charges_caller_move_budget_and_preserves_cycle_budget() {
    let e = parse_with_move_limit(NESTED, &fanuc(), 4).unwrap_err();
    assert_eq!(e.line(), 12);
    assert!(e.to_string().contains("4-move"));
    let nc = "G21 G90 G0 Z5\nM98 P1\nM30\nO1\nG81 X5 Z-2 R1 F100\nG80\nM99";
    let e = parse_with_move_limit(nc, &fanuc(), 2).unwrap_err();
    assert_eq!(e.line(), 5);
    assert!(e.to_string().contains("2-move"));
}

#[test]
fn no_motion_still_charges_the_step_budget() {
    let nc = "M98 P1 L100000\nM30\nO1\nM99";
    let e = parse_in_time(nc, &fanuc()).unwrap_err();
    assert_eq!(e.line(), 4);
    assert!(e.to_string().contains("100000-step"));
}

#[test]
fn mutual_recursion_stops_at_the_call() {
    let nc = "M98 P1\nM30\nO1\nM98 P2\nM99\nO2\nM98 P1\nM99";
    let e = parse_in_time(nc, &fanuc()).unwrap_err();
    assert_eq!(e.line(), 7);
    assert!(e.to_string().contains("recursive"));
}

#[test]
fn malformed_calls_and_ambiguous_numbers_do_not_move() {
    for call in [
        "M98",
        "M98 P0",
        "M98 P1.2",
        "M98 P1 L-1",
        "M98 P1 L0",
        "M98 P1 L2.",
        "M98 P1 P2",
        "M98 P1 L2 L3",
        "M98 P1 X5",
        "M98 P1 M99",
        "M98 M98 P1",
        "M98 P50001",
        "M98 P1 L4294967296",
    ] {
        let nc = format!("G21\n{call}\nM30\nO1\nM99");
        let e = parse_in_time(&nc, &fanuc()).unwrap_err();
        assert_eq!(e.line(), 2, "{call}: {e}");
    }
}

#[test]
fn missing_targets_bad_definitions_and_body_errors_name_the_original_line() {
    for (nc, line, why) in [
        ("G21\nM98 P2\nM30\nO1\nM99", 2, "O2"),
        ("M98 P1\nM30\nO1\nM99\nO1\nM99", 5, "duplicate"),
        ("O1\nM98 P1\nM30\nO1\nM99", 4, "duplicate"),
        ("M98 P1\nM30\nO1\nG21", 3, "missing M99"),
        ("M98 P1\nO1\nM99", 2, "M2/M30"),
        ("M98 P1\nM30\nO1\nM30", 4, "M99"),
        ("M98 P1\nM30\nO1\nM99 P40", 4, "M99"),
        ("M98 P1\nM30\nO1\nM99\nG0 X5", 5, "O program"),
        ("G21\nM98 P1\nM30\nO1\nG999\nM99", 5, "G999"),
        ("M98 P1\nM30\nO1\nG0 X5\nM99", 4, "unit"),
        ("M99", 1, "M99"),
    ] {
        let e = parse_in_time(nc, &fanuc()).unwrap_err();
        assert_eq!(e.line(), line, "{nc}: {e}");
        assert!(e.to_string().contains(why), "{nc}: {e}");
    }
}

#[test]
fn other_presets_keep_their_refusal_and_comments_do_not_call() {
    for dialect in [
        Dialect::rs274(),
        Dialect::linuxcnc(),
        Dialect::haas(),
        Dialect::grblhal(),
        Dialect::tinyg(),
        Dialect::tormach(),
        Dialect::carvera(),
    ] {
        let opts = ParseOptions { dialect, ..Default::default() };
        let e = parse_in_time(NESTED, &opts).unwrap_err();
        assert_eq!(e.line(), 4);
        assert!(e.to_string().contains("M98"));
    }
    let nc = "(M98 P10)\nG21 G0 X1 ; M99\nM30";
    assert_eq!(parse_in_time(nc, &fanuc()).unwrap().sections[0].move_lines, [2]);
}
