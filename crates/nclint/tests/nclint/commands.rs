//! The typed nclint commands (#6873): typed request in, typed result out, a clean error for a
//! bad request, and bounded reads. Our own tests.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use camcraft_nclint::command::{
    Level, Lint, ListControls, Program, RenderReport, ReportFormat, RuleSource,
};
use camcraft_nclint::read::{MAX_RULE_FILE_BYTES, ReadError, read_text};
use camcraft_nclint::{Command, CommandError, RuleSet};

static SEQ: AtomicUsize = AtomicUsize::new(0);

/// A fresh temporary file with these bytes.
fn temp_file(bytes: &[u8]) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "camcraft-nclint-commands-{}-{n}.nc",
        std::process::id()
    ));
    std::fs::write(&path, bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    path
}

fn lint_text(control: &str, text: &str) -> Lint {
    Lint {
        rules: RuleSource::Builtin(control.to_string()),
        programs: vec![Program::Text {
            name: "prog.nc".to_string(),
            text: text.to_string(),
        }],
    }
}

#[test]
fn list_controls_gives_every_builtin_set_sorted_with_its_title() {
    let list = ListControls.run().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(list.controls.len(), RuleSet::builtin_controls().count());
    assert!(list.controls.windows(2).all(|w| w[0].id < w[1].id));
    let fanuc = list
        .controls
        .iter()
        .find(|c| c.id == "fanuc-0if-mc")
        .unwrap_or_else(|| panic!("fanuc-0if-mc is not listed"));
    assert!(fanuc.rules > 0 && !fanuc.title.is_empty());
    assert_eq!(ListControls.name(), "list_controls");
}

#[test]
fn lint_returns_a_typed_report_with_counts() {
    let report = lint_text("haas-ngc-mill", "G00 X1 Y0. Z0.\nM3 M8 S100\nG43 H0\nM30\n")
        .run()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report.control, "haas-ngc-mill");
    assert_eq!(report.programs.len(), 1);
    let p = &report.programs[0];
    assert_eq!(p.name, "prog.nc");
    assert_eq!(p.errors + p.warnings, p.findings.len());
    assert_eq!(report.errors, p.errors);
    let m = p
        .findings
        .iter()
        .find(|f| f.line == 2 && f.rule == "HAAS-NGC-MILL-02")
        .unwrap_or_else(|| panic!("HAAS-NGC-MILL-02 did not fire: {:#?}", p.findings));
    assert!(!m.citation.is_empty() && m.page > 0 && !m.fact.is_empty());
    assert_eq!(
        report.failed(),
        p.findings.iter().any(|f| f.level == Level::Error)
    );
}

#[test]
fn a_clean_program_gives_an_empty_report_that_passes() {
    let report = lint_text(
        "fanuc-0if-mc",
        "O0001\nG90 G54 G00 X0. Y0.\nG01 Z-1. F100.\nG01 X10. F100.\nM30\n",
    )
    .run()
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(report.programs[0].findings.is_empty());
    assert!(!report.failed());
}

#[test]
fn a_bad_request_is_refused_by_name() {
    let e = lint_text("no-such-control", "M30\n").run().unwrap_err();
    assert!(matches!(e, CommandError::Rules(_)), "{e:?}");
    assert!(e.to_string().contains("no built-in rule set"), "{e}");

    let none = Lint {
        rules: RuleSource::Builtin("fanuc-0if-mc".to_string()),
        programs: vec![],
    };
    assert!(matches!(none.run(), Err(CommandError::NoProgram)));

    let missing = Lint {
        rules: RuleSource::Builtin("fanuc-0if-mc".to_string()),
        programs: vec![Program::File(PathBuf::from("/nonexistent/prog.nc"))],
    };
    let e = missing.run().unwrap_err();
    assert!(
        matches!(e, CommandError::Read(ReadError::Io { .. })),
        "{e:?}"
    );

    let rules = Lint {
        rules: RuleSource::File(PathBuf::from("/nonexistent/rules.json")),
        programs: vec![Program::Text {
            name: "p".to_string(),
            text: "M30\n".to_string(),
        }],
    };
    assert!(matches!(rules.run(), Err(CommandError::Rules(_))));
}

#[test]
fn a_program_that_is_not_utf8_is_refused_not_linted() {
    let path = temp_file(b"G01 X1.\n\xff\xfe\nM30\n");
    let lint = Lint {
        rules: RuleSource::Builtin("fanuc-0if-mc".to_string()),
        programs: vec![Program::File(path.clone())],
    };
    let e = lint.run().unwrap_err();
    std::fs::remove_file(&path).ok();
    assert!(
        matches!(e, CommandError::Read(ReadError::NotUtf8 { offset: 8, .. })),
        "{e:?}"
    );
}

#[test]
fn read_text_stops_at_its_limit() {
    let path = temp_file(b"12345");
    assert_eq!(
        read_text(&path, 5).unwrap_or_else(|e| panic!("{e}")),
        "12345"
    );
    let e = read_text(&path, 4).unwrap_err();
    std::fs::remove_file(&path).ok();
    assert!(matches!(e, ReadError::TooLarge { limit: 4, .. }), "{e:?}");
    assert!(e.to_string().contains("larger than the limit"), "{e}");
}

#[test]
fn a_rule_file_above_its_limit_is_refused() {
    let limit = usize::try_from(MAX_RULE_FILE_BYTES).unwrap_or_else(|e| panic!("{e}"));
    let path = temp_file(&vec![b' '; limit + 1]);
    let e = RuleSet::load(&path).unwrap_err();
    std::fs::remove_file(&path).ok();
    assert!(e.to_string().contains("larger than the limit"), "{e}");
}

#[test]
fn every_format_renders_the_same_findings() {
    let report = lint_text("haas-ngc-mill", "G00 X1 Y0. Z0.\nM3 M8 S100\nM30\n")
        .run()
        .unwrap_or_else(|e| panic!("{e}"));
    let rule = report.programs[0].findings[0].rule.clone();
    for format in [
        ReportFormat::Brief,
        ReportFormat::Text,
        ReportFormat::Markdown,
        ReportFormat::Json,
    ] {
        let text = RenderReport {
            report: report.clone(),
            format,
        }
        .run()
        .unwrap_or_else(|e| panic!("{format:?}: {e}"));
        assert!(text.contains(&rule), "{format:?}: {text}");
    }
    let json = RenderReport {
        report: report.clone(),
        format: ReportFormat::Json,
    }
    .run()
    .unwrap_or_else(|e| panic!("{e}"));
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["control"], "haas-ngc-mill");
    assert_eq!(v["programs"][0]["findings"][0]["rule"], rule.as_str());
    assert_eq!(v["errors"], report.errors);
}

#[test]
fn markdown_escapes_a_pipe_in_a_cell() {
    let report = lint_text("haas-ngc-mill", "M3 M8 S100 (a|b)\nM30\n")
        .run()
        .unwrap_or_else(|e| panic!("{e}"));
    let md = RenderReport {
        report,
        format: ReportFormat::Markdown,
    }
    .run()
    .unwrap_or_else(|e| panic!("{e}"));
    let rows: Vec<&str> = md.lines().filter(|l| l.starts_with("| 1 |")).collect();
    assert!(!rows.is_empty(), "{md}");
    for row in rows {
        assert!(row.contains("a\\|b"), "{row}");
    }
}

#[test]
fn format_names_parse_and_an_unknown_name_does_not() {
    for name in ReportFormat::NAMES {
        assert!(ReportFormat::parse(name).is_some(), "{name}");
    }
    assert_eq!(ReportFormat::parse("md"), Some(ReportFormat::Markdown));
    assert_eq!(ReportFormat::parse("xml"), None);
}
