//! The compile-cache check of a gate cargo call (#1690): a dead or hung sccache server must not fail
//! or stall the build. Before a call that sccache would wrap, the gate runs `<sccache> rustc -vV` with a
//! time limit; on an error or no answer it prints one diagnostic line and builds without the wrapper.
//! Provenance: our own build tooling (#900, #1690); the Cargo book, "Environment variables"
//! (`RUSTC_WRAPPER`; an empty value means no wrapper) and the sccache README (each client call talks to
//! the one local server).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The time that the probe can take. A cold start of the server takes some seconds; a hung server never answers.
pub const PROBE_LIMIT: Duration = Duration::from_secs(30);

/// Set when this run found sccache broken: each later cargo call builds without it and probes no more.
static BROKEN: AtomicBool = AtomicBool::new(false);
/// Set when the line about the removed wrapper was printed, so that it shows one time for each run.
static SAID: AtomicBool = AtomicBool::new(false);

/// What the gate does with the compile cache for one cargo call.
#[derive(Debug, PartialEq)]
pub enum Cache {
    /// sccache is not in the call: the environment of `exec::cache_env` (empty, or nothing to change).
    Plain(Vec<(&'static str, String)>),
    /// sccache wraps rustc (set by the gate or inherited): probe `wrapper`, then use `env` if it answers.
    Probe { wrapper: String, env: Vec<(&'static str, String)> },
    /// `CAMCRAFT_NO_SCCACHE=1` with an inherited sccache wrapper: the call runs with the wrapper removed.
    Cleared,
}

/// True when `wrapper` is sccache: its file name, without a directory or an `.exe`, is `sccache`.
pub fn is_sccache(wrapper: &str) -> bool {
    Path::new(wrapper).file_stem().is_some_and(|s| s.eq_ignore_ascii_case("sccache"))
}

/// The choice for one call. `sccache` is the sccache on PATH, `inherited` the caller's `RUSTC_WRAPPER`
/// (an empty one is a choice of no wrapper), `opted_out` is `CAMCRAFT_NO_SCCACHE=1`.
pub fn decide(sccache: Option<&str>, inherited: Option<&str>, opted_out: bool, size_set: bool) -> Cache {
    let env = crate::exec::cache_env(sccache, inherited.is_some(), opted_out, size_set);
    match inherited {
        Some(w) if is_sccache(w) && opted_out => Cache::Cleared,
        Some(w) if is_sccache(w) => Cache::Probe { wrapper: w.to_string(), env },
        Some(_) => Cache::Plain(env),
        None => match env.iter().find(|(k, _)| *k == "RUSTC_WRAPPER").map(|(_, w)| w.clone()) {
            Some(wrapper) => Cache::Probe { wrapper, env },
            None => Cache::Plain(env),
        },
    }
}

/// The environment without a wrapper: cargo reads an empty `RUSTC_WRAPPER` as "no wrapper", and it
/// wins over `CARGO_BUILD_RUSTC_WRAPPER` and the configuration.
pub fn off() -> Vec<(&'static str, String)> {
    vec![("RUSTC_WRAPPER", String::new())]
}

/// The environment of the call and the diagnostic line to print, if any. `known_broken` is an earlier
/// failed probe of this run; `probe` checks a wrapper and gives the reason of a failure.
pub fn resolve(c: Cache, known_broken: bool, probe: impl FnOnce(&str) -> Result<(), String>) -> (Vec<(&'static str, String)>, Option<String>) {
    match c {
        Cache::Plain(env) => (env, None),
        Cache::Cleared => (off(), Some("compile cache: CAMCRAFT_NO_SCCACHE=1 removes the inherited sccache wrapper; this run builds without it".into())),
        Cache::Probe { .. } if known_broken => (off(), None),
        Cache::Probe { wrapper, env } => match probe(&wrapper) {
            Ok(()) => (env, None),
            Err(why) => (off(), Some(format!("compile cache: sccache does not answer ({why}); this run builds without it (#1690)"))),
        },
    }
}

/// Runs `<wrapper> <rustc> -vV` and waits at most `limit`. `Err` names the failure: no start, a non-zero
/// exit, or no answer in time (the probe is then stopped).
pub fn probe(wrapper: &str, rustc: &str, limit: Duration) -> Result<(), String> {
    let shown = format!("`{wrapper} {rustc} -vV`");
    let mut child = Command::new(wrapper)
        .args([rustc, "-vV"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{shown} did not start: {e}"))?;
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("{shown} ended with {status}")),
            Ok(None) if t0.elapsed() < limit => std::thread::sleep(Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{shown} gave no answer in {} ms", limit.as_millis()));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{shown}: {e}"));
            }
        }
    }
}

/// The compile-cache environment of a gate cargo call, from the process environment (`exec::gate_cache_env`).
pub fn gate_env() -> Vec<(&'static str, String)> {
    let inherited = std::env::var("RUSTC_WRAPPER").ok();
    let choice = decide(
        crate::exec::find_sccache().as_deref(),
        inherited.as_deref(),
        std::env::var_os("CAMCRAFT_NO_SCCACHE").is_some_and(|v| v == "1"),
        std::env::var_os("SCCACHE_CACHE_SIZE").is_some(),
    );
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into());
    let probing = matches!(choice, Cache::Probe { .. });
    let (env, line) = resolve(choice, BROKEN.load(Ordering::Relaxed), |w| probe(w, &rustc, PROBE_LIMIT));
    if probing && env == off() {
        BROKEN.store(true, Ordering::Relaxed);
    }
    if let Some(line) = line
        && !SAID.swap(true, Ordering::Relaxed)
    {
        println!("     {line}");
    }
    env
}

/// Phrases in sccache stderr that identify a server/transport failure rather than a compiler or Clippy error.
const TRANSPORT_SIGNS: [&str; 10] = [
    "Failed to read response header",
    "Failed to send data to or receive data from server",
    "The server looks like it shut down unexpectedly",
    "Connection reset by peer",
    "Connection refused",
    "Broken pipe",
    "unexpected end of file",
    "early eof",
    "An existing connection was forcibly closed by the remote host",
    "The pipe is being closed",
];

/// Returns the matching sccache transport phrase when `log` shows a real sccache client failure: a line
/// starting `sccache: error:` and a transport phrase on a line starting `sccache: ` (the client prints
/// `sccache: error: ...` then `sccache: caused by: ...`). Returns `None` when the log shows that a test
/// harness ran ([`test_harness_ran`]; cargo builds every target before it runs a test, so a wrapper
/// failure stops before any test) or carries a rustc/Clippy diagnostic ([`has_diagnostic`]), even when
/// that output quotes the client lines. Cargo's own `error: could not compile` does not count: cargo
/// prints it after a wrapper failure too.
pub fn transport_reason(log: &str) -> Option<&'static str> {
    let client: Vec<&str> = log.lines().map(str::trim).filter(|l| l.starts_with("sccache: ")).collect();
    if !client.iter().any(|l| l.starts_with("sccache: error:")) || test_harness_ran(log) || has_diagnostic(log) {
        return None;
    }
    TRANSPORT_SIGNS.into_iter().find(|sign| client.iter().any(|l| l.contains(sign)))
}

/// True when `log` has output of a test harness: `running N tests`, `test result:`, cargo's
/// `Running unittests ...`/`Running tests/...` (not a verbose ``Running `rustc ...` `` line),
/// `Doc-tests `, nextest's `Starting N tests`, or a `test <name> ... ok|FAILED|ignored` line.
fn test_harness_ran(log: &str) -> bool {
    let counted = |rest: Option<&str>| {
        rest.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()) && r.contains(" test"))
    };
    log.lines().map(str::trim).any(|l| {
        counted(l.strip_prefix("running "))
            || counted(l.strip_prefix("Starting "))
            || l.starts_with("test result:")
            || l.starts_with("Doc-tests ")
            || l.strip_prefix("Running ").is_some_and(|r| !r.starts_with('`'))
            || (l.starts_with("test ")
                && [" ... ok", " ... FAILED", " ... ignored"].iter().any(|s| l.contains(s)))
    })
}

/// True when `log` has a rustc or Clippy diagnostic: an `error[E....]` code line or a `--> file:line:col`
/// span line (rustc and Clippy diagnostics carry spans; sccache client errors do not).
fn has_diagnostic(log: &str) -> bool {
    log.lines().map(str::trim).any(|l| l.starts_with("error[E") || l.starts_with("--> "))
}

/// True when `env` (plus `inherited` `RUSTC_WRAPPER` when `env` does not set `RUSTC_WRAPPER`) runs rustc
/// through sccache. Returns `false` when `env` cleared `RUSTC_WRAPPER` (for example `off()`).
pub fn uses_sccache(env: &[(&str, String)], inherited: Option<&str>) -> bool {
    match env.iter().rev().find(|(k, _)| *k == "RUSTC_WRAPPER") {
        Some((_, v)) => !v.is_empty() && is_sccache(v),
        None => inherited.is_some_and(is_sccache),
    }
}

/// Marks sccache broken for the rest of this gate run, so later steps build without it and probe no more.
pub fn mark_broken() {
    BROKEN.store(true, Ordering::Relaxed);
}

/// Parameters of one gate `cargo` call for [`run_cargo_with_retry`].
pub struct CargoCall<'a> {
    pub cargo_bin: &'a str,
    pub env: Vec<(&'static str, String)>,
    pub sccache_active: bool,
    pub expect_fail: bool,
    pub args: &'a [String],
    pub dir: &'a Path,
    pub log_path: &'a Path,
    pub capture: Option<&'a Path>,
    pub limit: Duration,
}

/// The env of one cargo call of a step (#7825): the gate cache env first, then the step's own env
/// last, so a step value such as `CAMCRAFT_REQUIRE_GPU=1` reaches the cargo process (#8014).
pub fn step_cargo_env(gate: Vec<(&'static str, String)>, s: &crate::plan::Step) -> Vec<(&'static str, String)> {
    let mut env = gate;
    env.extend(s.env.iter().cloned());
    env
}

/// Output of one gate `cargo` step (with any single sccache-failure retry already resolved).
pub struct CargoOutcome {
    pub code: i32,
    pub json: Option<Result<String, String>>,
    pub stalled: bool,
    pub log: String,
}

/// Path where a step's failed sccache log is preserved before retrying without `RUSTC_WRAPPER`.
/// The suffix does not end in `.log`, so `--failed` (`select::failed_in_dir`) reads only the retry's log.
pub fn failed_log_path(log: &Path) -> PathBuf {
    let mut os = log.as_os_str().to_os_string();
    os.push(".sccache-failed");
    PathBuf::from(os)
}

/// The env of the one retry after an sccache transport failure (#1690): the wrapper keys are
/// dropped and [`off()`] comes last, while every other value of the call env stays, so the retry
/// still sees the step env such as `CAMCRAFT_REQUIRE_GPU=1` (#8014).
pub fn retry_env(env: &[(&'static str, String)]) -> Vec<(&'static str, String)> {
    let mut retry_env: Vec<(&'static str, String)> = env
        .iter()
        .filter(|(k, _)| !matches!(*k, "RUSTC_WRAPPER" | "SCCACHE_CACHE_SIZE"))
        .cloned()
        .collect();
    retry_env.extend(off());
    retry_env
}

/// Runs `direct::cargo`, and if sccache was active and failed with a transport error (not stalled, not
/// `expect_fail`), calls `on_retry(reason)`, preserves `log_path` at [`failed_log_path`], and retries
/// the exact same command once with [`retry_env`] (`RUSTC_WRAPPER=""` plus the call env without the
/// wrapper keys).
pub fn run_cargo_with_retry(
    call: CargoCall<'_>,
    on_retry: impl FnOnce(&str),
) -> Result<CargoOutcome, String> {
    let create = |p: &Path| File::create(p).map_err(|e| format!("create {}: {e}", p.display()));
    let retry_env = retry_env(&call.env);
    let (code, json, stalled) = crate::direct::cargo(
        call.cargo_bin,
        call.env,
        call.args,
        call.dir,
        create(call.log_path)?,
        call.capture,
        call.limit,
    )?;
    let log = std::fs::read_to_string(call.log_path).unwrap_or_default();
    let Some(reason) = (code != 0 && !stalled && !call.expect_fail && call.sccache_active)
        .then(|| transport_reason(&log))
        .flatten()
    else {
        return Ok(CargoOutcome { code, json, stalled, log });
    };
    on_retry(reason);
    let _ = std::fs::rename(call.log_path, failed_log_path(call.log_path));
    let mut retry_file = create(call.log_path)?;
    let _ = writeln!(
        retry_file,
        "gate: retried without RUSTC_WRAPPER after sccache transport failure ({reason}) (#1690)"
    );
    let (code, json, stalled) = crate::direct::cargo(
        call.cargo_bin,
        retry_env,
        call.args,
        call.dir,
        retry_file,
        call.capture,
        call.limit,
    )?;
    let log = std::fs::read_to_string(call.log_path).unwrap_or_default();
    Ok(CargoOutcome { code, json, stalled, log })
}

/// Runs one gate `cargo` step with [`run_cargo_with_retry`], disabling sccache for the rest of this run
/// if a transport failure triggers the single retry.
pub fn run_gate_cargo(step_name: &str, mut call: CargoCall<'_>) -> Result<CargoOutcome, String> {
    let inherited = std::env::var("RUSTC_WRAPPER").ok();
    call.sccache_active = uses_sccache(&call.env, inherited.as_deref());
    run_cargo_with_retry(call, |reason| {
        mark_broken();
        println!(
            "     compile cache: sccache failed during `{step_name}` ({reason}); retrying without it and disabling it for this run (#1690)"
        );
    })
}

// The retry tests are their own file: `main.rs` is at its line budget (400-line files).
#[cfg(test)]
#[path = "cache_retry_tests.rs"]
mod cache_retry_tests;
