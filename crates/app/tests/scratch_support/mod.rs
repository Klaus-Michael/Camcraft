//! Scratch folders for the app integration tests that start an executable
//! from a hand-made install folder (#7969).
//!
//! Provenance: our own design on std only (`fs::hard_link`,
//! `File::try_lock`); no new dependency.
//!
//! - Every folder lives under one run root of this test process, inside
//!   `CARGO_TARGET_TMPDIR` (`target/tmp`): on the file system of the built
//!   executables, emptied by `cargo clean`, and outside the system
//!   temporary directory. Only when that folder cannot be made (a test
//!   binary moved to another host) does the root go to `TMPDIR`.
//! - The executable is hard-linked into the folder, not copied; a copy is
//!   made only where a link cannot be (another file system).
//! - A [`Scratch`] removes its folder on drop, also when the test panics.
//!   The run root and its lock file go with the last live [`Scratch`]; a
//!   root that cannot be removed keeps its lock file for a later sweep.
//! - A killed process runs no drop. Its run root keeps a lock file that no
//!   live process holds, so the first [`Scratch`] of a later run removes it
//!   ([`sweep`]). The sweep reads only names that start with [`PREFIX`]
//!   and end in `.lock`, and never removes a root whose lock is held.

#![allow(dead_code)] // each test binary uses part of the surface

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Every run root (and its lock file) starts with this name; the sweep
/// reads no other entry of the base folder.
pub const PREFIX: &str = "camcraft-scratch-";
const LOCK: &str = ".lock";
/// A lock file younger than this is never judged: its maker may not hold
/// its lock yet (it takes the lock right after it makes the file).
pub const SETTLE: Duration = Duration::from_secs(60);

/// The folder that holds the run roots.
pub fn base() -> PathBuf {
    let target = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    if fs::create_dir_all(&target).is_ok() {
        return target;
    }
    std::env::temp_dir().join("camcraft-tests")
}

/// One run root: a folder and its lock file beside it, held while the
/// value lives.
pub struct RunRoot {
    dir: PathBuf,
    lock_path: PathBuf,
    lock: Option<File>,
}

impl RunRoot {
    /// Makes the lock file first and holds it, then the folder: a folder of
    /// this scheme never exists without a lock file beside it.
    pub fn create(base: &Path) -> io::Result<RunRoot> {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        fs::create_dir_all(base)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let name = format!("{PREFIX}{}-{stamp}-{seq}", std::process::id());
        let lock_path = base.join(format!("{name}{LOCK}"));
        let lock = OpenOptions::new().write(true).create_new(true).open(&lock_path)?;
        lock.lock()?;
        let dir = base.join(name);
        fs::create_dir(&dir)?;
        Ok(RunRoot { dir, lock_path, lock: Some(lock) })
    }

    pub fn path(&self) -> &Path {
        &self.dir
    }
}

impl Drop for RunRoot {
    fn drop(&mut self) {
        if let Some(lock) = self.lock.take() {
            clear(&self.dir, lock, &self.lock_path);
        }
    }
}

/// Removes a run root whose lock the caller holds, and then its lock file;
/// returns whether the folder is gone. A folder that stays (permission
/// denied, a file in use on Windows) keeps its lock file, released: the
/// sweep finds a root only by that file, so a later run tries again.
fn clear(dir: &Path, lock: File, lock_path: &Path) -> bool {
    let _ = fs::remove_dir_all(dir);
    // An unreadable state is not "gone".
    let gone = matches!(dir.try_exists(), Ok(false));
    // Released by name, not only by the close: a child process that is just
    // starting may still share the handle for a moment.
    let _ = lock.unlock();
    drop(lock);
    if gone {
        let _ = fs::remove_file(lock_path);
    }
    gone
}

/// Removes each run root under `base` whose lock file is at least `settle`
/// old and held by no live process; returns the removed folders. Each
/// other entry of `base` is left alone.
pub fn sweep(base: &Path, settle: Duration) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(base) else { return Vec::new() };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else { continue };
        let Some(stem) = name.strip_suffix(LOCK).filter(|stem| stem.starts_with(PREFIX)) else { continue };
        let lock_path = entry.path();
        let age = fs::metadata(&lock_path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if age.is_none_or(|age| age < settle) {
            continue;
        }
        let Ok(lock) = OpenOptions::new().write(true).open(&lock_path) else { continue };
        if lock.try_lock().is_err() {
            continue; // a live process holds it (or the state is unknown)
        }
        let dir = base.join(stem);
        if clear(&dir, lock, &lock_path) {
            removed.push(dir);
        }
    }
    removed
}

struct Shared {
    root: Option<RunRoot>,
    users: usize,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { root: None, users: 0 });
static SWEEP: Once = Once::new();

/// One test's folder under the run root; removed on drop.
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    pub fn new(tag: &str) -> Scratch {
        static SEQ: AtomicUsize = AtomicUsize::new(0);
        let base = base();
        SWEEP.call_once(|| {
            sweep(&base, SETTLE);
        });
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        if shared.root.is_none() {
            shared.root = Some(RunRoot::create(&base).expect("scratch run root"));
        }
        shared.users += 1;
        let root = shared.root.as_ref().map(|r| r.path().to_owned()).expect("run root");
        drop(shared);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        // The guard exists before the folder: a failure below still releases the root.
        let scratch = Scratch { path: root.join(format!("{tag}-{seq}")) };
        fs::create_dir_all(&scratch.path).expect("scratch folder");
        scratch
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Places `source` in the folder under its own file name: a hard link,
    /// or a copy where a link cannot be made.
    pub fn place_exe(&self, source: &Path) -> PathBuf {
        let exe = self.path.join(source.file_name().expect("executable name"));
        if fs::hard_link(source, &exe).is_err() {
            fs::copy(source, &exe).expect("copy executable");
        }
        exe
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        shared.users = shared.users.saturating_sub(1);
        if shared.users == 0 {
            shared.root = None;
        }
    }
}
