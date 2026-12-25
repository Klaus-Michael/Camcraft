//! #7552: the last-project record stores a canonical or absolute path and
//! refuses one that is not absolute. The guard file is a separate write.
//!
//! Provenance: our own tests over `camcraft_app::reopen`.
//!
//! Gate map: covers app::reopen.

use std::path::{Path, PathBuf};

use camcraft_app::reopen::{self, LAST_PROJECT_FILE, Loaded};

fn dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft_reopen_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    std::fs::canonicalize(&d).expect("canonical test folder")
}

fn touch(d: &Path, name: &str) -> PathBuf {
    let p = d.join(name);
    std::fs::write(&p, b"{}").expect("write a fixture file");
    p
}

#[test]
fn a_dotted_path_is_stored_canonical_and_a_relative_record_is_refused() {
    let d = dir("form");
    std::fs::create_dir_all(d.join("sub")).expect("sub folder");
    let file = touch(&d, "job.camproj");
    let via = d.join("sub").join("..").join("job.camproj");
    reopen::record(&d, Some(&via)).expect("record the dotted path");
    match reopen::load(&d) {
        Loaded::Ready(p) => {
            assert_eq!(p, std::fs::canonicalize(&file).expect("canonical file"));
            assert!(p.is_absolute());
        }
        other => panic!("expected the canonical file, got {other:?}"),
    }

    let planted = "{\n  \"path\": \"job.camproj\"\n}\n";
    std::fs::write(d.join(LAST_PROJECT_FILE), planted).expect("plant a relative record");
    assert_eq!(reopen::load(&d), Loaded::NotAbsolute);

    let kept = std::fs::read_to_string(d.join(LAST_PROJECT_FILE)).expect("record still there");
    assert!(
        kept.contains("job.camproj"),
        "a refused path does not clear the record"
    );
    reopen::record(&d, Some(Path::new(""))).expect_err("an empty path has no absolute form");
    let still = std::fs::read_to_string(d.join(LAST_PROJECT_FILE)).expect("old record kept");
    assert!(
        still.contains("job.camproj"),
        "a refused record leaves the file unchanged"
    );
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_file_is_stored_absolute_and_clearing_removes_the_record() {
    let d = dir("missing");
    let missing = d.join("gone.camproj");
    reopen::record(&d, Some(&missing)).expect("record a path that is not on disk yet");
    match reopen::load(&d) {
        Loaded::Ready(p) => {
            assert_eq!(p, missing);
            assert!(p.is_absolute());
        }
        other => panic!("expected the absolute missing path, got {other:?}"),
    }
    reopen::record(&d, None).expect("clear");
    assert_eq!(reopen::load(&d), Loaded::Absent);
    reopen::record(&d, None).expect("clearing twice is fine");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_damaged_record_is_named_and_the_guard_round_trips() {
    let d = dir("guard");
    std::fs::write(d.join(LAST_PROJECT_FILE), "not json").expect("damage the record");
    assert_eq!(reopen::load(&d), Loaded::Damaged);
    assert!(!reopen::guard_present(&d));
    reopen::arm_guard(&d).expect("arm");
    assert!(reopen::guard_present(&d));
    reopen::clear_guard(&d).expect("clear");
    assert!(!reopen::guard_present(&d));
    reopen::clear_guard(&d).expect("clearing an absent guard is fine");
    let _ = std::fs::remove_dir_all(&d);
}
