//! Startup reopen of the last open project (#7552): records the active saved
//! project on a clean quit, reopens it when `reopen_last_project` is on and
//! no command-line file was given, and skips one start when the reopen guard
//! is still there from a start that never presented a frame.
//! Provenance: our own startup policy over `camcraft_app::reopen`.

use std::path::{Path, PathBuf};

use crate::state::State;

pub use camcraft_app::reopen::{LAST_PROJECT_FILE, REOPENING_FILE};

fn config_dir_of(state: &State) -> Option<PathBuf> {
    state
        .prefs_path()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| {
            camcraft_app::prefs::store_path().and_then(|p| p.parent().map(Path::to_path_buf))
        })
}

fn warn_record(why: &str) {
    diag_warn!("last project not recorded: {why}");
}

/// Record the open project path on clean quit (or clear it if unsaved).
pub fn record_clean_quit(config_dir: &Path, project_path: Option<&Path>) {
    if let Err(why) = camcraft_app::reopen::record(config_dir, project_path) {
        warn_record(&why);
    }
}

/// Record the clean quit using `state`'s preferences directory.
/// A project open read-only is not recorded, and the previous record stays.
pub(crate) fn record_clean_quit_for_state(state: &State) {
    if state.project_read_only {
        return;
    }
    let Some(dir) = config_dir_of(state) else {
        if state.project_path.is_some() {
            warn_record("no config folder");
        }
        return;
    };
    record_clean_quit(&dir, state.project_path.as_deref());
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Try to reopen the last project at startup inside `config_dir`.
/// Returns `true` if the project opened (so the Start page stays closed).
/// On success the reopen guard stays until [`note_presented`].
pub fn at_start(state: &mut State, files: &[String], config_dir: &Path) -> bool {
    if !files.is_empty() || !state.reopen_last_project {
        return false;
    }
    if camcraft_app::reopen::guard_present(config_dir) {
        if let Err(why) = camcraft_app::reopen::clear_guard(config_dir) {
            diag_warn!("reopen guard not cleared: {why}");
        }
        *state.status =
            "skipped reopening last project after previous interrupted start".to_owned();
        return false;
    }
    let path = match camcraft_app::reopen::load(config_dir) {
        camcraft_app::reopen::Loaded::Absent => return false,
        camcraft_app::reopen::Loaded::Damaged => {
            *state.status = "cannot reopen last project: the record is damaged".to_owned();
            return false;
        }
        camcraft_app::reopen::Loaded::NotAbsolute => {
            *state.status =
                "cannot reopen last project: the recorded path is not absolute".to_owned();
            return false;
        }
        camcraft_app::reopen::Loaded::Ready(path) => path,
    };
    if !path.is_file() {
        *state.status = format!(
            "cannot reopen last project: {} was not found",
            file_name(&path)
        );
        return false;
    }
    if let Err(why) = camcraft_app::reopen::arm_guard(config_dir) {
        diag_warn!("reopen guard not written: {why}");
    }
    state.open_project_path(path.clone());
    if state.project_path.as_deref() != Some(path.as_path()) {
        if let Err(why) = camcraft_app::reopen::clear_guard(config_dir) {
            diag_warn!("reopen guard not cleared: {why}");
        }
        return false;
    }
    true
}

/// Drop the reopen guard after a frame was presented with a project open.
pub fn note_presented(config_dir: &Path) {
    if let Err(why) = camcraft_app::reopen::clear_guard(config_dir) {
        diag_warn!("reopen guard not cleared: {why}");
    }
}

/// [`note_presented`] for a live state that has a project open.
pub(crate) fn note_presented_frame(state: &State) {
    if state.project_path.is_none() {
        return;
    }
    let Some(dir) = config_dir_of(state) else {
        return;
    };
    note_presented(&dir);
}

/// Startup entrypoint using the live preferences directory.
pub(crate) fn at_start_default(state: &mut State, files: &[String]) -> bool {
    let Some(dir) = config_dir_of(state) else {
        return false;
    };
    at_start(state, files, &dir)
}
