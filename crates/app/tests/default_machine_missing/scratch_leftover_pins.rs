//! Pins of a scratch run root whose cleanup fails (#7969): the folder that
//! stays keeps its lock file, released, so that a later sweep finds it.
//! Provenance: our own tests of `tests/scratch_support`.
//! Covers the test helper `tests/scratch_support` (RunRoot, sweep).

use super::scratch::{sweep, RunRoot, Scratch, SETTLE};
use super::scratch_pins::lock_of;
use std::fs;
use std::time::Duration;

/// A plain file in the place of the folder: `remove_dir_all` refuses it for
/// each user (root too) and on each platform, with no permission change.
#[test]
fn a_root_that_cannot_be_removed_stays_findable_for_a_later_sweep() {
    let scratch = Scratch::new("7969-leftover");
    let base = scratch.path();
    let root = RunRoot::create(base).expect("run root");
    let dir = root.path().to_owned();
    fs::remove_dir(&dir).expect("empty root");
    fs::write(&dir, "in the way").expect("a file in its place");

    drop(root);
    assert!(dir.is_file(), "the cleanup failed");
    assert!(lock_of(&dir).is_file(), "what stays keeps its lock file: the sweep finds a root only by it");
    assert!(sweep(base, Duration::ZERO).is_empty(), "a sweep that fails too reports nothing");
    assert!(lock_of(&dir).is_file(), "and keeps the lock file for the next one");

    fs::remove_file(&dir).expect("clear the way");
    fs::create_dir(&dir).expect("the leftover folder");
    fs::write(dir.join("job.nc"), "G0").expect("a file in it");
    assert!(sweep(base, SETTLE).is_empty(), "the settle time still holds");
    assert_eq!(sweep(base, Duration::ZERO), std::slice::from_ref(&dir), "a later sweep removes it");
    assert!(!dir.exists() && !lock_of(&dir).exists(), "nothing stays");
}

/// The reported case: a folder without write permission. Unix only (a
/// read-only folder does not stop a removal on Windows; the pin above covers
/// it). Root ignores the permission bits: then the drop removes the root and
/// the test checks that nothing stays.
#[cfg(unix)]
#[test]
fn a_root_with_a_permission_denied_folder_is_swept_later() {
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    /// Gives the folder its permission back, also when an assertion fails.
    struct Unlock(PathBuf);
    impl Drop for Unlock {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    let scratch = Scratch::new("7969-denied");
    let base = scratch.path();
    let root = RunRoot::create(base).expect("run root");
    let dir = root.path().to_owned();
    let denied = dir.join("denied");
    fs::create_dir(&denied).expect("folder");
    fs::write(denied.join("job.nc"), "G0").expect("a file in it");
    let unlock = Unlock(denied.clone());
    fs::set_permissions(&denied, fs::Permissions::from_mode(0o555)).expect("deny writes");
    let enforced = fs::write(denied.join("probe"), "").is_err();

    drop(root);
    assert_eq!(dir.is_dir(), enforced, "the folder stays only where the permission is enforced");
    assert_eq!(lock_of(&dir).is_file(), enforced, "the lock file stays with the folder, and only with it");
    drop(unlock);
    assert_eq!(sweep(base, Duration::ZERO).len(), usize::from(enforced), "a later sweep removes what stayed");
    assert!(!dir.exists() && !lock_of(&dir).exists(), "nothing stays");
}
