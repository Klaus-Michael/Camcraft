//! #5891: post.exe writes its program and `--log` through a temp file and a
//! rename, so a failed write never leaves a half-written NC program.
//! Provenance: the reported failure (a write that fails after the file was
//! truncated) and our own refusal rules; no vendor material.
//! Gate map (M4.4): covers camcraft_post::atomic_write, the post binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use camcraft_post::post::cnc::{self, Record};

/// A script whose program is far larger than the one-block file limit.
#[cfg(unix)]
const BIG_SCRIPT: &str = "function onOpen() { for (var i = 0; i < 4000; ++i) { writeln('N' + i + ' G1 X' + i); } }\nfunction onComment() {}\n";
const SMALL_SCRIPT: &str = "function onOpen() { writeln('%'); }\nfunction onComment() {}\n";

struct Rig {
    dir: tempfile::TempDir,
}

impl Rig {
    fn new(script: &str, stream: &str) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(dir.path().join("t.cps"), script).expect("script");
        std::fs::write(dir.path().join("in.cnc"), stream).expect("stream");
        Rig { dir }
    }
    fn p(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
    fn post(&self, extra: &[&Path]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_post"));
        cmd.args(extra.iter().map(|p| p.as_os_str()).collect::<Vec<_>>());
        cmd.args([self.p("t.cps"), self.p("in.cnc"), self.p("out.nc")]);
        cmd.output().expect("run post")
    }
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Run post under a one-block file-size limit (EFBIG, not SIGXFSZ).
#[cfg(unix)]
#[test]
fn a_failed_program_write_keeps_the_previous_program() {
    let rig = Rig::new(BIG_SCRIPT, "");
    std::fs::write(rig.p("out.nc"), "PREVIOUS PROGRAM\n").expect("old");
    let out = Command::new("sh")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 1; exec \"$0\" \"$@\"")
        .args([env!("CARGO_BIN_EXE_post")])
        .args([rig.p("t.cps"), rig.p("in.cnc"), rig.p("out.nc")])
        .output()
        .expect("run post under a size limit");
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("cannot write") && stderr(&out).contains("out.nc"), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(rig.p("out.nc")).expect("old file"), "PREVIOUS PROGRAM\n");
    let names: Vec<_> = std::fs::read_dir(rig.dir.path()).expect("ls").filter_map(|e| e.ok()).collect();
    assert!(names.iter().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")), "{names:?}");
}

#[test]
fn a_successful_run_replaces_the_program() {
    let rig = Rig::new(SMALL_SCRIPT, "");
    std::fs::write(rig.p("out.nc"), "PREVIOUS PROGRAM\n").expect("old");
    let out = rig.post(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(std::fs::read_to_string(rig.p("out.nc")).expect("new").starts_with('%'));
}

#[test]
fn a_read_only_program_destination_is_refused_by_name() {
    let rig = Rig::new(SMALL_SCRIPT, "");
    std::fs::write(rig.p("out.nc"), "PREVIOUS PROGRAM\n").expect("old");
    let mut perms = std::fs::metadata(rig.p("out.nc")).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(rig.p("out.nc"), perms).expect("ro");
    let out = rig.post(&[]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("out.nc") && stderr(&out).contains("read-only"), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(rig.p("out.nc")).expect("old"), "PREVIOUS PROGRAM\n");
}

fn warn_stream() -> String {
    cnc::serialize(&[Record::warn("forced warning")])
}

#[test]
fn the_log_is_written_atomically_and_replaces_the_old_log() {
    let rig = Rig::new(SMALL_SCRIPT, &warn_stream());
    std::fs::write(rig.p("w.log"), "OLD LOG\n").expect("old");
    let log = rig.p("w.log");
    let out = rig.post(&[Path::new("--log"), &log]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(std::fs::read_to_string(&log).expect("log").contains("forced warning"));
}

#[cfg(unix)]
#[test]
fn a_dangling_log_symlink_is_refused_by_name() {
    let rig = Rig::new(SMALL_SCRIPT, &warn_stream());
    std::os::unix::fs::symlink(rig.p("gone.log"), rig.p("w.log")).expect("link");
    let log = rig.p("w.log");
    let out = rig.post(&[Path::new("--log"), &log]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("w.log") && stderr(&out).contains("symlink"), "{}", stderr(&out));
    assert!(!rig.p("gone.log").exists(), "the dangling target must not be created");
}

#[cfg(unix)]
#[test]
fn a_symlinked_program_destination_gets_its_target_replaced() {
    let rig = Rig::new(SMALL_SCRIPT, "");
    std::fs::write(rig.p("share.nc"), "OLD SHARE\n").expect("old");
    std::os::unix::fs::symlink(rig.p("share.nc"), rig.p("out.nc")).expect("link");
    let out = rig.post(&[]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(std::fs::symlink_metadata(rig.p("out.nc")).expect("meta").file_type().is_symlink());
    assert!(std::fs::read_to_string(rig.p("share.nc")).expect("target").starts_with('%'));
}

#[test]
fn a_read_only_trace_destination_is_refused_by_name_and_kept() {
    let rig = Rig::new(SMALL_SCRIPT, "");
    std::fs::write(rig.p("t.trace"), "OLD TRACE\n").expect("old");
    let mut perms = std::fs::metadata(rig.p("t.trace")).expect("meta").permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(rig.p("t.trace"), perms).expect("ro");
    let trace = rig.p("t.trace");
    let out = rig.post(&[Path::new("--trace"), &trace]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("t.trace") && stderr(&out).contains("read-only"), "{}", stderr(&out));
    assert_eq!(std::fs::read_to_string(&trace).expect("old"), "OLD TRACE\n");
}
