//! One table test per check kind of `Check`, each with a program that fires and one that does
//! not (#7596, review of #6899). A check that stops firing turns its row red. Our own programs.

use camcraft_nclint::{RuleSet, lint};

/// The lines that the one rule `check` reports on `program`.
fn lines(top: &str, check: &str, program: &str) -> Vec<usize> {
    let json = format!(
        r#"{{"control":"test","title":"Test",{top}"rule":[{{"id":"T-1","fact":"x","source":{{"doc":"D","page":1}},{check}}}]}}"#
    );
    let set = RuleSet::from_json(&json).unwrap_or_else(|e| panic!("{check}: {e}"));
    lint(program, &set).iter().map(|f| f.line).collect()
}

/// (kind, set-level keys, check keys, program that fires, lines, program that does not).
type Row = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [usize],
    &'static str,
);

const HEIDENHAIN: &str = r#""dialect":"heidenhain_iso","#;

const ROWS: &[Row] = &[
    (
        "decimal_point",
        "",
        r#""kind":"decimal_point","words":["X"]"#,
        "G01 X5\n",
        &[1],
        "G01 X5.\nG01 X0\n",
    ),
    (
        "requires_word",
        "",
        r#""kind":"requires_word","triggers":["G83"],"any_of":["Q"]"#,
        "G83 Z-5.\n",
        &[1],
        "G83 Z-5. Q1.\n",
    ),
    (
        "words_together",
        "",
        r#""kind":"words_together","triggers":["G02"],"first":["R"],"second":["I"]"#,
        "G02 X1. R1. I1.\n",
        &[1],
        "G02 X1. R1.\n",
    ),
    (
        "word_range",
        "",
        r#""kind":"word_range","word":"S","min":10,"max":100"#,
        "S5\nS101\n",
        &[1, 2],
        "S10\nS100\nS50\n",
    ),
    (
        "word_range_integer",
        "",
        r#""kind":"word_range","word":"S","min":0,"integer":true"#,
        "S5.5\nS-1\n",
        &[1, 2],
        "S5\nS99999\n",
    ),
    (
        "max_per_block",
        "",
        r#""kind":"max_per_block","letter":"M","max":1"#,
        "M3 M8\n",
        &[1],
        "M3\nM8\n",
    ),
    (
        "same_group",
        "",
        r#""kind":"same_group","groups":[["G90","G91"]]"#,
        "G90 G91\n",
        &[1],
        "G90\nG91\n",
    ),
    (
        "forbidden_while_canned_cycle",
        "",
        r#""kind":"forbidden_while","codes":["G28"],"state":"canned_cycle""#,
        "G81 Z-1. R1.\nG28\n",
        &[2],
        "G81 Z-1. R1.\nG80\nG28\n",
    ),
    (
        "cycle_return_r",
        "",
        r#""kind":"cycle_return_r","cycles":["G81"]"#,
        "G99\nG81 Z-1. R1.\n",
        &[2],
        "G98\nG81 Z-1. R1.\n",
    ),
    (
        "allowed_codes",
        "",
        r#""kind":"allowed_codes","letters":["G"],"codes":["G00","G01"]"#,
        "G01 X1.\nG05\n",
        &[2],
        "G00 X1.\nG01 X2.\n",
    ),
    (
        "only_g_code",
        "",
        r#""kind":"only_g_code","codes":["G28"]"#,
        "G28 G91 Z0.\n",
        &[1],
        "G28 Z0.\n",
    ),
    (
        "full_circle_r",
        "",
        r#""kind":"full_circle_r""#,
        "G00 X0. Y0.\nG02 X0. Y0. R5.\n",
        &[2],
        "G00 X0. Y0.\nG02 X10. Y0. R5.\n",
    ),
    (
        "word_format",
        "",
        r#""kind":"word_format""#,
        "G01 X\nG01 X1.2.3\n",
        &[1, 2],
        "G01 X1.\n",
    ),
    (
        "axis_after_cancel",
        "",
        r#""kind":"axis_after_cancel","exempt":["G28"]"#,
        "G81 Z-1. R1.\nG80\nX5.\n",
        &[3],
        "G81 Z-1. R1.\nG80\nG28 X5.\nG01 X5.\n",
    ),
    (
        "program_frame",
        HEIDENHAIN,
        r#""kind":"program_frame""#,
        "%P G71 *\nN10 G01 X1. *\n",
        &[2],
        "%P G71 *\nN10 G01 X1. *\nN99999999 %P G71 *\n",
    ),
    (
        "param_range",
        HEIDENHAIN,
        r#""kind":"param_range","letter":"Q","param":201,"min":-10,"max":0"#,
        "N10 G200 Q201=5 *\nN20 G200 Q201=-11 *\n",
        &[1, 2],
        "N10 G200 Q201=-5 *\nN20 G200 Q201=0 *\n",
    ),
    (
        "program_end",
        "",
        r#""kind":"program_end","codes":["M30"]"#,
        "G01 X1.\n",
        &[1],
        "G01 X1.\nM30\n",
    ),
];

#[test]
fn every_check_kind_fires_on_its_program_and_not_on_the_clean_one() {
    for (name, top, check, bad, want, good) in ROWS {
        assert_eq!(lines(top, check, bad), *want, "{name}: the bad program");
        assert_eq!(
            lines(top, check, good),
            [] as [usize; 0],
            "{name}: the clean one"
        );
    }
}

const COMP: &str = r#""kind":"forbidden_while","codes":["G28"],"state":"cutter_comp""#;
const COMP_SAME: &str =
    r#""kind":"forbidden_while","codes":["G28"],"state":"cutter_comp","same_block":true"#;

#[test]
fn cutter_comp_forbids_a_code_while_g41_is_on_and_not_after_g40_or_in_the_setter_block() {
    // The code while G41 is on is a finding, the same code after G40 is not.
    assert_eq!(lines("", COMP, "G41 D1\nG01 X1.\nG28\n"), [3]);
    assert_eq!(
        lines("", COMP, "G41 D1\nG01 X1.\nG40\nG28\n"),
        [] as [usize; 0]
    );
    assert_eq!(lines("", COMP, "G42 D1\nG28\n"), [2]);
    // The code in the block that cancels is not forbidden.
    assert_eq!(lines("", COMP, "G41 D1\nG40 G28\n"), [] as [usize; 0]);
    // Never on: no finding.
    assert_eq!(lines("", COMP, "G01 X1.\nG28\n"), [] as [usize; 0]);
    // The setter's own block: `G41 G01` has no finding from its own state, `G41 G28` has
    // one with `same_block` and none without.
    assert_eq!(lines("", COMP_SAME, "G41 G01 X1. D1\n"), [] as [usize; 0]);
    assert_eq!(lines("", COMP_SAME, "G41 G28 D1\n"), [1]);
    // A setter in the forbidden list is not forbidden by its own state: `G41` alone is "on twice".
    let setters =
        r#""kind":"forbidden_while","codes":["G41","G42"],"state":"cutter_comp","same_block":true"#;
    assert_eq!(lines("", setters, "G41 D1\n"), [] as [usize; 0]);
    assert_eq!(lines("", setters, "G41 D1\nG42 D1\n"), [2]);
    assert_eq!(lines("", COMP, "G41 G28 D1\n"), [] as [usize; 0]);
}

#[test]
fn axis_words_after_g80_need_a_new_motion_code_and_a_new_motion_clears_the_flag() {
    let check = r#""kind":"axis_after_cancel","exempt":[]"#;
    // After G80: axis words alone are a finding; a new motion code in the block is not.
    assert_eq!(lines("", check, "G81 Z-1. R1.\nG80\nX5.\nG01 X6.\n"), [3]);
    // After a new motion code the flag is gone: bare axis words are modal again.
    assert_eq!(
        lines("", check, "G81 Z-1. R1.\nG80\nG01 X5.\nX6.\n"),
        [] as [usize; 0]
    );
    // Without a G80 there is nothing to cancel.
    assert_eq!(lines("", check, "G01 X5.\nX6.\n"), [] as [usize; 0]);
}

#[test]
fn a_word_range_bound_is_inclusive_and_an_open_maximum_has_no_upper_limit() {
    let check = r#""kind":"word_range","word":"S","min":10,"max":100"#;
    assert_eq!(lines("", check, "S9\nS10\nS100\nS101\n"), [1, 4]);
    let open = r#""kind":"word_range","word":"S","min":10"#;
    assert_eq!(lines("", open, "S9\nS100000\n"), [1]);
}

#[test]
fn a_continuation_line_joins_the_block_before_it_for_the_rules() {
    // `G83 Z-5.` needs Q; the Q on the `$` line belongs to the same block.
    let top = r#""continuation":"$","#;
    let check = r#""kind":"requires_word","triggers":["G83"],"any_of":["Q"]"#;
    assert_eq!(
        lines(top, check, "G83 Z-5.\n\n$ Q1.\nM30\n"),
        [] as [usize; 0]
    );
    assert_eq!(lines(top, check, "G83 Z-5.\nM30\n"), [1]);
    // Without the mark set the `$` line is a block of its own.
    assert_eq!(lines("", check, "G83 Z-5.\n$ Q1.\nM30\n"), [1]);
}
