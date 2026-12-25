//! Pins of the scratch folders of the app tests (#7969): a panicking test
//! leaves no folder, the run root and its lock file go with the last folder,
//! the executable is linked and not copied, and the start
//! sweep removes only the dead run roots of its own scheme, never a live
//! one of another running test process.
//! Provenance: our own tests of `tests/scratch_support`.
//! Covers the test helper `tests/scratch_support` (Scratch, RunRoot, sweep).

use super::scratch::{base, sweep, RunRoot, Scratch, PREFIX, SETTLE};
use std::io::{BufRead, BufReader};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

const HOLDER: &str = "CAMCRAFT_TEST_7969_SCRATCH_HOLDER";
const HOLDER_TEST: &str = "scratch_pins::a_child_holds_a_run_root";
const LAST: &str = "CAMCRAFT_TEST_7969_LAST_SCRATCH";
const LAST_TEST: &str = "scratch_pins::a_child_drops_its_last_folder";

#[test]
fn a_panicking_test_leaves_no_folder() {
    let seen = Mutex::new(None);
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let scratch = Scratch::new("7969-panics");
        // A plain file, not a link to this running executable: Windows may refuse to delete that.
        std::fs::write(scratch.path().join("job.nc"), "G0").expect("write in the folder");
        *seen.lock().expect("seen") = Some(scratch.path().to_owned());
        panic!("the test body fails");
    }));
    assert!(outcome.is_err(), "the body panicked");
    let dir = seen.into_inner().expect("seen").expect("the body ran");
    assert!(dir.starts_with(base()), "{}", dir.display());
    assert!(!dir.exists(), "the folder of a failed test is removed: {}", dir.display());
}

#[test]
fn the_folders_live_under_the_target_tmpdir() {
    let scratch = Scratch::new("7969-where");
    assert!(scratch.path().starts_with(env!("CARGO_TARGET_TMPDIR")), "{}", scratch.path().display());
    let root = scratch.path().parent().expect("run root");
    let name = root.file_name().and_then(|n| n.to_str()).expect("root name");
    assert!(name.starts_with(PREFIX), "{name}");
}

/// On one file system the executable is a second name of the built file:
/// no bytes are copied.
#[cfg(unix)]
#[test]
fn the_executable_is_linked_not_copied() {
    use std::os::unix::fs::MetadataExt;
    let source = std::env::current_exe().expect("test executable");
    let scratch = Scratch::new("7969-link");
    let exe = scratch.place_exe(&source);
    let (a, b) = (std::fs::metadata(&source).expect("source"), std::fs::metadata(&exe).expect("link"));
    assert_eq!((a.dev(), a.ino()), (b.dev(), b.ino()), "a hard link, not a copy");
}

/// Starts a child test process that makes a run root under `base` and holds
/// it until its stdin closes; returns the child and its root.
fn holder(base: &Path) -> (Child, PathBuf) {
    let mut child = Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", HOLDER_TEST, "--nocapture", "--test-threads=1"])
        .env(HOLDER, base)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start the holder");
    let out = BufReader::new(child.stdout.take().expect("holder stdout"));
    // libtest may print `test <name> ... ` before the line on the same line.
    let mut lines = out.lines().map_while(Result::ok);
    let root = lines.find_map(|l| l.split_once("ROOT ").map(|(_, r)| r.to_owned()));
    // Keep reading: a closed pipe would fail the holder's own last print.
    std::thread::spawn(move || lines.for_each(drop));
    (child, PathBuf::from(root.expect("the holder names its root")))
}

#[test]
fn the_sweep_removes_only_dead_roots_of_its_own_scheme() {
    let scratch = Scratch::new("7969-sweep");
    let base = scratch.path();
    let (mut live, live_root) = holder(base);
    let (mut killed, killed_root) = holder(base);
    killed.kill().expect("kill the second holder");
    let _ = killed.wait();
    assert!(killed_root.is_dir(), "a killed test runs no drop: its root stays");
    // Entries this scheme did not make: never read, never removed.
    let foreign = [base.join("other-folder"), base.join(format!("{PREFIX}without-lock"))];
    for dir in &foreign {
        std::fs::create_dir(dir).expect("foreign folder");
    }
    std::fs::write(base.join("other.lock"), "").expect("foreign lock");

    assert!(sweep(base, SETTLE).is_empty(), "a root younger than the settle time is not judged");
    assert_eq!(sweep(base, Duration::ZERO), std::slice::from_ref(&killed_root), "only the dead root goes");
    assert!(!killed_root.exists());
    assert!(live_root.is_dir(), "the root of a live process stays");
    assert!(foreign.iter().all(|d| d.is_dir()) && base.join("other.lock").is_file());

    drop(live.stdin.take());
    assert!(live.wait().expect("holder ends").success(), "the holder passes");
    assert!(!live_root.exists(), "a holder that ends removes its own root");
}

/// The child half of the sweep pin; a no-op in a plain run.
#[test]
fn a_child_holds_a_run_root() {
    let Some(base) = std::env::var_os(HOLDER) else { return };
    let root = RunRoot::create(Path::new(&base)).expect("run root");
    println!("ROOT {}", root.path().display());
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

/// The lock file of a run root: `<root>.lock` beside it.
pub(super) fn lock_of(root: &Path) -> PathBuf {
    PathBuf::from(format!("{}.lock", root.display()))
}

/// A passing run leaves nothing. In a child process: the other tests of this
/// process share its run root and may keep it alive.
#[test]
fn the_last_folder_takes_the_run_root_and_its_lock_file_with_it() {
    let output = Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", LAST_TEST, "--nocapture", "--test-threads=1"])
        .env(LAST, "1")
        .output()
        .expect("run the child");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}\n{}", String::from_utf8_lossy(&output.stderr));
    let root = stdout.lines().find_map(|l| l.split_once("ROOT ")).expect("the child names its root").1;
    let root = Path::new(root);
    assert!(!root.exists(), "the run root stays after a passing run: {}", root.display());
    assert!(!lock_of(root).exists(), "the lock file stays after a passing run: {}", root.display());
}

/// The child half of the pin above; a no-op in a plain run.
#[test]
fn a_child_drops_its_last_folder() {
    if std::env::var_os(LAST).is_none() {
        return;
    }
    let (first, last) = (Scratch::new("7969-first"), Scratch::new("7969-last"));
    let root = first.path().parent().expect("run root").to_owned();
    println!("ROOT {}", root.display());
    drop(first);
    assert!(last.path().is_dir() && lock_of(&root).is_file(), "the root stays while a folder lives");
    drop(last);
}
