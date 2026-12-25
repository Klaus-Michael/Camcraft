//! Pins the gate's plan selection (changed files -> planned steps), the slow list, the scanners and the
//! decision collection, on a throwaway workspace fixture.
//! Provenance: our own build law (AGENTS.md "Three gate tiers"), #748.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::plan::{self, SLOW_BINARIES, Step};
use crate::quick::{self, Diff, Quick};
use crate::{decisions, exec, parse_gate, scan, single, tier_plan};

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture() -> Fixture {
    static N: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "xtask-fixture-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let w = |rel: &str, text: &str| {
        let p = root.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).expect("fixture dir");
        }
        std::fs::write(p, text).expect("fixture file");
    };
    w(
        "crates/app/tests/ops.rs",
        "//! Ops suite.\n//! Gate map (M4.4): covers app::operation (area,\n//! boundary), app::commands.\n//!\nuse x;\n\n#[test]\nfn op_area() {\n    assert!(true);\n}\n\n/// Heavy.\n#[test]\n#[ignore = \"heavy lane\"]\nfn op_heavy() {\n    big();\n}\n",
    );
    w(
        "crates/app/tests/cmds.rs",
        "//! Gate map: covers app::commands, motion::finish3d.\n\n#[test]\nfn cmd_undo() {}\n",
    );
    w("crates/app/tests/center_cut_multiaxis.rs", "//! Gate map: covers app::multiaxis.\n");
    w("crates/app/src/operation/area.rs", "pub fn a() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn area_unit() {}\n}\n");
    w("crates/app/src/commands.rs", "pub fn c() {}\n");
    w("crates/motion/tests/finish3d.rs", "//! Gate map: covers motion::finish3d.\n#[test]\nfn f3d() {}\n");
    w("crates/motion/tests/waterline.rs", "//! Gate map: covers motion::waterline.\n");
    w("crates/ui/src/egui_app/tests/structural.rs", "#[test]\nfn op_area_label() {}\n");
    w("docs/decisions/README.md", "format\n");
    w("docs/decisions/12-b.md", "\u{feff}# 12 b\n\n");
    w("docs/decisions/9-a.md", "# 9 a\n");
    Fixture(root)
}

fn quick_plan(root: &Path, changed: &[&str], untracked: &[&str], hunks: &[(&str, &str)], heavy: bool) -> Quick {
    let changed: Vec<String> = changed.iter().map(|s| (*s).to_string()).collect();
    let untracked: Vec<String> = untracked.iter().map(|s| (*s).to_string()).collect();
    let hunks: Vec<(String, String)> = hunks.iter().map(|(f, h)| ((*f).into(), (*h).into())).collect();
    let provider = move |f: &str| -> Vec<String> {
        hunks.iter().filter(|(hf, _)| hf == f).map(|(_, h)| h.clone()).collect()
    };
    let before = |file: &str| std::fs::read_to_string(root.join(file)).ok();
    let diff = Diff { changed: &changed, untracked: &untracked, hunks: &provider, before: &before };
    quick::plan(root, &diff, heavy).expect("quick plan")
}

/// The test steps of a quick plan: its clippy step (#7702) is not a test step, and
/// `quick_lints_the_crates_the_diff_touches_with_d_warnings` pins it on its own.
fn steps(q: Quick) -> Vec<Step> {
    match q {
        Quick::Plan(p) => p
            .steps
            .into_iter()
            .filter(|s| s.args.first().is_none_or(|a| a != "clippy"))
            .collect(),
        Quick::Batch(f) => panic!("unexpected batch fallback on {f}"),
    }
}

fn line(s: &Step) -> String {
    format!("{}{} | {}", if s.in_ui { "[ui] " } else { "" }, s.name, s.args.join(" "))
}

#[test]
fn slow_list_is_pinned() {
    assert_eq!(
        SLOW_BINARIES,
        &["motion:finish3d", "motion:pivot5d", "motion:flow", "app:center_cut_multiaxis"]
    );
    assert!(plan::is_slow("app", "center_cut_multiaxis"));
    assert!(!plan::is_slow("motion", "waterline"));
}

#[test]
fn manifest_or_shared_crate_falls_back_to_batch() {
    let fx = fixture();
    for f in ["Cargo.toml", "Cargo.lock", ".cargo/config.toml", "crates/geometry/src/a.rs", "crates/cl/x"] {
        assert_eq!(quick_plan(&fx.0, &[f], &[], &[], false), Quick::Batch(f.into()), "{f}");
    }
}

#[test]
fn changed_test_fn_runs_exact_and_heavy_fn_only_builds() {
    let fx = fixture();
    let f = "crates/app/tests/ops.rs";
    // Line 9 is inside op_area; line 16 inside the ignored op_heavy.
    let heavy_only = [(f, "@@ -16,0 +16,1 @@")];
    let got: Vec<String> = steps(quick_plan(&fx.0, &[f], &[], &heavy_only, false)).iter().map(line).collect();
    assert_eq!(got, ["app build (--no-run) | test -j 6 -p camcraft-app --no-run --test ops"]);
    // With a plain fn changed too, the fn step compiles the suite: no separate build-only step.
    let hunks = [(f, "@@ -9 +9 @@"), (f, "@@ -16,0 +16,1 @@")];
    let got: Vec<String> = steps(quick_plan(&fx.0, &[f], &[], &hunks, false)).iter().map(line).collect();
    assert_eq!(got, ["app ops (1 fn) | test -j 6 -p camcraft-app --test ops -- --test-threads=6 --exact op_area"]);
    let heavy: Vec<String> = steps(quick_plan(&fx.0, &[f], &[], &hunks, true)).iter().map(line).collect();
    assert_eq!(heavy.len(), 2);
    assert_eq!(heavy[1], "app ops (1 fn, ignored, release) | test --release -j 6 -p camcraft-app --test ops -- --test-threads=6 --ignored --exact op_heavy");
}

#[test]
fn heavy_fn_in_a_second_binary_keeps_the_build_step() {
    // Review of #1952: a plain fn changed in cmds and a heavy fn changed in ops. The one fn step
    // compiles cmds only, so the build step must still compile ops.
    let fx = fixture();
    let (a, b) = ("crates/app/tests/cmds.rs", "crates/app/tests/ops.rs");
    let hunks = [(a, "@@ -4 +4 @@"), (b, "@@ -16,0 +16,1 @@")];
    let got: Vec<String> = steps(quick_plan(&fx.0, &[a, b], &[], &hunks, false)).iter().map(line).collect();
    assert_eq!(
        got,
        [
            "app build (--no-run) | test -j 6 -p camcraft-app --no-run --test ops --test cmds",
            "app cmds (1 fn) | test -j 6 -p camcraft-app --test cmds -- --test-threads=6 --exact cmd_undo",
        ]
    );
}

#[test]
fn suite_edit_outside_fns_and_new_suite_run_whole() {
    let fx = fixture();
    let f = "crates/app/tests/ops.rs";
    let got = steps(quick_plan(&fx.0, &[f], &[], &[(f, "@@ -5 +5 @@")], false));
    assert_eq!(line(&got[0]), "app suites: ops | test -j 6 -p camcraft-app --no-fail-fast --test ops -- --test-threads=6");
    let got = steps(quick_plan(&fx.0, &[f], &[f], &[], false));
    assert_eq!(got.len(), 1);
}

#[test]
fn src_module_maps_to_gate_mapped_suites() {
    let fx = fixture();
    // operation/area.rs: the submodule is named in ops.rs's map, so only ops runs, plus the lib.
    let got = steps(quick_plan(&fx.0, &["crates/app/src/operation/area.rs"], &[], &[], false));
    let got: Vec<String> = got.iter().map(line).collect();
    assert_eq!(got[0], "app build (--no-run) | test -j 6 -p camcraft-app --no-run --lib --test ops");
    assert_eq!(got[1], "app suites: lib | test -j 6 -p camcraft-app --no-fail-fast --lib -- --test-threads=6");
    assert_eq!(got[2], "app suites: ops | test -j 6 -p camcraft-app --no-fail-fast --test ops -- --test-threads=6");
    assert_eq!(got.len(), 3, "{got:?}");
    // commands.rs: both app suites name app::commands.
    let got = steps(quick_plan(&fx.0, &["crates/app/src/commands.rs"], &[], &[], false));
    let got: Vec<String> = got.iter().map(line).collect();
    assert_eq!(got[0], "app build (--no-run) | test -j 6 -p camcraft-app --no-run --lib --test cmds --test ops");
    assert_eq!(got[1..].iter().map(|s| s.split(" | ").next().unwrap_or("")).collect::<Vec<_>>(), ["app suites: lib", "app suites: cmds", "app suites: ops"]);
    // motion::finish3d is named by motion's own suite and, cross-crate, by app's cmds - slow or not,
    // quick runs what the map names.
    let got: Vec<String> =
        steps(quick_plan(&fx.0, &["crates/motion/src/finish3d.rs"], &[], &[], false)).iter().map(line).collect();
    // motion: one build, lib and finish3d; app: its single cmds suite runs without a separate build.
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(got[0].starts_with("motion build") && got[0].contains("--lib --test finish3d"), "{got:?}");
    assert!(got[1].starts_with("motion suites: lib") && got[2].starts_with("motion suites: finish3d"), "{got:?}");
    assert!(got[3].starts_with("app suites: cmds") && got[3].contains("--test cmds"), "{got:?}");
}

#[test]
fn shared_test_input_runs_every_suite_of_the_crate() {
    let fx = fixture();
    let got = steps(quick_plan(&fx.0, &["crates/motion/tests/common/mod.rs"], &[], &[], false));
    let got: Vec<String> = got.iter().map(line).collect();
    assert_eq!(got[0], "motion build (--no-run) | test -j 6 -p camcraft-motion --no-run --lib --test finish3d --test waterline");
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!(got[3], "motion suites: waterline | test -j 6 -p camcraft-motion --no-fail-fast --test waterline -- --test-threads=6");
}

#[test]
fn nothing_in_crates_plans_nothing_and_xtask_runs_its_own_tests() {
    let fx = fixture();
    let q = quick_plan(&fx.0, &["README.md"], &[], &[], false);
    let Quick::Plan(p) = q else { panic!("batch") };
    assert!(p.steps.is_empty());
    assert!(p.notes.iter().any(|n| n.contains("nothing in crates/ changed")));
    for file in ["xtask/src/main.rs", "AGENTS.md", "docs/process/testing.md"] {
        let got = steps(quick_plan(&fx.0, &[file], &[], &[], false));
        assert_eq!(line(&got[0]), "xtask unit tests | test -j 6 -p xtask -- --test-threads=6", "{file}");
    }
}

#[test]
fn quick_lints_the_crates_the_diff_touches_with_d_warnings() {
    // #7702: a green quick record did not cover `-D warnings`, and a reviewer paid a round trip for
    // it on #7679. The step is the batch step over the crates the diff reaches, and it comes last:
    // quick runs its steps one at a time, so the order costs no wall, and a crate that does not
    // compile fails in its own build step first.
    let fx = fixture();
    let f = "crates/app/tests/ops.rs";
    let Quick::Plan(p) = quick_plan(&fx.0, &[f], &[], &[(f, "@@ -5 +5 @@")], false) else { panic!("batch") };
    assert_eq!(
        line(p.steps.last().expect("a step")),
        "clippy -D warnings | clippy -j 6 -p camcraft-app --all-targets -- -D warnings"
    );
    // A cross-crate hit lints each crate that runs a step, in the order of the plan (not of the diff).
    let Quick::Plan(p) = quick_plan(&fx.0, &["crates/motion/src/finish3d.rs"], &[], &[], false) else {
        panic!("batch")
    };
    assert_eq!(
        line(p.steps.last().expect("a step")),
        "clippy -D warnings | clippy -j 6 -p camcraft-motion -p camcraft-app --all-targets -- -D warnings"
    );
    // A diff that reaches no crate plans no lint step: nothing to lint, nothing to pay.
    let Quick::Plan(p) = quick_plan(&fx.0, &["AGENTS.md"], &[], &[], false) else { panic!("batch") };
    assert!(!p.steps.iter().any(|s| s.args.first().is_some_and(|a| a == "clippy")), "{:?}", p.steps);
}

#[test]
fn batch_skips_slow_binaries_and_release_runs_everything() {
    let fx = fixture();
    let b: Vec<String> = plan::batch(&fx.0).steps.iter().map(line).collect();
    // Per-crate prebuilds, then one step for each test target (#1941, #2727); a SLOW_BINARIES binary has none in batch.
    assert!(b[0].starts_with("debug build: geometry (--no-run) | test -j 6 -p camcraft-geometry --no-run"), "{b:#?}");
    assert!(b.contains(&"app suites: cmds | test -j 6 -p camcraft-app --no-fail-fast --test cmds -- --test-threads=6".to_string()), "{b:#?}");
    assert!(b.contains(&"app suites: lib | test -j 6 -p camcraft-app --no-fail-fast --lib -- --test-threads=6".to_string()));
    assert!(b.contains(&"motion suites: waterline | test -j 6 -p camcraft-motion --no-fail-fast --test waterline -- --test-threads=6".to_string()));
    assert!(!b.iter().any(|s| s.starts_with("motion suites: finish3d") || s.starts_with("app suites: center_cut_multiaxis")), "{b:#?}");
    assert!(b.contains(&"[ui] ui suites: lib | test -j 6 -p camcraft-ui --no-fail-fast --lib -- --test-threads=6".to_string()), "{b:#?}");
    assert!(b.contains(&"xtask unit tests | test -j 6 -p xtask -- --test-threads=6".to_string()), "{b:#?}");
    assert!(b[b.len() - 2].starts_with("clippy -D warnings | clippy -j 6 -p camcraft-geometry -p camcraft-pathkernel -p camcraft-cl"));
    assert_eq!(b[b.len() - 1], format!("{} | ", crate::site_step::NAME), "#4133: batch ends with the site tests");
    let r: Vec<String> = plan::release(&fx.0).steps.iter().map(line).collect();
    // Two prebuilds, then one step for each target (#1941): lib, bins and doc of ALL_CRATES plus the 5 fixture
    // binaries (3 app, 2 motion); clippy; heavy lib+bins+doc of every HEAVY_CRATES member plus app's ops
    // binary (the only fixture binary holding an ignore); one check for each known-fail source marker;
    // the site tests (#4133); 2 snapshot lanes.
    let checks = crate::known_fail::of(&crate::known_fail::entries(&fx.0), "motion", "lib").len();
    assert_eq!(r.len(), 2 + (plan::ALL_CRATES.len() * 3 + 5) + 1 + (plan::HEAVY_CRATES.len() * 3 + 1) + checks + 1 + 2);
    assert_eq!(r[r.len() - 3], format!("{} | ", crate::site_step::NAME));
    assert!(r.iter().any(|s| s.starts_with("kernel suites")));
    assert_eq!(r[r.len() - 2], "[ui] ui snapshot lane (debug --ignored, cwd crates/ui) | test -j 6 -p camcraft-ui --lib --no-fail-fast -- --test-threads=6 --ignored snapshot");
    assert_eq!(r[r.len() - 1], "[ui] ui gpu_render snapshot lane (debug --ignored) | test -j 6 -p camcraft-ui --test gpu_render --no-fail-fast -- --test-threads=6 --ignored snapshot");
}

#[test]
fn release_without_snapshots_drops_only_the_pixel_lanes() {
    // #1413: cut.yml's Linux runner runs `gate release --no-snapshots`; every other lane stays.
    let fx = fixture();
    let full: Vec<String> = plan::release(&fx.0).steps.iter().map(line).collect();
    let p = plan::release_with(&fx.0, false);
    let r: Vec<String> = p.steps.iter().map(line).collect();
    assert_eq!(r, full[..full.len() - 2].to_vec());
    assert!(r.iter().all(|s| !s.contains("snapshot")), "{r:#?}");
    assert!(r.iter().any(|s| s.starts_with("app heavy: lib")));
    assert!(p.notes.iter().any(|n| n.contains("--no-snapshots")));
    let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    assert!(parse_gate(&a("release --no-snapshots --dry-run")).expect("release").no_snapshots);
    assert!(!parse_gate(&a("release")).expect("release").no_snapshots);
    assert!(parse_gate(&a("batch --no-snapshots")).is_err());
}

#[test]
fn gate_no_snapshots_reaches_the_release_plan() {
    // #1413 review: `gate()` builds its non-quick plan through `tier_plan`; the flag must reach it.
    let fx = fixture();
    let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    let lines = |p: plan::Plan| p.steps.iter().map(line).collect::<Vec<_>>();
    let off = lines(tier_plan(&fx.0, &parse_gate(&a("release --no-snapshots")).expect("args")));
    let on = lines(tier_plan(&fx.0, &parse_gate(&a("release")).expect("args")));
    assert!(off.iter().all(|s| !s.contains("snapshot")), "{off:#?}");
    assert!(on.iter().any(|s| s.contains("snapshot")), "{on:#?}");
    assert_eq!(on, lines(plan::release(&fx.0)));
}

#[test]
fn single_test_finds_suite_and_lib_fns() {
    let fx = fixture();
    let f = single::Filter { name: "op_area", krate: None, binary: None, exact: true };
    let got: Vec<String> = single::plan(&fx.0, &f).expect("plan").steps.iter().map(line).collect();
    assert_eq!(got, ["app ops | test -j 6 -p camcraft-app --test ops -- --test-threads=6 --exact op_area"]);
    // Substring: the ui structural fn lives in a src/ `tests` module, so it is a lib test.
    let f = single::Filter { name: "area", krate: None, binary: None, exact: false };
    let got: Vec<String> = single::plan(&fx.0, &f).expect("plan").steps.iter().map(line).collect();
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(got.contains(&"[ui] ui lib | test -j 6 -p camcraft-ui --lib -- --test-threads=6 area".to_string()));
    let f = single::Filter { name: "op_heavy", krate: Some("camcraft-app"), binary: Some("ops"), exact: true };
    let got: Vec<String> = single::plan(&fx.0, &f).expect("plan").steps.iter().map(line).collect();
    assert_eq!(got, ["app ops (ignored, release) | test --release -j 6 -p camcraft-app --test ops -- --test-threads=6 --ignored --exact op_heavy"]);
    let f = single::Filter { name: "nope", krate: None, binary: None, exact: false };
    assert!(single::plan(&fx.0, &f).is_err());
}

#[test]
fn test_fn_spans_cover_attrs_through_closing_brace() {
    let text = "/// doc\n#[test]\n#[ignore]\nfn a() {\n    if x { y(); }\n}\n#[test]\npub async fn b() { }\n";
    let got = scan::test_fns(text).expect("scan");
    assert_eq!(got.len(), 2);
    assert_eq!((got[0].name.as_str(), got[0].start, got[0].end, got[0].ignored), ("a", 1, 6, true));
    assert_eq!((got[1].name.as_str(), got[1].start, got[1].end, got[1].ignored), ("b", 7, 8, false));
    assert_eq!(scan::gate_map("//! x\n//! Gate map: covers a,\n//! b.\n//!\n//! c\n").expect("map"), "//! Gate map: covers a, //! b.");
}

#[test]
fn cli_parses_the_gate_forms() {
    let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    let g = parse_gate(&a("quick --base origin/main --heavy --dry-run")).expect("quick");
    assert_eq!((g.tier.as_str(), g.base.as_str(), g.heavy, g.dry), ("quick", "origin/main", true, true));
    let g = parse_gate(&a("test op_area --crate app --binary ops --exact --plan")).expect("test");
    assert_eq!(g.filter.as_deref(), Some("op_area"));
    assert_eq!((g.krate.as_deref(), g.binary.as_deref(), g.exact, g.dry), (Some("app"), Some("ops"), true, true));
    assert_eq!(parse_gate(&[]).expect("default").tier, "quick");
    assert!(parse_gate(&a("nightly")).is_err());
    assert!(parse_gate(&a("test")).is_err());
    assert!(parse_gate(&a("test a.b")).is_err());
}

#[test]
fn decisions_gathered_in_issue_order_and_removed() {
    let fx = fixture();
    assert!(decisions::collect(&fx.0, "1.2").is_err());
    let msg = decisions::collect(&fx.0, "0.17.0").expect("collect");
    assert_eq!(msg, "collected 2 decision file(s) into RECOMMENDED.md");
    let text = std::fs::read_to_string(fx.0.join("RECOMMENDED.md")).expect("read");
    assert_eq!(text, "\n## v0.17.0 - decisions gathered at the cut\n\n# 9 a\n\n# 12 b\n");
    assert!(fx.0.join("docs/decisions/README.md").is_file());
    assert_eq!(decisions::collect(&fx.0, "0.17.0").expect("again"), "no decision files to collect");
}

#[test]
fn log_names_stamps_and_notes_match_the_old_script() {
    assert_eq!(exec::log_name(3, "app ops (1 fn)"), "03-app_ops_1_fn_.log");
    assert_eq!(exec::stamp(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_794_355_200)), "20261111-000000");
    let log = "     Running tests\\ops.rs (target)\ntest result: FAILED. 1 passed\n";
    assert_eq!(exec::read_log(log, 101).expect("note"), "failed: tests\\ops.rs");
    assert_eq!(exec::read_log("error: could not compile `x`\n", 101).expect("note"), "compile error (no rustc error line, exit 101)");
    assert_eq!(exec::read_log("", 0).expect("note"), "");
}

#[test]
fn gpu_reporting_names_captured_skips_instead_of_claiming_parity() {
    let log = "running 2 tests\ntest cpu ... ok\ntest parity ... ok\n\nsuccesses:\n\n---- parity stdout ----\n*** cut_onto: GPU parity SKIPPED - NOT a pass: no graphics adapter: unavailable ***\n\nsuccesses:\n    cpu\n    parity\ntest result: ok. 2 passed; 0 failed\n";
    let note = exec::read_log(log, 0).expect("note");
    assert!(note.contains("SKIPPED (no adapter): parity"), "{note}");
    assert!(note.contains("1 GPU test(s) not exercised"), "{note}");
}

#[test]
fn gpu_reporting_retains_actual_adapter_identity_and_skip_reasons() {
    for kind in ["software", "hardware", "unknown"] {
        let log = format!("---- parity stdout ----\nGPU adapter: {kind} \"test fixture\" via Vulkan\n");
        assert!(exec::read_log(&log, 0).unwrap().contains(&format!("GPU adapter: {kind} \"test fixture\" via Vulkan")));
    }
    let log = "---- off stdout ----\n*** cut_parity: GPU path SKIPPED - NOT a pass: CAMCRAFT_COMPUTE=off ***\n---- absent stdout ----\n*** suite: SKIPPED (no adapter) - NOT a pass ***\n*** suite: SKIPPED (no adapter) - NOT a pass ***\n";
    let note = exec::read_log(log, 0).unwrap();
    assert!(note.contains("2 GPU test(s) not exercised"), "{note}");
    assert!(note.contains("SKIPPED (GPU unavailable): off"), "{note}");
    assert!(note.contains("SKIPPED (no adapter): absent"), "{note}");
    assert_eq!(exec::read_log("---- parity stdout ----\nno diagnostic\n", 0).unwrap(), "");
    assert_eq!(exec::read_log("---- fixture stdout ----\nerror: could not compile `synthetic fixture`\n", 0).unwrap(), "");
    let fail = "test parity ... FAILED\n---- parity stdout ----\nCAMCRAFT_REQUIRE_GPU=1 but no graphics adapter\ntest result: FAILED\n";
    let note = exec::read_log(fail, 101).unwrap();
    assert!(note.contains("failed:"));
    assert!(!note.contains("SKIPPED"));
}

#[test]
fn a_change_in_the_test_after_a_brace_string_is_attributed_to_it() {
    let fx = fixture();
    let f = "crates/app/tests/brace.rs";
    let text = "//! Gate map: covers app::x.\n#[test]\nfn first() {\n    refuse(\"{\");\n}\n\n#[test]\nfn second() {\n    run();\n}\n";
    let p = fx.0.join(f);
    std::fs::write(&p, text).expect("write");
    // Line 9 is inside `second`; it must not be blamed on `first` or run the suite whole.
    let got: Vec<String> = steps(quick_plan(&fx.0, &[f], &[], &[(f, "@@ -9 +9 @@")], false)).iter().map(line).collect();
    assert_eq!(got, ["app brace (1 fn) | test -j 6 -p camcraft-app --test brace -- --test-threads=6 --exact second"]);
}

/// #4055 pin: a source change in the path kernel plans the kernel's own suites, and the suites of the
/// crates above it whose Gate map names the changed module (on the real workspace, not the fixture). The
/// quick gate has no reverse-dependency fan-out: a suite of motion or app joins when its map names a
/// `pathkernel::` module. Today only app's `offset_pass_start` does (the switch, `pathkernel::engine`).
#[test]
fn a_pathkernel_change_plans_its_suites_and_the_mapped_app_suite() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let plan = |f: &str| -> Vec<String> { steps(quick_plan(&root, &[f], &[], &[], false)).iter().map(line).collect() };
    let got = plan("crates/pathkernel/src/engine.rs");
    assert!(got.iter().any(|s| s.starts_with("pathkernel suites: lib")), "{got:#?}");
    assert!(got.iter().any(|s| s.starts_with("app suites: offset_pass_start")), "{got:#?}");
    let got = plan("crates/pathkernel/src/verdict.rs");
    assert!(got.iter().any(|s| s.starts_with("pathkernel suites: lib")), "{got:#?}");
}
