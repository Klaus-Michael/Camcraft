//! The last open project, recorded so the next start can reopen it (#7552).
//!
//! The record stores only a canonical path, or an absolute path when the
//! file cannot be resolved. A stored path that is not absolute is refused.
//! The front end decides when to record or reopen; this module does the
//! file work, through the same atomic write as the recent list.
//!
//! Provenance: our own startup record; the path form follows `recent`.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The record's name inside the config folder.
pub const LAST_PROJECT_FILE: &str = "last_project.json";
/// One-shot guard written before a reopen and removed after a frame is shown.
pub const REOPENING_FILE: &str = "reopening.json";

#[derive(Serialize, Deserialize)]
struct LastProject {
    path: String,
}

/// What a start can read from the record.
#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// No record, or a record whose path is empty.
    Absent,
    /// An absolute path, not yet checked against the disk.
    Ready(PathBuf),
    /// The file is there but is not a record.
    Damaged,
    /// The stored path is not absolute, so it must not be opened.
    NotAbsolute,
}

/// Canonical when the file can be resolved, else absolute as given.
/// `None` when the path is empty or has no absolute form.
fn absolute_form(path: &Path) -> Option<PathBuf> {
    if path.as_os_str().is_empty() {
        return None;
    }
    std::fs::canonicalize(path)
        .ok()
        .or_else(|| std::path::absolute(path).ok())
        .filter(|p| p.is_absolute())
}

/// Record `project_path`, or remove the record when it is `None`.
/// A path with no absolute form is refused and the old record is left as it was.
pub fn record(config_dir: &Path, project_path: Option<&Path>) -> Result<(), String> {
    let target = config_dir.join(LAST_PROJECT_FILE);
    let Some(path) = project_path else {
        if !target.exists() {
            return Ok(());
        }
        return std::fs::remove_file(&target).map_err(|e| e.to_string());
    };
    let Some(stored) = absolute_form(path) else {
        return Err("project path has no absolute form".to_owned());
    };
    let payload = LastProject {
        path: stored.to_string_lossy().into_owned(),
    };
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    crate::machine::store::write_atomic(&target, &text).map_err(|e| e.to_string())
}

/// Read the record. A missing file is [`Loaded::Absent`]; a bad file is
/// [`Loaded::Damaged`].
#[must_use]
pub fn load(config_dir: &Path) -> Loaded {
    let text = match std::fs::read_to_string(config_dir.join(LAST_PROJECT_FILE)) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Loaded::Absent,
        Err(_) => return Loaded::Damaged,
    };
    let Ok(parsed) = serde_json::from_str::<LastProject>(&text) else {
        return Loaded::Damaged;
    };
    if parsed.path.trim().is_empty() {
        return Loaded::Absent;
    }
    let path = PathBuf::from(&parsed.path);
    if !path.is_absolute() {
        return Loaded::NotAbsolute;
    }
    Loaded::Ready(path)
}

/// Whether the one-shot guard file is present.
#[must_use]
pub fn guard_present(config_dir: &Path) -> bool {
    config_dir.join(REOPENING_FILE).is_file()
}

/// Write the one-shot guard. The target is unchanged when the write fails.
pub fn arm_guard(config_dir: &Path) -> Result<(), String> {
    let guard = config_dir.join(REOPENING_FILE);
    crate::machine::store::write_atomic(&guard, "{}").map_err(|e| e.to_string())
}

/// Remove the guard. Absent is success; a failed remove is the error text.
pub fn clear_guard(config_dir: &Path) -> Result<(), String> {
    let guard = config_dir.join(REOPENING_FILE);
    if !guard.exists() {
        return Ok(());
    }
    std::fs::remove_file(&guard).map_err(|e| e.to_string())
}
