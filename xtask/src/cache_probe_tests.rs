//! Tests of the compile-cache check (#1690): a broken sccache gives a build without the wrapper, and
//! `CAMCRAFT_NO_SCCACHE=1` also removes an inherited sccache wrapper.
//! Provenance: issue #1690 (the sccache server died, and the gate failed before the build).

use std::time::Duration;

use crate::cache_probe::{self, Cache};

fn on(w: &str) -> Vec<(&'static str, String)> {
    vec![("RUSTC_WRAPPER", w.to_string()), ("SCCACHE_CACHE_SIZE", "20G".to_string())]
}

#[test]
fn sccache_is_known_by_its_file_name() {
    assert!(cache_probe::is_sccache("/usr/local/bin/sccache"));
    assert!(cache_probe::is_sccache("C:/tools/sccache.exe"));
    assert!(cache_probe::is_sccache("sccache"));
    assert!(!cache_probe::is_sccache("/usr/bin/ccache"));
    assert!(!cache_probe::is_sccache(""));
}

#[test]
fn the_gate_probes_each_sccache_that_would_wrap_rustc() {
    // The gate sets sccache itself: probe it, and keep the size cap for the healthy case.
    assert_eq!(
        cache_probe::decide(Some("/bin/sccache"), None, false, false),
        Cache::Probe { wrapper: "/bin/sccache".into(), env: on("/bin/sccache") }
    );
    // An inherited sccache wrapper is probed too (the runner of #1690 set it); the gate adds nothing.
    assert_eq!(
        cache_probe::decide(None, Some("/opt/sccache"), false, false),
        Cache::Probe { wrapper: "/opt/sccache".into(), env: vec![] }
    );
    // No sccache, another wrapper, or an empty wrapper: nothing to probe, nothing changes.
    assert_eq!(cache_probe::decide(None, None, false, false), Cache::Plain(vec![]));
    assert_eq!(cache_probe::decide(Some("/bin/sccache"), Some("/bin/ccache"), false, false), Cache::Plain(vec![]));
    assert_eq!(cache_probe::decide(Some("/bin/sccache"), Some(""), false, false), Cache::Plain(vec![]));
    // The opt-out without an inherited wrapper: no wrapper is added.
    assert_eq!(cache_probe::decide(Some("/bin/sccache"), None, true, false), Cache::Plain(vec![]));
}

#[test]
fn the_opt_out_removes_an_inherited_sccache_wrapper() {
    // Before #1690, CAMCRAFT_NO_SCCACHE=1 left an inherited RUSTC_WRAPPER=sccache in place.
    let c = cache_probe::decide(Some("/bin/sccache"), Some("/bin/sccache"), true, false);
    assert_eq!(c, Cache::Cleared);
    let (env, line) = cache_probe::resolve(c, false, |_| panic!("a cleared wrapper is not probed"));
    assert_eq!(env, [("RUSTC_WRAPPER", String::new())]);
    assert!(line.is_some_and(|l| l.contains("CAMCRAFT_NO_SCCACHE=1")));
    // A wrapper that is not sccache is the caller's choice: the opt-out does not touch it.
    assert_eq!(cache_probe::decide(None, Some("/bin/ccache"), true, false), Cache::Plain(vec![]));
}

#[test]
fn a_failed_probe_builds_without_the_wrapper_and_says_why() {
    let c = || Cache::Probe { wrapper: "/bin/sccache".into(), env: on("/bin/sccache") };
    let (env, line) = cache_probe::resolve(c(), false, |_| Ok(()));
    assert_eq!((env, line), (on("/bin/sccache"), None));
    let (env, line) = cache_probe::resolve(c(), false, |_| Err("Failed to read response header".into()));
    assert_eq!(env, cache_probe::off());
    let line = line.unwrap_or_default();
    assert!(line.contains("Failed to read response header") && line.contains("without it"), "{line}");
    // After one failure in a run, the later calls do not probe again.
    let (env, line) = cache_probe::resolve(c(), true, |_| panic!("probed again"));
    assert_eq!((env, line), (cache_probe::off(), None));
    // A plain choice never probes.
    let (env, _) = cache_probe::resolve(Cache::Plain(vec![]), false, |_| panic!("probed a plain call"));
    assert!(env.is_empty());
}

#[test]
fn the_probe_names_a_wrapper_that_does_not_start() {
    let err = cache_probe::probe("/no/such/dir/sccache", "rustc", Duration::from_secs(5)).unwrap_err();
    assert!(err.contains("did not start"), "{err}");
}

#[test]
fn the_compile_cache_is_enabled_only_when_sccache_exists_and_nobody_chose_otherwise() {
    let on = crate::exec::cache_env(Some("/bin/sccache"), false, false, false);
    assert_eq!(on, [("RUSTC_WRAPPER", "/bin/sccache".to_string()), ("SCCACHE_CACHE_SIZE", "20G".to_string())]);
    // A machine without sccache builds exactly as before.
    assert!(crate::exec::cache_env(None, false, false, false).is_empty());
    // A wrapper the caller already set, or the opt-out, wins.
    assert!(crate::exec::cache_env(Some("/bin/sccache"), true, false, false).is_empty());
    assert!(crate::exec::cache_env(Some("/bin/sccache"), false, true, false).is_empty());
    // A size the caller chose is not overridden.
    assert_eq!(crate::exec::cache_env(Some("/bin/sccache"), false, false, true), [("RUSTC_WRAPPER", "/bin/sccache".to_string())]);
}

#[test]
fn packaging_build_clears_compiler_wrappers() {
    // Both wrapper variables set: both are removed from the packaging build's environment (#935).
    let both = crate::exec::packaging_env_clear(|_| true);
    assert_eq!(both, ["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER"]);
    // Only the one that is set is named; none set, nothing to clear.
    assert_eq!(crate::exec::packaging_env_clear(|v| v == "CARGO_BUILD_RUSTC_WRAPPER"), ["CARGO_BUILD_RUSTC_WRAPPER"]);
    assert!(crate::exec::packaging_env_clear(|_| false).is_empty());
}

#[cfg(unix)]
pub(crate) mod unix {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    use crate::cache_probe;

    /// A fake wrapper script in a fresh temp directory, removed on drop.
    struct Fake(PathBuf);
    impl Fake {
        fn new(tag: &str, body: &str) -> Fake {
            let dir = std::env::temp_dir().join(format!("xtask-cache-probe-{tag}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("temp dir");
            let path = dir.join("sccache");
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write script");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }
        fn path(&self) -> String {
            self.0.join("sccache").to_string_lossy().into_owned()
        }
    }
    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The probe of the fake wrapper `f`, started again while its start is refused as "text file busy"
    /// (#5648). The kernel does not run a file that some process holds open for writing. A test thread
    /// that forks while this one writes the script holds a copy of that open file from its fork to its
    /// exec, so the start can be refused although the script is closed here. The refusal is the test
    /// binary's own; it says nothing about the probe.
    fn probe(f: &Fake, limit: Duration) -> Result<(), String> {
        again_while_busy(|| cache_probe::probe(&f.path(), "rustc", limit))
    }

    /// `start()`, called again after 10 ms while it fails with os error 26 (ETXTBSY), for 2 s at most.
    /// Also used by the retry tests of `cache_retry_tests`, which start fake scripts in the same way.
    pub(crate) fn again_while_busy<T>(mut start: impl FnMut() -> Result<T, String>) -> Result<T, String> {
        for _ in 0..200 {
            match start() {
                Err(e) if e.contains("(os error 26)") => std::thread::sleep(Duration::from_millis(10)),
                answer => return answer,
            }
        }
        start()
    }

    #[test]
    fn a_start_refused_as_text_file_busy_is_tried_again() {
        // #5648: two refusals, then the wrapper answers.
        let mut starts = 0;
        let answer = again_while_busy(|| {
            starts += 1;
            if starts < 3 { Err("`sccache rustc -vV` did not start: Text file busy (os error 26)".into()) } else { Ok(()) }
        });
        assert_eq!((answer, starts), (Ok(()), 3));
        // Each other failure is the probe's answer at once.
        let mut starts = 0;
        let answer: Result<(), String> = again_while_busy(|| {
            starts += 1;
            Err("`sccache rustc -vV` ended with exit status: 2".into())
        });
        assert_eq!((answer.is_err(), starts), (true, 1));
    }

    #[test]
    fn the_probe_passes_a_wrapper_that_answers() {
        let f = Fake::new("ok", "exit 0");
        assert_eq!(probe(&f, Duration::from_secs(10)), Ok(()));
    }

    #[test]
    fn the_probe_fails_a_wrapper_that_exits_with_an_error() {
        // The second attempt of #1690: `sccache rustc -vV` exited 2.
        let f = Fake::new("err", "echo 'Failed to send data to or receive data from server' >&2; exit 2");
        let err = probe(&f, Duration::from_secs(10)).unwrap_err();
        assert!(err.contains("ended with"), "{err}");
    }

    #[test]
    fn the_probe_stops_a_wrapper_that_hangs() {
        // A hung server: the client never answers. The probe gives up at its limit and stops the client.
        let f = Fake::new("hang", "exec sleep 30");
        let t0 = Instant::now();
        let err = probe(&f, Duration::from_millis(300)).unwrap_err();
        assert!(err.contains("no answer"), "{err}");
        assert!(t0.elapsed() < Duration::from_secs(10), "the probe waited {:?}", t0.elapsed());
    }
}
