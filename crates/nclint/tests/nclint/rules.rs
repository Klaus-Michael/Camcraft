//! The shipped JSON rule files and the lint API, on small hand-written programs (our own).
//! Folded in from CamCraftLabs crates/camcraft-nclint (#6873).

use camcraft_nclint::{Error, RuleSet, Severity, lint};

const BASE: &str = r#"{"control":"test","title":"Test","rule":[{"id":"T-1","fact":"x","source":{"doc":"D","page":1},"#;

fn one(rest: &str) -> String {
    format!("{BASE}{rest}}}]}}")
}

#[test]
fn every_builtin_rule_set_loads_with_complete_citations_and_advice() {
    let mut count = 0;
    for control in RuleSet::builtin_controls() {
        let set = RuleSet::builtin(control).unwrap_or_else(|e| panic!("{control}: {e}"));
        assert_eq!(set.control, control);
        let mut ids: Vec<&str> = set.rules.iter().map(|r| r.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), set.rules.len(), "{control}: repeated rule id");
        for r in &set.rules {
            assert!(r.source.page > 0 && !r.source.doc.is_empty() && !r.fact.is_empty());
            // Guidance is complete for the two sets of the pilot (the Labs nc-lint test says the same).
            if control == "fanuc-0if-mc" || control == "haas-ngc-mill" {
                assert!(r.advice.is_complete(), "{} has no complete advice", r.id);
            }
            count += 1;
        }
    }
    assert!(count >= 80, "{count} rules");
}

#[test]
fn unknown_control_and_missing_file_are_errors() {
    let e = RuleSet::builtin("nope").unwrap_err();
    assert!(e.to_string().contains("no built-in rule set"), "{e}");
    let e = RuleSet::load(std::path::Path::new("/nonexistent/rules.json")).unwrap_err();
    assert!(matches!(e, Error::Io { .. }));
    assert!(e.to_string().contains("cannot read"), "{e}");
}

#[test]
fn load_reads_a_file() {
    let path = std::env::temp_dir().join(format!("camcraft-nclint-{}.json", std::process::id()));
    std::fs::write(
        &path,
        one(r#""kind":"requires_word","triggers":["G83"],"any_of":["Q"]"#),
    )
    .unwrap();
    let set = RuleSet::load(&path).unwrap_or_else(|e| panic!("{e}"));
    std::fs::remove_file(&path).unwrap();
    let found = lint("G83 X1. Z-5. R1.\nM30\n", &set);
    assert_eq!(found.len(), 1);
    let f = &found[0];
    assert_eq!(
        (f.line, f.rule.as_str(), f.doc.as_str(), f.page),
        (1, "T-1", "D", 1)
    );
    assert_eq!(f.severity, Severity::Error);
    assert_eq!(f.fact, "x");
    assert_eq!(f.source, "D p.1");
}

#[test]
fn a_misspelt_key_or_a_bad_code_is_an_error() {
    let good = r#""kind":"requires_word","triggers":["G83"],"any_of":["Q"]"#;
    assert!(RuleSet::from_json(&one(&format!("{good},\"nonzero\":true"))).is_ok());
    for bad in [
        format!("{good},\"non_zero\":true"),
        format!("{good},\"scop\":\"modal\""),
        format!("{good},\"severty\":\"warning\""),
        r#""kind":"word_format","words":["X"]"#.to_string(),
    ] {
        let e = RuleSet::from_json(&one(&bad)).unwrap_err().to_string();
        assert!(
            e.contains("T-1") && e.contains("unknown field"),
            "{bad}: {e}"
        );
    }
    let e = RuleSet::from_json(&one(
        r#""kind":"forbidden_while","codes":["Gxx"],"state":"cutter_comp""#,
    ))
    .unwrap_err()
    .to_string();
    assert!(e.contains("T-1"), "{e}");
    assert!(RuleSet::from_json("{").is_err());
}

/// A rule on the active motion mode that names a code the modal state does not follow would
/// never fire, so the file is refused until the set names the code in `motions` or `cycles`.
#[test]
fn a_motion_code_that_the_modal_state_does_not_follow_is_an_error() {
    for check in [
        r#""kind":"words_together","triggers":["G01","G32"],"when":"motion","first":["X"],"second":["U"]"#,
        r#""kind":"requires_word","triggers":["G32"],"when":"motion","any_of":["F"]"#,
        r#""kind":"words_together","triggers":["G32"],"when":"arc","first":["R"],"second":["I"]"#,
        r#""kind":"requires_word","triggers":["G32"],"when":"arc","any_of":["X"]"#,
        r#""kind":"cycle_return_r","cycles":["G32"]"#,
    ] {
        let text = one(check);
        let e = RuleSet::from_json(&text).unwrap_err().to_string();
        assert!(e.contains("T-1") && e.contains("G32"), "{e}");
        for key in ["motions", "cycles"] {
            let named = text.replacen('{', &format!("{{\"{key}\":[\"G32\"],"), 1);
            assert!(RuleSet::from_json(&named).is_ok(), "{named}");
        }
    }
    let in_block = r#""kind":"requires_word","triggers":["G32"],"any_of":["F"]"#;
    assert!(RuleSet::from_json(&one(in_block)).is_ok());
}

#[test]
fn findings_carry_line_rule_and_cited_fact() {
    let set = RuleSet::builtin("haas-ngc-mill").unwrap_or_else(|e| panic!("{e}"));
    let program = "G00 X1 Y0. Z0.\nM3 M8 S100\nG43 H0\nM30\n";
    let found = lint(program, &set);
    assert!(!found.is_empty());
    for f in &found {
        assert!(f.line >= 1 && f.line <= 4, "{f:?}");
        assert!(f.rule.starts_with("HAAS-NGC-MILL-"), "{f:?}");
        assert!(
            !f.doc.is_empty() && f.page > 0 && !f.fact.is_empty(),
            "{f:?}"
        );
    }
    // The same cases that the Labs nc-lint tests give: M3 and M8 are two M codes in one block.
    assert!(
        found
            .iter()
            .any(|f| f.line == 2 && f.rule == "HAAS-NGC-MILL-02")
    );
    assert!(
        found
            .iter()
            .any(|f| f.line == 3 && f.rule == "HAAS-NGC-MILL-05")
    );
}

#[test]
fn a_clean_program_has_no_findings() {
    let set = RuleSet::builtin("fanuc-0if-mc").unwrap_or_else(|e| panic!("{e}"));
    let program = "O0001\nG90 G54 G00 X0. Y0.\nG01 Z-1. F100.\nG01 X10. F100.\nM30\n";
    assert_eq!(lint(program, &set), vec![]);
}
