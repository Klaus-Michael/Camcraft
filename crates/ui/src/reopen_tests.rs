//! #7552: startup reopen of the last open saved project, prefs toggle,
//! CLI precedence, missing/unreadable skip, and one-shot `reopening.json` guard.
//! Provenance: our own unit tests over `crate::reopen` and `camcraft_app::prefs`.

use std::path::PathBuf;

use camcraft_app::prefs::{self, ViewPrefs};

use crate::launch_file;
use crate::reopen::{self, REOPENING_FILE};
use crate::state::State;

fn tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-reopen-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    // Canonical, so a stored path matches the path the test built.
    std::fs::canonicalize(&dir).expect("canonical temp dir")
}

fn save_sample_project(path: &std::path::Path) {
    let mut state = State::new();
    state.save_project_path(path.to_path_buf());
    assert_eq!(state.project_path.as_deref(), Some(path));
}

#[test]
fn reopen_last_project_pref_defaults_on_and_persists_off() {
    let dir = tmp_dir("pref");
    let prefs_path = dir.join(prefs::FILE_NAME);
    assert!(ViewPrefs::default().reopen_last_project);

    let mut state = State::new();
    state.load_prefs_from(prefs_path.clone());
    assert!(state.reopen_last_project);

    state.reopen_last_project = false;
    state.persist_prefs();

    let mut reloaded = State::new();
    reloaded.load_prefs_from(prefs_path);
    assert!(!reloaded.reopen_last_project);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clean_quit_records_saved_project_and_reopens_on_next_start() {
    let dir = tmp_dir("reopen");
    let proj = dir.join("part.camproj");
    save_sample_project(&proj);

    reopen::record_clean_quit(&dir, Some(&proj));

    let mut started = State::new();
    assert!(reopen::at_start(&mut started, &[], &dir));
    assert_eq!(started.project_path.as_deref(), Some(proj.as_path()));
    assert!(dir.join(REOPENING_FILE).exists(), "the guard stays until a frame is presented");
    reopen::note_presented(&dir);
    assert!(!dir.join(REOPENING_FILE).exists());

    // Unsaved quit clears the recorded path.
    reopen::record_clean_quit(&dir, None);
    let mut unsaved = State::new();
    assert!(!reopen::at_start(&mut unsaved, &[], &dir));
    assert_eq!(unsaved.project_path, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn setting_off_and_cli_file_skip_reopen() {
    let dir = tmp_dir("skip");
    let last_proj = dir.join("last.camproj");
    let cli_proj = dir.join("cli.camproj");
    save_sample_project(&last_proj);
    save_sample_project(&cli_proj);
    reopen::record_clean_quit(&dir, Some(&last_proj));

    // 1. Setting off -> does not reopen.
    let mut off = State::new();
    off.reopen_last_project = false;
    assert!(!reopen::at_start(&mut off, &[], &dir));
    assert_eq!(off.project_path, None);

    // 2. CLI file wins over last_project.
    let mut cli = State::new();
    let files = vec![cli_proj.to_string_lossy().into_owned()];
    launch_file::queue(&mut cli, &files, false);
    assert!(!reopen::at_start(&mut cli, &files, &dir));
    cli.drain_actions();
    assert_eq!(cli.project_path.as_deref(), Some(cli_proj.as_path()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_or_corrupt_file_skips_with_status_and_crash_guard_skips_once() {
    let dir = tmp_dir("guard");
    let missing = dir.join("gone.camproj");
    reopen::record_clean_quit(&dir, Some(&missing));

    // 1. Missing file -> skipped with status.
    let mut s1 = State::new();
    assert!(!reopen::at_start(&mut s1, &[], &dir));
    assert_eq!(s1.project_path, None);
    assert!(s1.status.contains("gone.camproj"), "{}", s1.status);

    // 2. Corrupt file -> skipped with status, guard removed.
    let bad = dir.join("bad.camproj");
    std::fs::write(&bad, "not json").expect("write bad");
    reopen::record_clean_quit(&dir, Some(&bad));
    let mut s2 = State::new();
    assert!(!reopen::at_start(&mut s2, &[], &dir));
    assert_eq!(s2.project_path, None);
    assert!(!dir.join(REOPENING_FILE).exists());

    // A damaged record is named and does not open.
    std::fs::write(dir.join(crate::reopen::LAST_PROJECT_FILE), "not json").expect("damage record");
    let mut damaged = State::new();
    assert!(!reopen::at_start(&mut damaged, &[], &dir));
    assert_eq!(damaged.project_path, None);
    assert!(damaged.status.contains("damaged"), "{}", damaged.status);

    // 3. Existing reopening.json guard -> skips one time, clears guard, next start reopens.
    let good = dir.join("good.camproj");
    save_sample_project(&good);
    reopen::record_clean_quit(&dir, Some(&good));
    std::fs::write(dir.join(REOPENING_FILE), "{}").expect("write guard");

    let mut guarded = State::new();
    assert!(!reopen::at_start(&mut guarded, &[], &dir));
    assert_eq!(guarded.project_path, None);
    assert!(!dir.join(REOPENING_FILE).exists());
    assert!(guarded.status.contains("skipped reopening"), "{}", guarded.status);

    let mut recovered = State::new();
    assert!(reopen::at_start(&mut recovered, &[], &dir));
    assert_eq!(recovered.project_path.as_deref(), Some(good.as_path()));
    assert!(dir.join(REOPENING_FILE).exists());
    reopen::note_presented(&dir);
    assert!(!dir.join(REOPENING_FILE).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_read_only_project_is_not_recorded_and_the_previous_record_stays() {
    let dir = tmp_dir("ro");
    let proj = dir.join("part.camproj");
    let other = dir.join("other.camproj");
    save_sample_project(&proj);
    save_sample_project(&other);

    let mut state = State::new();
    state.load_prefs_from(dir.join(prefs::FILE_NAME));
    state.project_path = Some(proj.clone());
    reopen::record_clean_quit_for_state(&state);

    state.project_path = Some(other);
    state.project_read_only = true;
    reopen::record_clean_quit_for_state(&state);

    let mut started = State::new();
    assert!(reopen::at_start(&mut started, &[], &dir));
    assert_eq!(started.project_path.as_deref(), Some(proj.as_path()));
    reopen::note_presented(&dir);

    let _ = std::fs::remove_file(dir.join(crate::reopen::LAST_PROJECT_FILE));
    let mut only_ro = State::new();
    only_ro.load_prefs_from(dir.join(prefs::FILE_NAME));
    only_ro.project_path = Some(proj);
    only_ro.project_read_only = true;
    reopen::record_clean_quit_for_state(&only_ro);
    let mut next = State::new();
    assert!(!reopen::at_start(&mut next, &[], &dir));
    assert_eq!(next.project_path, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_non_canonical_path_reopens_that_file_and_a_relative_record_is_refused() {
    let dir = tmp_dir("rel");
    std::fs::create_dir_all(dir.join("sub")).expect("sub");
    let proj = dir.join("job.camproj");
    save_sample_project(&proj);
    let via = dir.join("sub").join("..").join("job.camproj");
    reopen::record_clean_quit(&dir, Some(&via));

    let mut started = State::new();
    assert!(reopen::at_start(&mut started, &[], &dir));
    let opened = started.project_path.clone().expect("opened");
    assert_eq!(opened, std::fs::canonicalize(&proj).expect("canonical"));
    assert!(opened.is_absolute());
    reopen::note_presented(&dir);

    std::fs::write(dir.join(crate::reopen::LAST_PROJECT_FILE), "{\"path\":\"job.camproj\"}").expect("plant");
    let mut refused = State::new();
    assert!(!reopen::at_start(&mut refused, &[], &dir));
    assert_eq!(refused.project_path, None);
    assert!(refused.status.contains("not absolute"), "{}", refused.status);
    let _ = std::fs::remove_dir_all(&dir);
}
