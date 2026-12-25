//! Smoke test of the `nclint` binary (#6873): it parses its arguments, runs the core command and
//! prints or writes the result, with exit status 0 (clean), 1 (error findings) or 2 (refused).
//! Our own tests over CamCraft's posted goldens.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static SEQ: AtomicUsize = AtomicUsize::new(0);

fn nclint(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_nclint"))
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("spawn nclint: {e}"))
}

fn golden(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../app/tests/golden/nc")
        .join(name)
}

fn temp_path(ext: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "camcraft-nclint-cli-{}-{n}.{ext}",
        std::process::id()
    ))
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn list_controls_prints_each_builtin_control() {
    let o = nclint(&["--list-controls"]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.lines().any(|l| l.starts_with("fanuc-0if-mc ")), "{out}");
    assert_eq!(
        out.lines().count(),
        camcraft_nclint::RuleSet::builtin_controls().count()
    );
}

#[test]
fn a_clean_golden_exits_zero() {
    let path = golden("contour_disc_hole.nc");
    let p = path.to_string_lossy();
    let o = nclint(&["lint", "--control", "fanuc-0if-mc", &p]);
    assert_eq!(o.status.code(), Some(0), "{}{}", stdout(&o), stderr(&o));
    assert!(
        stdout(&o).contains("fanuc-0if-mc: 0 error(s)"),
        "{}",
        stdout(&o)
    );
}

#[test]
fn a_seeded_fault_exits_one_and_the_log_holds_the_same_report() {
    let text = std::fs::read_to_string(golden("contour_disc_hole.nc"))
        .unwrap_or_else(|e| panic!("contour_disc_hole.nc: {e}"));
    let (broken, _) = crate::goldens::seed_missing_decimal_point(&text)
        .unwrap_or_else(|| panic!("contour_disc_hole.nc has no `G01 X<n>.` line to seed"));
    let prog = temp_path("nc");
    let log = temp_path("json");
    std::fs::write(&prog, broken).unwrap_or_else(|e| panic!("{e}"));
    let (p, l) = (prog.to_string_lossy(), log.to_string_lossy());
    let o = nclint(&[
        "lint",
        "--control",
        "fanuc-0if-mc",
        "--format",
        "json",
        "--log",
        &l,
        &p,
    ]);
    let logged = std::fs::read_to_string(&log).unwrap_or_else(|e| panic!("log: {e}"));
    std::fs::remove_file(&prog).ok();
    std::fs::remove_file(&log).ok();
    assert_eq!(o.status.code(), Some(1), "{}", stderr(&o));
    assert_eq!(logged, stdout(&o));
    let v: serde_json::Value = serde_json::from_str(&logged).unwrap_or_else(|e| panic!("{e}"));
    let findings = v["programs"][0]["findings"]
        .as_array()
        .unwrap_or_else(|| panic!("no findings array: {v}"));
    assert!(
        findings
            .iter()
            .any(|f| f["rule"] == "FANUC-0IF-MC-01" && f["level"] == "error")
    );
}

#[test]
fn each_format_is_accepted() {
    let path = golden("contour_disc_hole.nc");
    let p = path.to_string_lossy();
    for format in ["brief", "text", "markdown", "json"] {
        let o = nclint(&["lint", "--format", format, "--control", "fanuc-0if-mc", &p]);
        assert_eq!(o.status.code(), Some(0), "{format}: {}", stderr(&o));
        assert!(!stdout(&o).is_empty(), "{format}");
    }
}

#[test]
fn bad_usage_and_refused_commands_exit_two_with_a_message() {
    let path = golden("contour_disc_hole.nc");
    let p = path.to_string_lossy();
    for args in [
        vec![],
        vec!["frobnicate"],
        vec!["lint", &p],
        vec!["lint", "--control", "fanuc-0if-mc"],
        vec!["lint", "--control", "fanuc-0if-mc", "--format", "xml", &p],
        vec!["lint", "--control", "fanuc-0if-mc", "--control", "grbl", &p],
        vec!["lint", "--control", "fanuc-0if-mc", "--bogus", &p],
        vec!["lint", "--control"],
        vec!["lint", "--control", "no-such-control", &p],
        vec!["lint", "--control", "fanuc-0if-mc", "/nonexistent/prog.nc"],
        vec!["--list-controls", "extra"],
    ] {
        let o = nclint(&args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", stdout(&o));
        assert!(
            stderr(&o).starts_with("nclint: "),
            "{args:?}: {}",
            stderr(&o)
        );
    }
}

#[test]
fn help_and_version_exit_zero() {
    let o = nclint(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("nclint lint --control <id>"));
    let o = nclint(&["--version"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).starts_with("nclint "));
}
