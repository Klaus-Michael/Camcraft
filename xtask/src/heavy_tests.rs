//! Pins the release tier's heavy lanes: one step for each test target, the same tests as the old single step (#1714).
//! Provenance: our own build law (AGENTS.md "Three gate tiers"); libtest's `--ignored` and cargo's target selectors.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::plan::{self, Step};
use crate::{exec, scan, select};

fn root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn heavy() -> Vec<Step> {
    plan::release(&root()).steps.into_iter().filter(|s| s.name.contains("heavy")).collect()
}

#[test]
fn release_plan_runs_heavy_targets_before_debug_suites() {
    let root = root();
    for snapshots in [false, true] {
        let release = plan::release_with(&root, snapshots);
        let heavy = plan::heavy_steps(&root);
        for (actual, expected) in release.steps[1..=heavy.len()].iter().zip(&heavy) {
            assert_eq!(actual, expected, "heavy targets must immediately follow the two builds");
        }
        let mut expected = vec![plan::debug_build(plan::ALL_CRATES)];
        expected.extend(heavy);
        expected.extend(plan::run_suites(&root, plan::ALL_CRATES, false));
        expected.push(plan::clippy());
        expected.push(crate::site_step::step(crate::site_step::Missing::Fail)); // #4133
        if snapshots {
            // Existing snapshot coverage stays in the plan; the exact commands are pinned elsewhere.
            expected.extend(release.steps.iter().filter(|s| s.name.contains("snapshot lane")).cloned());
        }
        let sorted = |steps: Vec<Step>| {
            let mut steps = steps;
            steps.sort_by(|a, b| a.name.cmp(&b.name));
            steps
        };
        assert_eq!(sorted(release.steps), sorted(expected), "reordering must preserve every step and its command");
    }
}

#[test]
fn heavy_lanes_are_one_build_then_one_step_per_target() {
    let steps = heavy();
    assert_eq!(steps[0].name, "heavy build (release --no-run)");
    assert!(steps[0].args.contains(&"--no-run".to_string()) && steps[0].args.contains(&"--release".to_string()));
    let names: Vec<&str> = steps.iter().map(|s| s.name.as_str()).collect();
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(unique.len(), names.len(), "step names must be unique: {names:?}");
    assert!(!names.iter().any(|n| n.ends_with("heavy lane (release --ignored)")), "{names:?}");
    for want in ["app heavy: lib", "app heavy: doc", "motion heavy: bins", "app heavy: pocket3d_hsm", "motion heavy: finish3d"] {
        assert!(names.contains(&want), "{want} missing in {names:?}");
    }
}

#[test]
fn lathe_field_sim_multi_pass_is_in_the_heavy_lane() {
    let source = scan::read(&root().join("crates/app/tests/lathe_field_sim.rs"));
    let before = source.split_once("fn multi_pass_contour_simulates_with_meridian_parity()").expect("test source").0;
    let attributes = before.rsplit("#[test]").next().expect("test attributes");
    assert!(attributes.contains("#[ignore = \""), "multi-pass parity must be ignored in debug");
    assert!(attributes.contains("heavy lane"), "ignore reason must name the heavy lane");
    let steps = heavy();
    let step = steps.iter().find(|s| s.name == "app heavy: lathe_field_sim").expect("release heavy step");
    assert!(step.args.contains(&"--release".to_string()));
    assert!(step.args.contains(&"--ignored".to_string()));
    assert!(step.args.windows(2).any(|w| w == ["--test", "lathe_field_sim"]));
}

#[test]
fn heavy_steps_skip_only_binaries_without_ignored_tests() {
    // The old step was `cargo test --release -p <crate> --no-fail-fast -- --test-threads=6 --ignored`: it ran the
    // lib, the bins, every tests/ binary and the doc tests. The lib, bins and doc steps are always planned; a
    // tests/ binary gets a step when any of its files holds an `#[ignore]` (the others run no test), none dropped.
    for d in plan::HEAVY_CRATES {
        let pkg = plan::pkg(d);
        let all = heavy();
        let mine: Vec<&Step> = all.iter().filter(|s| s.args.contains(&pkg) && !s.args.contains(&"--no-run".to_string())).collect();
        let mut sel: Vec<String> = Vec::new();
        for s in &mine {
            // `-- --test-threads=6 [--exact --skip <known fail>...] --ignored` (known_fail, #1950 decision).
            let tail = s.args.iter().position(|a| a == "--").map(|i| &s.args[i + 1..]).unwrap_or_default();
            assert!(tail.first().map(String::as_str) == Some(plan::T) && tail.last().map(String::as_str) == Some("--ignored"), "{}: {:?}", s.name, s.args);
            if s.expect_fail.is_none() {
                // Only a lane with a known-fail entry carries its `--exact --skip` args; every other lane has none.
                let label = s.name.split_once("heavy: ").map(|x| x.1).unwrap_or_default();
                let skip = crate::known_fail::skip_args(&crate::known_fail::entries(&root()), d, label);
                assert_eq!(&tail[1..tail.len() - 1], skip.as_slice(), "{}: {:?}", s.name, s.args);
            }
            assert!(s.args.contains(&"--release".to_string()) && s.args.contains(&"--no-fail-fast".to_string()));
            let i = s.args.iter().position(|a| a == "--no-fail-fast").unwrap_or(0) + 1;
            let target: Vec<&str> = s.args[i..].iter().take_while(|a| *a != "--").map(String::as_str).collect();
            sel.push(target.join(" "));
        }
        // Every binary that holds an `#[ignore]` anywhere in its files must have its step.
        let tests = root().join("crates").join(d).join("tests");
        let bins = scan::binaries(&root(), d);
        let mut want: Vec<String> = vec!["--lib".into(), "--bins".into(), "--doc".into()];
        for f in scan::rs_files_recursive(&tests) {
            if !scan::read(&f).contains("#[ignore") {
                continue;
            }
            let rel = f.strip_prefix(&tests).map(PathBuf::from).unwrap_or_default();
            let first = rel.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
            let bin = first.trim_end_matches(".rs").to_string();
            if bins.contains(&bin) {
                want.push(format!("--test {bin}"));
            }
        }
        want.sort();
        want.dedup();
        sel.sort();
        let missing: Vec<&String> = want.iter().filter(|w| !sel.contains(w)).collect();
        assert!(missing.is_empty(), "{d}: binaries with ignored tests have no heavy step: {missing:?}");
        for s in ["--lib", "--bins", "--doc"] {
            assert!(sel.iter().any(|x| x == s), "{d}: {s} step missing");
        }
    }
}

#[test]
fn kernel_ignored_binaries_have_release_heavy_steps() {
    let root = root();
    let tests = root.join("crates/kernel/tests");
    let bins = scan::binaries(&root, "kernel");
    let mut ignored = BTreeSet::new();
    for file in scan::rs_files_recursive(&tests) {
        let text = std::fs::read_to_string(&file).expect("read kernel test source");
        if !text.contains("#[ignore") {
            continue;
        }
        let rel = file.strip_prefix(&tests).expect("kernel test path");
        let first = rel.components().next().expect("test source name");
        let bin = first.as_os_str().to_string_lossy().trim_end_matches(".rs").to_string();
        if bins.contains(&bin) {
            ignored.insert(bin);
        }
    }
    assert!(!ignored.is_empty(), "kernel ignored-test fixture must exercise the planner");
    let release = plan::release(&root);
    for bin in ignored {
        let name = format!("kernel heavy: {bin}");
        let steps: Vec<&Step> = release.steps.iter().filter(|s| s.name == name).collect();
        assert_eq!(steps.len(), 1, "{name} must have exactly one release step");
        assert_eq!(steps[0].args, [
            "test", "--release", "-j", plan::J, "-p", "camcraft-kernel", "--no-fail-fast",
            "--test", &bin, "--", plan::T, "--ignored",
        ]);
    }
    let build = release.steps.iter().find(|s| s.name == "heavy build (release --no-run)").expect("heavy prebuild");
    assert!(build.args.windows(2).any(|w| w == ["-p", "camcraft-kernel"]), "kernel needs the release prebuild");
}

#[test]
fn heavy_only_selects_one_binary_and_the_failed_log_picks_it_back() {
    let p = plan::release(&root());
    let one = select::apply(p, &["app heavy: pocket3d_hsm".to_string()], None).expect("one binary");
    assert_eq!(one.steps.len(), 1);
    assert!(one.steps[0].args.windows(2).any(|w| w == ["--test", "pocket3d_hsm"]));
    let stem = exec::log_name(0, &one.steps[0].name);
    let stem = stem.split_once('-').map(|x| x.1.trim_end_matches(".log").to_string()).unwrap_or_default();
    let failed = select::apply(plan::release(&root()), &[], Some(&[stem])).expect("failed");
    assert_eq!(failed.steps.len(), 1);
}

#[test]
fn log_note_names_failed_tests_and_slow_tests() {
    let log = "     Running tests/shared_face_bodies.rs (t)\ntest a::slow_one has been running for over 60 seconds\ntest a::bad ... FAILED\ntest a::good ... ok\ntest result: FAILED. 1 passed\n";
    assert_eq!(
        exec::read_log(log, 101).expect("note"),
        "failed: tests/shared_face_bodies.rs [tests: a::bad] slow: a::slow_one (>60s)"
    );
    let ok = "test b::long has been running for over 120 seconds\ntest result: ok. 1 passed\n";
    assert_eq!(exec::read_log(ok, 0).expect("note"), "slow: b::long (>120s)");
}

#[test]
fn a_directory_suite_gets_a_heavy_step_only_when_a_module_holds_an_ignore() {
    // The live directory suite `crates/motion/tests/rest_adaptive` (`main.rs` with `mod sim;`): its `mod`
    // line alone no longer plans a heavy step (#3186). Its step follows the `#[ignore` text of its files.
    let entry = crate::suites::entry(&root(), "motion", "rest_adaptive");
    assert!(entry.ends_with("main.rs"), "rest_adaptive is a directory suite: {}", entry.display());
    let sources = crate::suites::sources(&entry).expect("suite sources");
    assert!(sources.len() > 1, "rest_adaptive declares a child module");
    let ignored = sources.iter().any(|s| scan::read(&s.path).contains("ignore"));
    let planned = heavy().iter().any(|s| s.name == "motion heavy: rest_adaptive");
    assert_eq!(planned, ignored, "rest_adaptive heavy step follows its ignored tests");
}

#[test]
fn every_crate_and_target_with_ignored_tests_is_selected_by_an_automatic_lane() {
    // #7823 and #7749: every workspace crate and test target holding an `#[ignore]` test must be
    // selected by at least one automatic lane in the release plan. `ui` is the one crate kept out
    // of `HEAVY_CRATES` because its ignored pixel goldens run in debug snapshot lanes and its other
    // ignored tests are opt-in manual evidence generators or live-AI network tests.
    const SEPARATE_IGNORED_CRATES: &[&str] = &["ui"];

    let root = root();
    let release = plan::release(&root);
    assert!(!plan::HEAVY_CRATES.contains(&"ui"), "ui uses dedicated debug snapshot lanes, not release heavy");
    assert!(
        release.steps.iter().any(|s| s.name == "ui snapshot lane (debug --ignored, cwd crates/ui)"
            && s.args.windows(2).any(|w| w == ["-p", "camcraft-ui"])
            && s.args.contains(&"--lib".to_string())
            && s.args.contains(&"--ignored".to_string())),
        "ui lib snapshot lane missing from release plan"
    );
    assert!(
        release.steps.iter().any(|s| s.name == "ui gpu_render snapshot lane (debug --ignored)"
            && s.args.windows(2).any(|w| w == ["-p", "camcraft-ui"])
            && s.args.windows(2).any(|w| w == ["--test", "gpu_render"])
            && s.args.contains(&"--ignored".to_string())),
        "ui gpu_render snapshot lane missing from release plan"
    );

    let build = release
        .steps
        .iter()
        .find(|s| s.name == "heavy build (release --no-run)")
        .expect("heavy prebuild");
    let mut rooted_checked = 0usize;

    for &d in plan::ALL_CRATES {
        if SEPARATE_IGNORED_CRATES.contains(&d) {
            continue;
        }
        let pkg = plan::pkg(d);
        let src_dir = root.join("crates").join(d).join("src");
        let has_src_ignored = scan::rs_files_recursive(&src_dir).into_iter().any(|file| {
            scan::test_fns(&scan::read(&file))
                .expect("scan src tests")
                .into_iter()
                .any(|t| t.ignored)
        });
        if has_src_ignored {
            assert!(plan::HEAVY_CRATES.contains(&d), "crate `{d}` has ignored tests in src/ but is not in HEAVY_CRATES");
            assert!(build.args.windows(2).any(|w| w == ["-p", pkg.as_str()]), "{pkg} missing from heavy prebuild");
            for label in ["lib", "bins"] {
                let flag = format!("--{label}");
                assert!(
                    release.steps.iter().any(|s| s.name == format!("{d} heavy: {label}")
                        && s.args.contains(&"--release".to_string())
                        && s.args.contains(&"--ignored".to_string())
                        && s.args.contains(&flag)),
                    "missing release heavy step `{d} heavy: {label}`"
                );
            }
        }

        let tests_dir = root.join("crates").join(d).join("tests");
        let roots_dir = tests_dir.join("roots");
        let bins = scan::binaries(&root, d);
        let root_map = crate::roots::map(&root, d).expect("test roots map");
        let mut ignored_bins = BTreeSet::new();
        for file in scan::rs_files_recursive(&tests_dir) {
            if file.starts_with(&roots_dir) {
                continue;
            }
            let has_ignored = scan::test_fns(&scan::read(&file))
                .expect("scan integration tests")
                .into_iter()
                .any(|t| t.ignored);
            if !has_ignored {
                continue;
            }
            let rel = file.strip_prefix(&tests_dir).expect("relative test path");
            let first = rel.components().next().expect("test entry component");
            let bin = first.as_os_str().to_string_lossy().trim_end_matches(".rs").to_string();
            assert!(
                bins.contains(&bin),
                "crates/{d}/tests/{} holds an #[ignore] test but `{bin}` is not a scanned test binary",
                rel.display()
            );
            ignored_bins.insert(bin);
        }
        if !ignored_bins.is_empty() {
            assert!(
                plan::HEAVY_CRATES.contains(&d),
                "crate `{d}` has ignored integration tests ({ignored_bins:?}) but is not in HEAVY_CRATES"
            );
            assert!(build.args.windows(2).any(|w| w == ["-p", pkg.as_str()]), "{pkg} missing from heavy prebuild");
        }
        for bin in ignored_bins {
            let name = format!("{d} heavy: {bin}");
            let step = release
                .steps
                .iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("missing release heavy step `{name}`"));
            assert!(step.args.contains(&"--release".to_string()), "{name}: missing --release");
            assert!(step.args.contains(&"--ignored".to_string()), "{name}: missing --ignored");
            assert!(step.args.windows(2).any(|w| w == ["-p", pkg.as_str()]), "{name}: wrong package");
            assert!(step.args.windows(2).any(|w| w == ["--test", bin.as_str()]), "{name}: wrong target");
            if let Some(root_target) = root_map.get(&bin) {
                let rewritten = crate::roots::rewrite(&root, &step.args).expect("rewrite rooted heavy step");
                assert!(
                    rewritten.windows(2).any(|w| w == ["--test", root_target.as_str()]),
                    "{name}: rewrite did not select root `{root_target}`: {rewritten:?}"
                );
                assert!(rewritten.contains(&"--ignored".to_string()), "{name}: rewrite lost --ignored: {rewritten:?}");
                let filter = format!("{}{bin}::", crate::roots::PREFIX);
                assert!(rewritten.contains(&filter), "{name}: rewrite missing filter `{filter}`: {rewritten:?}");
                rooted_checked += 1;
            }
        }
    }

    assert!(rooted_checked > 0, "expected rooted camcraft-app files_* heavy steps to be verified (#7749)");
    for want in [
        "pathkernel heavy: lib",
        "post heavy: script_probe",
        "sim heavy: fixture_laws",
        "sim heavy: gouge_laws",
        "sim heavy: rest_credit",
        "sim heavy: stock_field",
    ] {
        assert!(release.steps.iter().any(|s| s.name == want), "expected `{want}` in release heavy plan (#7823)");
    }
}
