//! GPU coverage notes from libtest's captured output, not its successful exit code.
//! Provenance: the public libtest --show-output format and our GPU test skip messages (#3879).

use std::collections::BTreeSet;

/// Keep successful output grouped by test. Unlike --nocapture, this preserves identity in parallel runs.
pub fn output_args(args: &[String]) -> Vec<String> {
    let mut out = args.to_vec();
    if args.first().is_some_and(|a| a == "test") && !args.iter().any(|a| a == "--no-run") {
        if !out.iter().any(|a| a == "--") { out.push("--".into()); }
        if !out.iter().any(|a| a == "--show-output") { out.push("--show-output".into()); }
    }
    out
}

/// The prefix of the note of an `--ignored` step that selected zero tests: the summary row is
/// `SKIP`, never `ok` (#7384).
pub const ZERO_TESTS_SKIPPED: &str = "SKIPPED (0 tests selected:";

/// SKIP is a successful process with incomplete GPU or `--ignored` coverage, never a tested pass.
pub fn report_row(ok: bool, stall: bool, note: &str) -> &'static str {
    if ok
        && !stall
        && (note.contains("GPU test(s) not exercised")
            || note.starts_with(crate::site_step::SKIPPED)
            || note.starts_with(ZERO_TESTS_SKIPPED))
    {
        "SKIP"
    } else {
        crate::exec::row(ok, stall)
    }
}

/// True when `args` runs a test target with `--ignored` (and is not a `--no-run` build).
pub(crate) fn is_ignored_step(args: &[String]) -> bool {
    args.iter().any(|a| a == "--ignored") && !args.iter().any(|a| a == "--no-run")
}

/// True when libtest's output ran zero tests (`0 passed; 0 failed;` across all `test result:`
/// summaries, or no `test result:` line at all).
pub fn zero_tests_ran(text: &str) -> Result<bool, String> {
    let summary = crate::scan::re(r"^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed;")?;
    let mut total = 0u64;
    for line in text.lines() {
        if let Some(c) = summary.captures(line.trim()) {
            let p: u64 = c[1].parse().unwrap_or(0);
            let f: u64 = c[2].parse().unwrap_or(0);
            total = total.saturating_add(p).saturating_add(f);
        }
    }
    Ok(total == 0)
}

/// Marks a passing `--ignored` step that ran zero tests as `SKIP` ("not a pass", #7384).
pub(crate) fn zero_ignored_note(
    plain_ok: bool,
    args: &[String],
    text: &str,
    note: String,
) -> Result<String, String> {
    if !plain_ok || !is_ignored_step(args) || !zero_tests_ran(text)? {
        return Ok(note);
    }
    let skip = format!("{ZERO_TESTS_SKIPPED} no #[ignore]d test ran) - not a pass");
    Ok(if note.is_empty() { skip } else { format!("{skip}; {note}") })
}

/// Captured stdout headers retain the test identity even when libtest runs tests in parallel.
/// Only the explicit GPU skip diagnostic counts: an ordinary CPU test is not a GPU skip.
pub fn notes(text: &str) -> String {
    let mut test = None;
    let mut skips = BTreeSet::new();
    let mut adapters = BTreeSet::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("---- ").and_then(|s| s.strip_suffix(" stdout ----")) {
            test = Some(name);
        } else if line.starts_with("test result:") || line.starts_with("     Running ") {
            test = None;
        } else if line.starts_with("GPU adapter: ") {
            adapters.insert(line.to_string());
        } else if line.starts_with("*** ") && line.contains("SKIPPED") && line.contains("NOT a pass") {
            let name = test.unwrap_or("unknown test");
            let why = if line.contains("no adapter") || line.contains("no graphics adapter") { "no adapter" } else { "GPU unavailable" };
            skips.insert(format!("SKIPPED ({why}): {name}"));
        }
    }
    let mut notes = Vec::new();
    if !skips.is_empty() {
        notes.push(format!("{} GPU test(s) not exercised; {}", skips.len(), skips.into_iter().collect::<Vec<_>>().join("; ")));
    }
    notes.extend(adapters);
    notes.join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_reporting_exposes_captured_parallel_output() {
        let exe = std::env::current_exe().unwrap();
        let args = output_args(&["test".into(), "--".into(), "--test-threads=2".into(), "exec::gpu_report::tests::gpu_reporting_fixture_".into()]);
        let output = std::process::Command::new(exe).env("CAMCRAFT_TEST_GPU_REPORT", "1").args(&args[2..]).output().unwrap();
        assert!(output.status.success());
        let note = notes(&String::from_utf8_lossy(&output.stdout));
        assert!(note.contains("SKIPPED (no adapter): exec::gpu_report::tests::gpu_reporting_fixture_skip"), "{note}");
        assert!(note.contains("1 GPU test(s) not exercised"), "{note}");
        assert!(!note.contains("fixture_pass"), "{note}");
        assert_eq!(report_row(true, false, &note), "SKIP");
        assert_eq!(report_row(false, false, &note), "FAIL");
        assert_eq!(report_row(false, true, &note), "STALL");
        assert_eq!(report_row(true, false, ""), "ok");
        assert_eq!(output_args(&["clippy".into()]), ["clippy"]);
        assert_eq!(output_args(&["test".into(), "--no-run".into()]), ["test", "--no-run"]);
    }

    #[test]
    fn gpu_reporting_fixture_pass() {
        println!("ordinary CPU test output");
    }

    #[test]
    fn gpu_reporting_fixture_skip() {
        if std::env::var_os("CAMCRAFT_TEST_GPU_REPORT").is_some() {
            eprintln!("*** suite: SKIPPED (no adapter) - NOT a pass ***");
        }
    }

    #[test]
    fn zero_tests_on_ignored_step_report_skip_not_ok() {
        // #7384: a passing `--ignored` step that selected 0 tests is SKIP, never `ok`.
        let zero_log = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 0.00s\n";
        assert!(zero_tests_ran(zero_log).unwrap());
        assert!(zero_tests_ran("").unwrap());
        let one_log = "test result: ok. 0 passed; 0 failed; 0 ignored\ntest result: ok. 1 passed; 0 failed; 0 ignored\n";
        assert!(!zero_tests_ran(one_log).unwrap());

        let ign_args: Vec<String> = ["test", "--release", "-p", "camcraft-app", "--test", "mcp_setup", "--", "--ignored"]
            .into_iter()
            .map(String::from)
            .collect();
        let note = zero_ignored_note(true, &ign_args, zero_log, String::new()).unwrap();
        assert!(note.starts_with(ZERO_TESTS_SKIPPED) && note.contains("not a pass"), "{note}");
        assert_eq!(report_row(true, false, &note), "SKIP");
        assert_eq!(report_row(false, false, &note), "FAIL");

        // `covers.txt` reports SKIP for zero-test ignored steps while keeping known-fail rows `ok`.
        let trial = crate::heavy_covers::Trial {
            covers: vec![crate::heavy_covers::Cover { pr: 1, sha: "a".repeat(40) }],
            tree: "b".repeat(40),
            base: "main".into(),
            base_sha: "c".repeat(40),
        };
        let covers = crate::heavy_covers::record(
            &trial,
            2,
            &[
                ("app heavy: mcp_setup".to_string(), true, 1, note),
                ("motion heavy: lib".to_string(), true, 2, "SKIPPED (known fail, #3100): x::y".to_string()),
            ],
            0.1,
            false,
        );
        assert!(covers.contains("  SKIP     1s  app heavy: mcp_setup  SKIPPED (0 tests selected:"), "{covers}");
        assert!(covers.contains("  ok       2s  motion heavy: lib  SKIPPED (known fail, #3100): x::y"), "{covers}");

        // Non-ignored steps, --no-run builds, and non-zero steps are unchanged.
        let dbg_args: Vec<String> = ["test", "-p", "camcraft-app", "--test", "mcp_setup"].into_iter().map(String::from).collect();
        assert_eq!(zero_ignored_note(true, &dbg_args, zero_log, String::new()).unwrap(), "");
        let build_args: Vec<String> = ["test", "--release", "--no-run", "--ignored"].into_iter().map(String::from).collect();
        assert_eq!(zero_ignored_note(true, &build_args, "", String::new()).unwrap(), "");
        assert_eq!(zero_ignored_note(false, &ign_args, zero_log, "failed".into()).unwrap(), "failed");
        assert_eq!(zero_ignored_note(true, &ign_args, one_log, String::new()).unwrap(), "");
    }
}
