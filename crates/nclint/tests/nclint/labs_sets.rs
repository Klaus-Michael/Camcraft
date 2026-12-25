//! The 13 rule sets that came in after the fold-in (#8111), and the 828D mill set that
//! changed with them: the counts, the clean and the faulty program of every rule, and sample
//! programs with their exact findings. Our own programs, from the Labs nc-lint tests
//! `generated_545.rs`, `generated_546.rs` and `generated_wave8.rs`; `rule_programs.json` has
//! the `clean` and `fault` programs of the Labs rule specs, one line for each rule.

use camcraft_nclint::{RuleSet, Severity, lint};

/// (control, rules, errors among them), as the Labs decision files give them.
const SETS: [(&str, usize, usize); 14] = [
    ("anilam-5300m", 29, 7),
    ("anilam-6000i", 45, 19),
    ("emco-emcotronic-tm02", 11, 6),
    ("emco-f1-cnc", 19, 5),
    ("emco-winnc-emcotronic-mc", 10, 5),
    ("emco-winnc-fanuc31i-tb", 12, 4),
    ("emco-winnc-sinumerik-operate-tc", 4, 1),
    ("fanuc-16i-18i-ta", 20, 10),
    ("fanuc-21i-ma", 18, 6),
    ("flow-flowcut", 1, 0),
    ("heidenhain-tnc320", 17, 1),
    ("heidenhain-tnc7-basic", 15, 1),
    ("weihong-ncstudio", 11, 4),
    ("sinumerik-828d-mill", 7, 3),
];

fn set(control: &str) -> RuleSet {
    RuleSet::builtin(control).unwrap_or_else(|e| panic!("{control}: {e}"))
}

fn found(control: &str, text: &str) -> Vec<(usize, String)> {
    lint(text, &set(control))
        .into_iter()
        .map(|f| (f.line, f.rule))
        .collect()
}

fn rule_ids(control: &str, text: &str) -> Vec<String> {
    let mut ids: Vec<String> = found(control, text).into_iter().map(|(_, r)| r).collect();
    ids.sort();
    ids
}

/// The frame of a Heidenhain ISO program around the given blocks.
fn framed(blocks: &str) -> String {
    format!("%P1 G71 *\n{blocks}\nN99999999 %P1 G71 *\n")
}

/// A file in `rules/` that `builtin.rs` does not name would ship unseen.
#[test]
fn the_builtin_list_is_the_rules_folder() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("rules");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap_or_else(|e| panic!("{e}")).path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    files.sort();
    let mut listed: Vec<&str> = RuleSet::builtin_controls().collect();
    listed.sort_unstable();
    assert_eq!(listed, files);
}

#[test]
fn rule_and_error_counts_are_those_of_labs() {
    for (control, rules, errors) in SETS {
        let set = set(control);
        assert_eq!(set.rules.len(), rules, "{control}: rules");
        let n = set
            .rules
            .iter()
            .filter(|r| r.severity == Severity::Error)
            .count();
        assert_eq!(n, errors, "{control}: errors");
    }
}

#[test]
fn every_rule_fires_on_its_faulty_program_and_not_on_its_clean_one() {
    let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!("rule_programs.json"))
        .unwrap_or_else(|e| panic!("rule_programs.json: {e}"));
    let text = |row: &serde_json::Value, key: &str| -> String {
        row[key]
            .as_str()
            .unwrap_or_else(|| panic!("no `{key}` in {row}"))
            .to_string()
    };
    for (control, ..) in SETS {
        let set = set(control);
        let of_set: Vec<_> = rows
            .iter()
            .filter(|r| r["control"].as_str() == Some(control))
            .collect();
        let mut named: Vec<String> = of_set.iter().map(|r| text(r, "rule")).collect();
        let mut ids: Vec<String> = set.rules.iter().map(|r| r.id.clone()).collect();
        named.sort();
        ids.sort();
        assert_eq!(named, ids, "{control}: a rule has no program, or two");
        for row in of_set {
            let rule = text(row, "rule");
            let fired = |key: &str| lint(&text(row, key), &set).iter().any(|f| f.rule == rule);
            assert!(!fired("clean"), "{rule} fires on its clean program");
            assert!(fired("fault"), "{rule} does not fire on its faulty program");
        }
    }
}

/// The good lines lint clean; the bad line after them gives exactly the named finding.
#[test]
fn a_sample_program_of_each_control_gives_exactly_the_expected_finding() {
    // (control, good lines, bad line, rule, the end of the program)
    let samples: [(&str, &str, &str, &str, &str); 11] = [
        (
            "anilam-5300m",
            "G90\nG1 X1. F10.\nG81 Z-0.5 R0.1 F5.\nG80\nG41 X2.\nG1 X3.",
            "G28 Z0.",
            "ANILAM-5300M-01",
            "M30\n",
        ),
        (
            "anilam-6000i",
            "G120 X4. Y3. Z0. I0. J0. K-1.\nG1 X1. F10.\nG83 Z-0.5 R0.1 I0.1\nG80\nG41 X2.",
            "M0",
            "ANILAM-6000I-02",
            "M30\n",
        ),
        (
            "emco-emcotronic-tm02",
            "N10 G54 T0101 S1000 M03\nN20 G00 X20. Y0.\nN30 G01 Z-1. F100",
            "N40 G01 X30 Y0.",
            "EMCO-EMCOTRONIC-TM02-06",
            "M30\n",
        ),
        (
            "emco-f1-cnc",
            "N00 G90\nN01 G00 X1000 Y0 Z200\nN02 G01 X2000 Y0 Z-100 F50",
            "N03 G01 X3000 F900",
            "EMCO-F1-CNC-05",
            "M30\n",
        ),
        (
            "emco-winnc-emcotronic-mc",
            "N10 G54 T0101 S1000 M3\nN20 G00 X20. Y0.\nN30 G01 Z-1. F100",
            "N40 G92 G59 X10.",
            "EMCO-WINNC-EMCOTRONIC-MC-04",
            "M30\n",
        ),
        (
            "emco-winnc-fanuc31i-tb",
            "T0101\nG97 S1000 M03\nG00 X22. Z2.\nG42 G01 X20. F0.2",
            "G12.1",
            "EMCO-WINNC-FANUC31I-TB-01",
            "M30\n",
        ),
        (
            "emco-winnc-sinumerik-operate-tc",
            "G54 G90\nG25 S200\nG0 X22 Z2\nG42 G1 X20 F0.2\nG40 G0 X30",
            "G26",
            "EMCO-WINNC-SINUMERIK-OPERATE-TC-04",
            "",
        ),
        (
            "fanuc-16i-18i-ta",
            "O1234\nG53 X0.\nG0 X22. Z2.\nG42 G1 X20. F0.2\nW-5.\nG40 G0 U2.\nG70 P10 Q20",
            "G0 X20. U1.",
            "FANUC-16I-18I-TA-02",
            "",
        ),
        (
            "fanuc-21i-ma",
            "O1234\nG21\nG90 G54\nG00 X0 Y0 S1000 M03\nG43 H1 Z5.\nG81 Z-5. R1. F100.\nG80 M09",
            "M05 M30",
            "FANUC-21I-MA-01",
            "",
        ),
        (
            "flow-flowcut",
            "G20 G90\nG00 X0 Y0\nG41 G01 X1. F10.\nG02 X2. Y1. I0 J1.\nG40",
            "G20 G21",
            "FLOW-FLOWCUT-01",
            "",
        ),
        (
            "weihong-ncstudio",
            "G21 G90 G54\nG00 X0 Y0\nG41 D1 G01 X1. F100\nG17\nG02 X3. Y2. R2.\nG40 G01 X5.",
            "G35 X0 Y0 I5. J0 K0",
            "WEIHONG-NCSTUDIO-06",
            "",
        ),
    ];
    for (control, good, bad, rule, end) in samples {
        let line = good.lines().count() + 1;
        let got = found(control, &format!("{good}\n{bad}\n{end}"));
        assert_eq!(got, [(line, rule.to_string())], "{control}");
    }
}

/// The two Heidenhain sets read ISO programs. A feed word such as FAUTO is not a number and
/// passes the range; a plain number outside the range does not.
#[test]
fn heidenhain_iso_programs_give_exactly_the_expected_finding() {
    let good = "N10 G00 G90 Z+50*\nN20 G200 Q200=+2 Q201=-8 Q206=+60 Q202=+5*\n\
                N30 X+10 Y+10 M99*\nN40 G01 G41 X+20 F200*\nN50 G25 R5*";
    for (c, range) in [
        ("heidenhain-tnc320", "HEIDENHAIN-TNC320-12"),
        ("heidenhain-tnc7-basic", "HEIDENHAIN-TNC7-BASIC-10"),
    ] {
        assert_eq!(found(c, &framed(good)), [], "{c}");
        let bad = format!("{good}\nN60 G200 Q206=+100000*");
        assert_eq!(found(c, &framed(&bad)), [(7, range.to_string())], "{c}");
    }
}

/// M130 is refused with each form of a cycle call, and is fine alone.
#[test]
fn heidenhain_m130_with_a_cycle_call() {
    for (c, rule) in [
        ("heidenhain-tnc320", "HEIDENHAIN-TNC320-02"),
        ("heidenhain-tnc7-basic", "HEIDENHAIN-TNC7-BASIC-02"),
    ] {
        assert_eq!(found(c, &framed("N10 G01 X+5 M130*")), [], "{c}");
        for bad in ["X+5 M130 M99", "X+5 M130 M89", "G79 M130"] {
            assert_eq!(rule_ids(c, &framed(&format!("N10 {bad}*"))), [rule], "{c}");
        }
    }
}

/// The 5300M lets G40 stand alone after an arc (p. 256); the 6000i gives an alarm for it
/// (p. 264), so only the 6000i rule reads the modal arc.
#[test]
fn anilam_g40_after_an_arc() {
    let after = "G41 X1.\nG2 X2. Y1. R1.\nG40\nM30\n";
    assert_eq!(found("anilam-5300m", after), []);
    assert_eq!(rule_ids("anilam-6000i", after), ["ANILAM-6000I-05"]);
    let in_block = "G41 X1.\nG40 G2 X2. Y1. R1.\nM30\n";
    assert_eq!(rule_ids("anilam-5300m", in_block), ["ANILAM-5300M-06"]);
    assert_eq!(rule_ids("anilam-6000i", in_block), ["ANILAM-6000I-05"]);
}

/// G72 alone and G68 alone are legal on the 6000i (G68 alone cancels the rotation, p. 79).
#[test]
fn anilam_cancel_forms_are_clean() {
    for text in ["G68\n", "G72\n", "G68 C45.\nG1 X1. F10.\nG68\n"] {
        assert_eq!(found("anilam-6000i", text), [], "{text}");
    }
}

/// F in the M06 block of the F1 is a switch from 0 to 4 (p. 216), not a feed.
#[test]
fn f1_tool_change_block_is_clean() {
    let text = "N00 M06 D500 S2000 Z0 F0\nN01 M03\nN02 G72 X1000 Y500 Z-100 F50\nN03 M30\n";
    assert_eq!(found("emco-f1-cnc", text), []);
}

/// On the EMCOTRONIC M2 a mirror code is refused while compensation is on and in the block
/// that turns it on (p. 88).
#[test]
fn m2_mirror_needs_g40() {
    let c = "emco-winnc-emcotronic-mc";
    assert_eq!(found(c, "G40\nM91\nG41 G01 X10. F100\n"), []);
    for bad in ["G41 M91\n", "G42 X10.\nX20. M90\n"] {
        assert_eq!(rule_ids(c, bad), ["EMCO-WINNC-EMCOTRONIC-MC-06"]);
    }
}

/// A missing word of a ManualGuide i cycle is its own warning.
#[test]
fn manual_guide_cycle_words_are_checked_one_by_one() {
    let c = "emco-winnc-fanuc31i-tb";
    assert_eq!(found(c, "G1040 F100. E50. V80. L2. B1. C2.\n"), []);
    assert_eq!(
        rule_ids(c, "G1040 F100. V80. L2. B1.\n"),
        ["EMCO-WINNC-FANUC31I-TB-07", "EMCO-WINNC-FANUC31I-TB-12"]
    );
}

/// G40 may stand in a block of its own after an arc on the 21i-MA (p. 240): only the block
/// with the arc itself is refused.
#[test]
fn fanuc_21i_ma_g40_after_an_arc() {
    let c = "fanuc-21i-ma";
    let start = "G41 D1 G01 X1. F100.\nG02 X3. Y2. R2.\n";
    assert_eq!(found(c, &format!("{start}G40\n")), []);
    let bad = format!("{start}G40 G03 X5. Y2. R2.\n");
    assert_eq!(rule_ids(c, &bad), ["FANUC-21I-MA-03"]);
}

/// U and W are a pass depth and a finish allowance in the roughing cycle of the lathe, so X
/// with U is refused only in a G0 or G1 move. The drilling target may be incremental.
#[test]
fn fanuc_16i_18i_ta_reads_u_and_w_by_the_code_of_the_block() {
    let c = "fanuc-16i-18i-ta";
    assert_eq!(found(c, "G71 P10 Q20 U0.5 W0.1 F0.3\n"), []);
    assert_eq!(rule_ids(c, "G1 Z-5. W-1. F0.2\n"), ["FANUC-16I-18I-TA-03"]);
    assert_eq!(found(c, "G83 W-20. F100\n"), []);
    assert_eq!(rule_ids(c, "G87 F100\n"), ["FANUC-16I-18I-TA-09"]);
}

const SIEMENS_MILL: &str = "N10 G17 G90 G94 G54 G40\nN20 T4 D1 M6\nN30 S3000 M3 M8\n\
    N40 G0 X-10 Y0 Z2\nN50 G1 Z-2 F200\nN60 G1 G41 NORM X0 Y0 F300\nN70 G2 X10 Y0 I5 J0\n\
    N80 G1 X20 CHF=2\nN90 G1 G40 X30 Y0\nN100 G4 F1\nN110 MSG(\"done\")\nN120 G0 Z50 M5 M9\n\
    N130 M30\n";

#[test]
fn sinumerik_828d_mill_sample_programs() {
    let c = "sinumerik-828d-mill";
    assert_eq!(found(c, SIEMENS_MILL), []);
    let bad = SIEMENS_MILL.replace("NORM X0 Y0 F300", "NORM F300");
    assert_eq!(found(c, &bad), [(6, "SINUMERIK-828D-MILL-03".to_string())]);
    // A safe start line has G40 without an axis; G9 and G53 are in groups of their own.
    assert_eq!(found(c, "G17 G40 G90\nM30\n"), []);
    assert_eq!(found(c, "G54 G53 G0 Z0\nG60 G9 X1\nM30\n"), []);
}

/// Each modal-group rule of the 828D cites the manual that has its codes: rule 05 the ROMI
/// manual, rule 07 the Siemens manual, which alone lists G643 to G646, G700, G710 and the
/// feed codes other than G94 and G95.
#[test]
fn sinumerik_828d_mill_modal_groups_cite_the_manual_that_lists_them() {
    let cited = |block: &str| -> Vec<(String, String)> {
        let mut out: Vec<_> = lint(&format!("{block}\nM30\n"), &set("sinumerik-828d-mill"))
            .into_iter()
            .map(|f| (f.rule, f.source))
            .collect();
        out.sort();
        out
    };
    let romi = (
        "SINUMERIK-828D-MILL-05".to_string(),
        "ROMI T45698A p.19".to_string(),
    );
    let siemens = (
        "SINUMERIK-828D-MILL-07".to_string(),
        "Siemens A5E48764001B p.1194".to_string(),
    );
    assert_eq!(cited("G0 G1 X0 Y0"), std::slice::from_ref(&romi));
    for only_siemens in ["G643 G644", "G700 G710", "G96 G97 S100"] {
        let got = cited(only_siemens);
        assert_eq!(got, std::slice::from_ref(&siemens), "{only_siemens}");
    }
    // Both manuals list G641 and G642, so both rules report the block.
    assert_eq!(cited("G641 G642 X0 Y0"), [romi, siemens]);
}
