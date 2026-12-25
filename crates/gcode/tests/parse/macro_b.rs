//! FANUC Macro B (#2225). Handwritten programs and straight-line oracles.
//! Provenance: B-64304EN/02 §14. Gate map: camcraft_gcode::{subprogram, interp}.

use super::parse_in_time;
use camcraft_gcode::{Dialect, ParseOptions, parse_with_move_limit};

fn fanuc() -> ParseOptions {
    ParseOptions { dialect: Dialect::fanuc(), ..Default::default() }
}

fn equivalent(program: &str, expanded: &str, lines: &[usize]) {
    let p = parse_in_time(program, &fanuc()).unwrap();
    let expected = parse_in_time(expanded, &fanuc()).unwrap();
    assert_eq!(p, parse_with_move_limit(program, &fanuc(), lines.len()).unwrap());
    assert_eq!(p.ended, expected.ended);
    assert_eq!(p.final_modal, expected.final_modal);
    assert_eq!(p.sections.len(), 1);
    assert_eq!(p.sections[0].toolpath, expected.sections[0].toolpath);
    assert_eq!(p.sections[0].move_lines, lines);
    for (i, &line) in lines.iter().enumerate() {
        assert_eq!(p.line_map.line_for(0, i), Some(line));
    }
}

fn refused(program: &str, line: usize, why: &str) {
    let e = parse_in_time(program, &fanuc()).unwrap_err();
    assert_eq!(e.line(), line, "{program}: {e}");
    assert!(e.to_string().contains(why), "{program}: {e}");
}

#[test]
fn nested_loops_recompute_addresses_and_map_each_visit() {
    let nc = "\
%
O0123
G21 G90
#100 = 1
WHILE [#100 LE 2] DO1
  #101=0
  while[#101 lt 2]do2
    G0X[#100*10+#101]Y-#100
    #101=#101+1
  END2
  #100=#100+1
END1
M30
%";
    equivalent(nc, "G21 G90 G0 X10 Y-1\nX11\nX20 Y-2\nX21\nM30", &[8; 4]);
    let e = parse_with_move_limit(nc, &fanuc(), 3).unwrap_err();
    assert_eq!(e.line(), 8);
}

#[test]
fn two_drilling_calls_keep_the_cycle_line_and_the_callers_move_limit() {
    let nc = "\
G21 G90 G0 Z5
#100=1
WHILE[#100 LE 2]DO1
G65 P9001 X[#100*10] Z[-#100] F100.
#100=#100+1
END1
M30
O9001
G81 X#24 Z#26 R1 F#9
G80
M99";
    let plain = "G21 G90 G0 Z5\nG81 X10 Z-1 R1 F100\nG80\nG81 X20 Z-2 R1 F100\nG80\nM30";
    let p = parse_in_time(nc, &fanuc()).unwrap();
    let expected = parse_in_time(plain, &fanuc()).unwrap();
    assert_eq!(p.sections[0].toolpath, expected.sections[0].toolpath);
    assert_eq!(p.final_modal, expected.final_modal);
    let lines = &p.sections[0].move_lines;
    assert_eq!(lines[0], 1);
    assert!(lines.len() > 5 && lines[1..].iter().all(|&line| line == 9));
    let e = parse_with_move_limit(nc, &fanuc(), 2).unwrap_err();
    assert_eq!(e.line(), 9);
    assert!(e.to_string().contains("2-move"));
}

#[test]
fn captures_backward_targets_before_first_control_block() {
    let nc = "G21 G91\n#1=0\nN10 G0 X1\n#1=#1+1\nIF[#1 LT 3]GOTO10\nGOTO30\nN20 #3000=7\nN30\nM2";
    equivalent(nc, "G21 G91\nG0 X1\nX1\nX1\nM2", &[3; 3]);
    refused("G21\nN10 G0 X1\nGOTO10", 3, "100000-step");
}

#[test]
fn g65_saves_locals_m98_shares_them_and_labels_are_program_local() {
    let nc = "\
G21 G90
#1=9
#100=0
N1 G65 P40 A[#1-7] X5. Y6. Z7.
G0 X#1 Y#100
M30
O40
N1 M98 P50
G65 P60 A#1
G0 X#1 Y#25 Z#26
M99
O50
#1=#1+1
#100=#24
M99
O60
#1=#1+10
GOTO1
#3000=8
N1 G0 X#1
M99";
    equivalent(nc, "G21 G90 G0 X13\nX3 Y6 Z7\nX9 Y5\nM30", &[20, 10, 5]);
}

#[test]
fn argument_list_one_and_common_values_follow_execution() {
    let nc = "G21\n#500=0\nG65 P9 L2 I1 J2 K3 D4 E5 F6 H7 M8 Q9 R10 S11 T12 U13 V14 W15 X16 Y17 Z18\nM30\nO9\n\
              #500=#500+1\nG0 X[#4+#5+#6+#7+#8+#9] Y[#11+#13+#17+#18+#19+#20] Z[#21+#22+#23+#24+#25+#26+#500]\nM99";
    equivalent(nc, "G21 G0 X21 Y57 Z94\nZ95\nM30", &[7, 7]);
}

#[test]
fn assignments_comparisons_and_indirection_use_expression_precedence() {
    let nc = "\
G21
#1=100
#[#1+1]=ABS[-3]*2+8/4
IF[#[101]EQ8]THEN#2=1
IF[#2 NE 0] THEN #2=#2--2
IF[#2 GE 3] THEN #2=[#2+1]*2
IF[#2 GT 8] THEN #2=#999
G1 X#[#1+1] Y[-#2] F[50*2] (ignore #3000=1) ; #3000=2
M30";
    equivalent(nc, "G21 G1 X8 Y-8 F100\nM30", &[8]);
}

#[test]
fn refuses_missing_targets_vacant_reads_alarms_and_bad_arithmetic_at_source() {
    for (nc, line, why) in [
        ("G21\nG0 X#101", 2, "vacant variable #101"),
        ("#1=1\nG65 P2\nM30\nO2\n#100=#1\nM99", 5, "vacant variable #1"),
        ("#1=1\nIF [#1 EQ 1] THEN #3000=42 (FAULT)", 2, "#3000 alarm 42"),
        ("G65 P123\nM30", 1, "O123"),
        ("GOTO20\nM30\nO1\nN20 M99", 1, "N20"),
        ("#1=0\nN10\nN10 M30", 3, "duplicate N10"),
        ("IF [1 EQ 2] GOTO99", 1, "N99"),
        ("#1=0\n#2=1/#1", 2, "division by zero"),
        ("#1=#[1.5]", 1, "variable number"),
        ("#0=1", 1, "#0"),
        ("#1=#5221", 1, "#5221"),
        ("#1=2\nG0 X[#1+3", 2, "]"),
        ("#1=2\nX#1.2", 2, "address"),
        ("#1=2\n#2=1(ignored)2", 2, "unexpected"),
        ("#1=2\nG#1 X2", 2, "computed"),
        ("G65 P1 A1 A2", 1, "duplicate"),
        ("G65 P1 K1 J1", 1, "ordered"),
        ("G65 P1\nM30\nO1\nM98 P1\nM99", 4, "recursive"),
        ("G65 P1\nM30\nO1\nG65 P2\nM99\nO2\nG65 P3\nM99\nO3\nG65 P4\nM99\nO4\nG65 P5\nM99\nO5\nM99", 13, "four"),
    ] {
        refused(nc, line, why);
    }
}

#[test]
fn malformed_loops_and_unbounded_work_fail_even_without_motion() {
    refused("WHILE[1 EQ 1]DO1\nEND1", 1, "100000-step");
    refused("N1 GOTO1", 1, "100000-step");
    refused("WHILE[0 EQ 1]DO1\nM30", 1, "missing END1");
    refused("WHILE[1 EQ 1]DO1\nEND2", 2, "DO1");
    refused("WHILE[1 EQ 1]DO1\nWHILE[1 EQ 1]DO1", 2, "DO1");
    refused("WHILE[0 EQ 1]DO4\nEND4", 1, "DO4");
    refused("GOTO2\nWHILE[0 EQ 1]DO1\nN2 #1=1\nEND1", 1, "enters");
    equivalent("G21\nWHILE[1 EQ 1]DO1\nGOTO9\nEND1\nN9 G0 X3\nM30", "G21 G0 X3\nM30", &[5]);
    refused(&format!("#1={}1{}", "[".repeat(500), "]".repeat(500)), 1, "nesting");
    refused(&format!("#1={}1", "-".repeat(5000)), 1, "2048");
    refused(&format!("#1={}*10", "9".repeat(308)), 1, "non-finite");
}

#[test]
fn macro_state_is_per_parse_and_the_preset_is_explicit() {
    let nc = "#1=3\nG21 G0 X#1\nM30";
    for dialect in [Dialect::rs274(), Dialect::haas(), Dialect::linuxcnc()] {
        let options = ParseOptions { dialect, ..Default::default() };
        assert_eq!(parse_in_time(nc, &options).unwrap_err().line(), 1);
    }
    parse_in_time(nc, &fanuc()).unwrap();
    refused("G21 G0 X#1", 1, "vacant");
    equivalent("(#1=3;GOTO10)\nG21 G0 X1 ; [#1]\nM30", "G21 G0 X1\nM30", &[2]);
}
