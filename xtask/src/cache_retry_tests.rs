//! Tests of the mid-build retry of a gate cargo step (#1690): a step that fails because the sccache
//! client lost its server runs once more without the wrapper; a code failure stays red.
//! Provenance: issue #1690 (the sccache server died during a gate build).

use crate::cache_probe;

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::Duration;

    use crate::cache_probe;
    use crate::cache_probe_tests::unix::again_while_busy;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("xtask-cache-retry-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("temp dir");
            Self(dir)
        }
        fn write_exe(&self, name: &str, body: &str) -> String {
            let p = self.0.join(name);
            std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).expect("write script");
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            p.to_string_lossy().into_owned()
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn run_fake_cargo(
        fx: &TempDir,
        cargo_bin: &str,
        env: Vec<(&'static str, String)>,
        sccache_active: bool,
        expect_fail: bool,
        capture: Option<&std::path::Path>,
    ) -> (cache_probe::CargoOutcome, Vec<String>, std::path::PathBuf) {
        let log = fx.0.join("01-step.log");
        let args = vec!["clippy".to_string()];
        let mut retries = Vec::new();
        // A start refused as "text file busy" is the test binary's own race (#5648), not the step's.
        let out = again_while_busy(|| {
            retries.clear();
            cache_probe::run_cargo_with_retry(
                cache_probe::CargoCall {
                    cargo_bin,
                    env: env.clone(),
                    sccache_active,
                    expect_fail,
                    args: &args,
                    dir: &fx.0,
                    log_path: &log,
                    capture,
                    limit: Duration::from_secs(30),
                },
                |reason| retries.push(reason.to_string()),
            )
        })
        .expect("run cargo");
        (out, retries, log)
    }

    fn fake_cargo_body(count_file: &std::path::Path, on_wrapped: &str, on_plain: &str) -> String {
        let c = count_file.display();
        format!(
            "echo 1 >> \"{c}\"\n\
             if [ -n \"$RUSTC_WRAPPER\" ]; then\n\
             {on_wrapped}\n\
             else\n\
             {on_plain}\n\
             fi"
        )
    }

    #[test]
    fn a_healthy_probe_followed_by_transport_failure_retries_once_without_wrapper() {
        let fx = TempDir::new("healthy-then-fail");
        let wrapper = fx.write_exe("sccache", "exit 0");
        let count = fx.0.join("calls");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(
                &count,
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: Failed to read response header' >&2\n\
                 echo 'Connection reset by peer (os error 104)' >&2\n\
                 echo 'error: could not compile `camcraft-ui`' >&2\n\
                 exit 101",
                "echo 'Finished `dev` profile' >&2\nexit 0",
            ),
        );
        // Step 1: start-of-step probe succeeds and keeps sccache enabled.
        let choice = cache_probe::decide(Some(&wrapper), None, false, false);
        let (env, line) = cache_probe::resolve(choice, false, |w| {
            again_while_busy(|| cache_probe::probe(w, "rustc", Duration::from_secs(10)))
        });
        assert_eq!(line, None);
        assert!(cache_probe::uses_sccache(&env, None));

        // Step 2: cargo fails mid-build with a transport failure -> retried once with RUSTC_WRAPPER="".
        let (out, retries, log) = run_fake_cargo(&fx, &cargo_bin, env, true, false, None);
        assert_eq!((out.code, out.stalled), (0, false), "{}", out.log);
        assert_eq!(retries, ["Failed to read response header"]);
        assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 2);
        assert!(!crate::select::log_failed(&out.log), "retry log must read green for --failed:\n{}", out.log);
        let saved = std::fs::read_to_string(cache_probe::failed_log_path(&log)).expect("preserved sccache failure log");
        assert!(saved.contains("Failed to read response header"), "{saved}");

        // Step 3: once broken, later steps skip probing and build with RUSTC_WRAPPER cleared.
        let next = cache_probe::decide(Some(&wrapper), None, false, false);
        let (next_env, next_line) = cache_probe::resolve(next, true, |_| panic!("probed again after mid-build failure"));
        assert_eq!((next_env, next_line), (cache_probe::off(), None));
    }

    #[test]
    fn a_failed_retry_keeps_the_step_red_without_a_second_retry() {
        let fx = TempDir::new("retry-fails");
        let count = fx.0.join("calls");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(
                &count,
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: The server looks like it shut down unexpectedly' >&2\n\
                 exit 101",
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: The server looks like it shut down unexpectedly' >&2\n\
                 echo 'error: could not compile `camcraft-geometry`' >&2\n\
                 exit 101",
            ),
        );
        let env = vec![("RUSTC_WRAPPER", "/bin/sccache".into())];
        let (out, retries, _) = run_fake_cargo(&fx, &cargo_bin, env, true, false, None);
        assert_eq!(out.code, 101);
        assert_eq!(retries, ["The server looks like it shut down unexpectedly"]);
        assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 2);
        assert!(crate::select::log_failed(&out.log), "{}", out.log);
    }

    #[test]
    fn compiler_and_clippy_errors_are_not_retried() {
        for (tag, err_line) in [
            ("rustc", "error[E0308]: mismatched types"),
            ("clippy", "error: this function has too many arguments (clippy::too_many_arguments)"),
        ] {
            let fx = TempDir::new(tag);
            let count = fx.0.join("calls");
            let body = format!("echo '{err_line}' >&2\necho 'error: could not compile `camcraft-app`' >&2\nexit 101");
            let cargo_bin = fx.write_exe("cargo", &fake_cargo_body(&count, &body, "exit 0"));
            let env = vec![("RUSTC_WRAPPER", "/bin/sccache".into())];
            let (out, retries, _) = run_fake_cargo(&fx, &cargo_bin, env, true, false, None);
            assert_eq!(out.code, 101, "{tag}");
            assert!(retries.is_empty(), "{tag}: {retries:?}");
            assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 1, "{tag}");
            assert!(crate::select::log_failed(&out.log), "{tag}: {}", out.log);
        }
    }

    #[test]
    fn a_failed_test_quoting_the_client_error_stays_red_without_a_retry() {
        let fx = TempDir::new("failed-test-quotes-client");
        let count = fx.0.join("calls");
        let quoted = fx.0.join("test-output.txt");
        std::fs::write(&quoted, super::FAILED_TEST_QUOTING_CLIENT).expect("write test output");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(&count, &format!("cat \"{}\" >&2\nexit 101", quoted.display()), "exit 0"),
        );
        let env = vec![("RUSTC_WRAPPER", "/bin/sccache".into())];
        let (out, retries, log) = run_fake_cargo(&fx, &cargo_bin, env, true, false, None);
        assert_eq!((out.code, out.stalled), (101, false), "{}", out.log);
        assert!(retries.is_empty(), "{retries:?}");
        assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 1);
        assert!(!cache_probe::failed_log_path(&log).exists());
        assert!(out.log.contains("test result: FAILED"), "{}", out.log);
    }

    #[test]
    fn known_fail_step_is_not_retried() {
        let fx = TempDir::new("expect-fail");
        let count = fx.0.join("calls");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(
                &count,
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: Failed to read response header' >&2\n\
                 exit 101",
                "exit 0",
            ),
        );
        let env = vec![("RUSTC_WRAPPER", "/bin/sccache".into())];
        let (out, retries, _) = run_fake_cargo(&fx, &cargo_bin, env, true, true, None);
        assert_eq!(out.code, 101);
        assert!(retries.is_empty());
        assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 1);
    }

    #[test]
    fn recording_build_captures_json_from_the_retry() {
        let fx = TempDir::new("json-capture");
        let count = fx.0.join("calls");
        let json_path = fx.0.join("01-step.json");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(
                &count,
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: Connection reset by peer (os error 104)' >&2\n\
                 exit 101",
                "printf '{\"reason\":\"build-finished\",\"success\":true}\\n'\nexit 0",
            ),
        );
        let env = vec![("RUSTC_WRAPPER", "/bin/sccache".into())];
        let (out, retries, _) = run_fake_cargo(&fx, &cargo_bin, env, true, false, Some(&json_path));
        assert_eq!(out.code, 0, "{}", out.log);
        assert_eq!(retries, ["Connection reset by peer"]);
        let captured = out.json.expect("json capture").expect("json read");
        assert!(captured.contains("\"build-finished\""), "{captured}");
        assert!(!json_path.exists(), "json capture file removed after drop");
    }

    #[test]
    fn a_transport_failure_retry_keeps_the_step_env() {
        let fx = TempDir::new("retry-keeps-step-env");
        let count = fx.0.join("calls");
        let dumped = fx.0.join("env.txt");
        let cargo_bin = fx.write_exe(
            "cargo",
            &fake_cargo_body(
                &count,
                "echo 'sccache: error: failed to execute compile' >&2\n\
                 echo 'sccache: caused by: Failed to read response header' >&2\n\
                 exit 101",
                &format!(
                    "echo \"CAMCRAFT_REQUIRE_GPU=$CAMCRAFT_REQUIRE_GPU\" >> \"{}\"\necho 'Finished `dev` profile' >&2\nexit 0",
                    dumped.display()
                ),
            ),
        );
        // The release GPU snapshot lane env must survive the one retry (#7890, #8014).
        let env = vec![
            ("RUSTC_WRAPPER", "/bin/sccache".to_string()),
            ("CAMCRAFT_REQUIRE_GPU", "1".to_string()),
        ];
        let (out, retries, _) = run_fake_cargo(&fx, &cargo_bin, env, true, false, None);
        assert_eq!(out.code, 0, "{}", out.log);
        assert_eq!(retries, ["Failed to read response header"]);
        assert_eq!(std::fs::read_to_string(&count).unwrap_or_default().lines().count(), 2);
        let env_dump = std::fs::read_to_string(&dumped).expect("the retry call must run and dump its env");
        assert_eq!(env_dump.trim(), "CAMCRAFT_REQUIRE_GPU=1", "the retry call lost the step env: {env_dump}");
    }
}

#[test]
fn transport_failure_requires_sccache_error_and_transport_phrase() {
    let codex_log = "sccache: error: failed to execute compile\n\
                     sccache: caused by: Failed to read response header\n\
                     sccache: caused by: Connection reset by peer (os error 104)\n\
                     error: could not compile `camcraft-ui`";
    assert_eq!(cache_probe::transport_reason(codex_log), Some("Failed to read response header"));

    let mk_log = "sccache: error: failed to execute compile\n\
                  sccache: caused by: Connection reset by peer (os error 104)\n\
                  sccache: caused by: The server looks like it shut down unexpectedly\n\
                  error: could not compile `camcraft-geometry`";
    assert_eq!(cache_probe::transport_reason(mk_log), Some("The server looks like it shut down unexpectedly"));

    let send_recv_log = "sccache: error: Failed to send data to or receive data from server";
    assert_eq!(
        cache_probe::transport_reason(send_recv_log),
        Some("Failed to send data to or receive data from server")
    );

    assert_eq!(cache_probe::transport_reason("error[E0308]: mismatched types\nerror: could not compile `x`"), None);
    assert_eq!(cache_probe::transport_reason("error: clippy::too_many_arguments"), None);
    // Test failure quoting the message without an sccache client error line must not trigger a retry.
    assert_eq!(cache_probe::transport_reason("panicked at 'Failed to read response header'"), None);
}

/// The reviewer's probe log (#6850): a failed test that prints captured sccache client lines.
const FAILED_TEST_QUOTING_CLIENT: &str = "running 1 test\n\
     test probe::quotes_client ... FAILED\n\
     \n\
     failures:\n\
     ---- probe::quotes_client stdout ----\n\
     thread 'probe::quotes_client' panicked at src/probe.rs:3:5:\n\
     sccache: error: failed to execute compile\n\
     sccache: caused by: Failed to read response header\n\
     \n\
     test result: FAILED. 0 passed; 1 failed; 0 ignored\n\
     error: test failed, to rerun pass `--lib`";

#[test]
fn a_failed_test_quoting_the_client_error_is_not_a_transport_failure() {
    assert_eq!(cache_probe::transport_reason(FAILED_TEST_QUOTING_CLIENT), None);
    // Cargo's `Running` header alone (harness started, its output cut) also means no wrapper failure.
    let running = "     Running unittests src/lib.rs (target/debug/deps/x-1)\n\
                   sccache: error: failed to execute compile\n\
                   sccache: caused by: Failed to read response header";
    assert_eq!(cache_probe::transport_reason(running), None);
    let doc = "   Doc-tests x\nsccache: error: failed to execute compile\nsccache: caused by: Broken pipe";
    assert_eq!(cache_probe::transport_reason(doc), None);
}

#[test]
fn a_client_error_mixed_with_a_rustc_diagnostic_is_not_retried() {
    let log = "sccache: error: failed to execute compile\n\
               sccache: caused by: Failed to read response header\n\
               error[E0308]: mismatched types\n\
               \x20--> src/x.rs:1:1\n\
               error: could not compile `x`";
    assert_eq!(cache_probe::transport_reason(log), None);
}

#[test]
fn a_clippy_diagnostic_quoting_client_lines_is_not_retried() {
    let log = "error: this function has too many arguments (8/7)\n\
               \x20 --> src/lib.rs:4:1\n\
               \x20  |\n\
               \x20  = help: sccache: error: failed to execute compile\n\
               sccache: error: failed to execute compile\n\
               sccache: caused by: Connection reset by peer (os error 104)\n\
               error: could not compile `x` (lib) due to 1 previous error";
    assert_eq!(cache_probe::transport_reason(log), None);
}

#[test]
fn a_transport_phrase_outside_a_client_line_is_not_retried() {
    let log = "sccache: error: failed to execute compile\n\
               note: Failed to read response header\n\
               Connection reset by peer (os error 104)\n\
               error: could not compile `x`";
    assert_eq!(cache_probe::transport_reason(log), None);
}

#[test]
fn a_real_client_failure_with_could_not_compile_is_retried() {
    let log = "   Compiling camcraft-ui v0.1.0\n\
               sccache: error: failed to execute compile\n\
               sccache: caused by: Failed to read response header\n\
               error: could not compile `camcraft-ui` (lib)";
    assert_eq!(cache_probe::transport_reason(log), Some("Failed to read response header"));
    // A verbose cargo `Running `rustc ...`` line is a build line, not a test harness.
    let verbose = format!("     Running `/usr/bin/sccache rustc --crate-name x`\n{log}");
    assert_eq!(cache_probe::transport_reason(&verbose), Some("Failed to read response header"));
}

#[test]
fn uses_sccache_checks_wrapper_override_and_inherited() {
    assert!(cache_probe::uses_sccache(&[("RUSTC_WRAPPER", "/bin/sccache".into())], None));
    assert!(cache_probe::uses_sccache(&[], Some("/opt/sccache")));
    assert!(!cache_probe::uses_sccache(&cache_probe::off(), Some("/opt/sccache")));
    assert!(!cache_probe::uses_sccache(&[], Some("/usr/bin/ccache")));
    assert!(!cache_probe::uses_sccache(&[], None));
}

#[test]
fn retry_env_keeps_the_step_env_and_clears_the_wrapper() {
    let env = vec![
        ("CAMCRAFT_REQUIRE_GPU", "1".to_string()),
        ("RUSTC_WRAPPER", "/bin/sccache".to_string()),
        ("SCCACHE_CACHE_SIZE", "20G".to_string()),
    ];
    let retry = cache_probe::retry_env(&env);
    assert!(retry.contains(&("CAMCRAFT_REQUIRE_GPU", "1".to_string())), "the retry env must keep the step env: {retry:?}");
    assert!(!retry.iter().any(|(k, _)| *k == "SCCACHE_CACHE_SIZE"), "the retry env must drop the cache size: {retry:?}");
    assert_eq!(retry.last(), Some(&("RUSTC_WRAPPER", String::new())), "the retry env must end with the wrapper off: {retry:?}");
}
