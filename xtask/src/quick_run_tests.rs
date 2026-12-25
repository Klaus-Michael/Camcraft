//! Pins the quick executor (#7764): whole-file steps of one test root share one process, a standalone
//! target keeps its own, a red test names its old step, UI and isolated suites stay alone, the lanes
//! never exceed the job budget, and batch and release do not use any of it.
//! Provenance: our own build law (AGENTS.md "Three gate tiers").

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::{Kind, applies, group, header, kinds, lanes_for, rayon, split, with_threads};
use crate::exec::read_log;
use crate::plan::{J, Step, T};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn build(d: &str, targets: &[&str]) -> Step {
    let pk = format!("camcraft-{d}");
    let mut args: Vec<String> = Vec::new();
    for t in targets {
        args.extend(["--test".to_string(), (*t).to_string()]);
    }
    Step::new(format!("{d} build (--no-run)"), &["test", "-j", J, "-p", &pk, "--no-run"], d).with(&args)
}

fn suite(d: &str, bin: &str) -> Step {
    let pk = format!("camcraft-{d}");
    Step::new(format!("{d} suites: {bin}"), &["test", "-j", J, "-p", &pk, "--no-fail-fast"], d)
        .with(&["--test".into(), bin.into(), "--".into(), T.into()])
}

fn fake_roots(d: &str) -> Result<HashMap<String, String>, String> {
    let mut m = HashMap::new();
    if d == "app" {
        for s in ["alpha", "beta", "gamma"] {
            m.insert(s.to_string(), "files_x".to_string());
        }
        m.insert("delta".to_string(), "files_y".to_string());
    }
    Ok(m)
}

#[test]
fn two_modules_of_one_root_run_in_one_process() {
    let steps = vec![build("app", &["alpha", "beta"]), suite("app", "alpha"), suite("app", "beta")];
    let (groups, single) = group(&steps, &[1, 2], &fake_roots).expect("group");
    assert!(single.is_empty(), "{single:?}");
    assert_eq!(groups.len(), 1);
    let g = &groups[0];
    assert_eq!(g.members, vec![(1, "alpha".to_string()), (2, "beta".to_string())]);
    let want: Vec<String> = ["test", "-j", J, "-p", "camcraft-app", "--no-fail-fast", "--test", "files_x", "--", T, "f0_alpha::", "f0_beta::"]
        .iter()
        .map(|a| (*a).to_string())
        .collect();
    assert_eq!(g.step.args, want);
}

#[test]
fn a_standalone_target_and_a_lone_root_member_stay_apart() {
    // `stock_play` has its own [[test]] target (no root); `delta` is the only step of its root; the
    // exact-fn step of `gamma` has names, so it is no whole-file step.
    let exact = Step::new("app files_x (1 fn)", &[], "app").with(
        &["test", "-j", J, "-p", "camcraft-app", "--test", "gamma", "--", T, "--exact", "g::t"].map(String::from),
    );
    let steps = vec![build("app", &[]), suite("app", "stock_play"), suite("app", "delta"), exact, suite("app", "alpha")];
    let (groups, single) = group(&steps, &[1, 2, 3, 4], &fake_roots).expect("group");
    assert!(groups.is_empty(), "{groups:?}");
    assert_eq!(single, vec![1, 2, 3, 4]);
}

#[test]
fn a_group_of_real_files_passes_the_root_rewrite_unchanged() {
    let root = repo();
    let map = crate::roots::map(&root, "app").expect("roots of app");
    let mut stems: Vec<&String> = map.iter().filter(|(_, r)| r.as_str() == "files_s").map(|(s, _)| s).collect();
    stems.sort();
    let (a, b) = (stems[0].as_str(), stems[1].as_str());
    let steps = vec![build("app", &[a, b]), suite("app", a), suite("app", b)];
    let (groups, _) = group(&steps, &[1, 2], &|d| crate::roots::map(&root, d)).expect("group");
    assert_eq!(groups.len(), 1);
    let args = &groups[0].step.args;
    assert_eq!(&crate::roots::rewrite(&root, args).expect("rewrite"), args, "the grouped step is already root-filtered");
    assert!(args.contains(&format!("f0_{a}::")) && args.contains(&format!("f0_{b}::")));
}

const RED: &str = "     Running tests/roots/files_x.rs (target/debug/deps/files_x-0)\n\nrunning 3 tests\n\
test f0_alpha::one ... ok\ntest f0_beta::two ... FAILED\ntest f0_beta::three ... ok\n\nfailures:\n\n\
---- f0_beta::two stdout ----\nthread panicked at beta.rs:4: boom\n\n\nfailures:\n    f0_beta::two\n\n\
test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n";

#[test]
fn a_red_test_names_its_old_step() {
    let stems = vec!["alpha".to_string(), "beta".to_string()];
    let parts = split(RED, 1, false, "grouped: head", &stems);
    assert!(parts[0].ok, "alpha has no failed test: {}", parts[0].text);
    assert!(!parts[1].ok);
    assert!(!parts[0].text.contains("f0_beta"), "{}", parts[0].text);
    assert!(!parts[1].text.contains("f0_alpha"), "{}", parts[1].text);
    assert!(parts[1].text.contains("boom"));
    let note = read_log(&parts[1].text, parts[1].code).expect("note");
    assert!(note.contains("[tests: f0_beta::two]"), "{note}");
    assert!(crate::select::log_failed(&parts[1].text) && !crate::select::log_failed(&parts[0].text));
}

#[test]
fn a_failure_of_no_one_step_makes_each_step_red() {
    let stems = vec!["alpha".to_string(), "beta".to_string()];
    let crash = "     Running tests/roots/files_x.rs\n\nrunning 2 tests\ntest f0_alpha::one ... ok\nerror: test process stopped by signal 6\n";
    for (text, stalled) in [(crash, false), ("error: could not compile `camcraft-app`\n", false), (RED, true)] {
        let parts = split(text, 1, stalled, "grouped: head", &stems);
        assert!(parts.iter().all(|p| !p.ok && p.stall == stalled), "{text}");
        assert!(parts.iter().all(|p| crate::select::log_failed(&p.text)), "{text}");
    }
    let green = split("test f0_alpha::one ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n", 0, false, "h", &stems);
    assert!(green.iter().all(|p| p.ok));
}

#[test]
fn an_early_exit_with_code_zero_makes_each_step_red() {
    // One test calls `std::process::exit(0)` while a failing test of the other file still runs:
    // the process ends with code 0 and libtest never writes its result line.
    let stems = vec!["alpha".to_string(), "beta".to_string()];
    let text = "     Running tests/roots/files_x.rs\n\nrunning 3 tests\ntest f0_beta::three ... ok\n";
    let parts = split(text, 0, false, "grouped: head", &stems);
    assert!(parts.iter().all(|p| !p.ok && !p.stall), "{parts:?}");
    assert!(parts.iter().all(|p| p.text.contains("no complete libtest result line") && crate::select::log_failed(&p.text)));
    // A result line that the test lines of the steps do not add up to is red too.
    let short = "test f0_alpha::one ... ok\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";
    assert!(split(short, 0, false, "h", &stems).iter().all(|p| !p.ok));
}

#[test]
fn output_glued_to_a_result_line_still_counts_for_its_step() {
    // Uncaptured output with no newline joins the next result line of a different file.
    let stems = vec!["alpha".to_string(), "beta".to_string()];
    let text = "running 2 tests\ntest f0_alpha::one ... FAILED\nnoisetest f0_beta::late ... FAILED\n\nfailures:\n    f0_alpha::one\n    f0_beta::late\n\n\
noisetest result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let parts = split(text, 101, false, "grouped: head", &stems);
    assert!(parts.iter().all(|p| !p.ok), "{parts:?}");
    let note = read_log(&parts[1].text, parts[1].code).expect("note");
    assert!(note.contains("[tests: f0_beta::late]"), "{note}");
    assert!(!parts[1].text.contains("f0_alpha"), "{}", parts[1].text);
}

#[test]
fn a_stem_that_is_the_head_of_another_stem_keeps_its_own_tests() {
    let stems = vec!["tz_p".to_string(), "tz_p_x".to_string()];
    let text = "test f0_tz_p::a ... ok\ntest f0_tz_p_x::b ... FAILED\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let parts = split(text, 101, false, "h", &stems);
    assert!(parts[0].ok && !parts[1].ok, "{parts:?}");
    assert!(read_log(&parts[1].text, parts[1].code).expect("note").contains("[tests: f0_tz_p_x::b]"));
}

#[test]
fn the_quick_header_names_the_lanes_and_batch_keeps_its_own() {
    assert_eq!(header("batch", 40, true), crate::budget::header(40, true));
    assert_eq!(header("release", 8, true), crate::budget::header(8, true));
    assert!(header("quick", 40, false).contains("at most 4 lane(s) x -j 10"), "{}", header("quick", 40, false));
}

#[test]
fn ui_isolated_release_and_unbuilt_steps_stay_alone() {
    let ui = suite("ui", "snapshots");
    let isolated = suite("app", "stock_play");
    let heavy = suite("app", "alpha").with(&["--ignored".into()]);
    let mut release = heavy.clone();
    release.args.insert(1, "--release".into());
    let unbuilt = suite("motion", "flow");
    let steps = vec![build("ui", &["snapshots"]), ui, build("app", &["alpha"]), isolated, suite("app", "alpha"), release, unbuilt];
    let k = kinds(&steps);
    use Kind::{Alone, Build, Queue};
    assert_eq!(k, vec![Build, Alone, Build, Alone, Queue, Alone, Alone]);
}

#[test]
fn four_lanes_never_exceed_the_job_budget() {
    for budget in 1..=64 {
        for queued in 1..=60 {
            let (lanes, jobs) = lanes_for(budget, queued);
            assert!((1..=4).contains(&lanes) && lanes <= queued, "{budget} {queued}");
            assert!(jobs >= 1 && lanes * jobs <= budget.max(1), "{budget} {queued}: {lanes} x {jobs}");
        }
    }
    assert_eq!(lanes_for(40, 84), (4, 10));
}

#[test]
fn batch_and_release_do_not_use_the_quick_executor() {
    assert!(applies("quick", false, false));
    assert!(!applies("batch", true, false));
    assert!(!applies("release", true, false));
    assert!(!applies("quick", true, false), "the batch fallback of quick runs as batch");
    assert!(!applies("quick", false, true), "CAMCRAFT_GATE_QUICK_SERIAL=1");
    assert!(!applies("light", false, false) && !applies("heavy", false, false));
    // Outside a quick queue no step gets a Rayon thread count.
    let env = vec![("RUSTC_WRAPPER", "sccache".to_string())];
    assert_eq!(rayon(env.clone()), env);
    assert_eq!(with_threads(env.clone(), Some(10)).last(), Some(&("RAYON_NUM_THREADS", "10".to_string())));
}

#[test]
fn a_non_zero_exit_after_a_complete_result_line_makes_each_step_red() {
    // A signal in teardown or an out-of-memory kill after the last libtest line: no FAILED line, a
    // complete result line, exit code not 0. The serial path is red there (`ok = code == 0`).
    let stems = vec!["alpha".to_string(), "beta".to_string()];
    let text = "     Running tests/roots/files_x.rs\n\nrunning 2 tests\ntest f0_alpha::one ... ok\ntest f0_beta::two ... ok\n\n\
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.1s\n";
    for code in [1, 3, 101, -1] {
        let parts = split(text, code, false, "grouped: head", &stems);
        assert!(parts.iter().all(|p| !p.ok && !p.stall && p.code != 0), "{code}: {parts:?}");
        let want = format!("gate group: exit code {code} after a complete result line");
        assert!(parts.iter().all(|p| p.text.contains(&want) && crate::select::log_failed(&p.text)), "{code}: {parts:?}");
    }
    // Exit code 0 with the same log stays green, each step with its own test line.
    let parts = split(text, 0, false, "grouped: head", &stems);
    assert!(parts.iter().all(|p| p.ok && p.code == 0), "{parts:?}");
    assert!(parts[0].text.contains("f0_alpha::one") && !parts[0].text.contains("f0_beta"));
}
