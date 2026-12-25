//! Tests of #7417: a set of NC files in which two names reach one file
//! is refused by name before any file is written, and the old files stay.

use super::write_all;
use std::path::Path;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).expect("read file")
}

/// Every entry of `dir`, sorted, hidden temp files included.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read folder")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn one_new_name_given_twice_is_refused_by_name() {
    let tmp = tempfile::tempdir().expect("temp folder");
    let dir = tmp.path();
    let a = dir.join("job_1.nc");
    let again = dir.join(".").join("job_1.nc");
    let err = write_all(&[(&a, "FIRST"), (&again, "SECOND")]).expect_err("one file, two programs");
    assert!(err.contains("both names reach one file"), "says why: {err}");
    assert!(err.matches("job_1.nc").count() >= 2, "names the two: {err}");
    assert!(listing(dir).is_empty(), "nothing written, no temp left: {:?}", listing(dir));
}

#[test]
fn one_old_file_given_twice_keeps_its_text() {
    let tmp = tempfile::tempdir().expect("temp folder");
    let dir = tmp.path();
    let (a, b) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
    std::fs::write(&a, "OLD").expect("old");
    std::fs::write(&b, "OLD B").expect("old b");
    let err = write_all(&[(&a, "FIRST"), (&b, "B"), (&dir.join(".").join("job_1.nc"), "SECOND")])
        .expect_err("one file, two programs");
    assert!(err.contains("both names reach one file"), "{err}");
    assert_eq!((read(&a), read(&b)), ("OLD".to_string(), "OLD B".to_string()));
    assert_eq!(listing(dir), ["job_1.nc", "job_2.nc"]);
}

#[cfg(unix)]
mod unix {
    use super::super::write_all_with;
    use super::{listing, read, write_all};
    use std::os::unix::fs::symlink;
    use std::path::Path;

    fn assert_linked_outputs_refused(
        link_one: impl FnOnce(&Path, &Path),
        link_two: impl FnOnce(&Path, &Path),
        expect_symlinks: bool,
    ) {
        let tmp = tempfile::tempdir().expect("temp folder");
        let (out, share) = (tmp.path().join("out"), tmp.path().join("share"));
        std::fs::create_dir(&out).expect("out");
        std::fs::create_dir(&share).expect("share");
        let shared = share.join("mount.nc");
        std::fs::write(&shared, "OLD").expect("old");
        let (one, two) = (out.join("job_MOUNT-ONE.nc"), out.join("job_MOUNT-TWO.nc"));
        link_one(&shared, &one);
        link_two(&shared, &two);

        let err = write_all(&[(&one, "MOUNT-ONE"), (&two, "MOUNT-TWO")]).expect_err("must refuse");
        assert!(err.contains("job_MOUNT-ONE.nc") && err.contains("job_MOUNT-TWO.nc"), "names the two: {err}");
        assert!(err.contains("both names reach one file"), "says why: {err}");
        if expect_symlinks {
            assert!(err.contains("mount.nc"), "names the file: {err}");
        }
        assert_eq!(read(&shared), "OLD", "the old program stays");
        assert_eq!(read(&one), "OLD");
        assert_eq!(read(&two), "OLD");
        assert_eq!(listing(&share), ["mount.nc"], "no temp left at the target");
        if expect_symlinks {
            for link in [&one, &two] {
                assert!(std::fs::symlink_metadata(link).expect("meta").file_type().is_symlink(), "still a link");
            }
        }
    }

    /// The case of the issue: two output names are links to one file.
    #[test]
    fn two_links_to_one_file_are_refused_by_name() {
        assert_linked_outputs_refused(
            |src, dst| symlink(src, dst).expect("link one"),
            |src, dst| symlink(src, dst).expect("link two"),
            true,
        );
    }

    /// Two hard links to one file in one multi-file write (#7707).
    #[test]
    fn two_hard_links_to_one_file_are_refused_by_name() {
        assert_linked_outputs_refused(
            |src, dst| std::fs::hard_link(src, dst).expect("hard link one"),
            |src, dst| std::fs::hard_link(src, dst).expect("hard link two"),
            false,
        );
    }

    /// One hard link and one symbolic link to the same file (#7707).
    #[test]
    fn a_hard_link_and_a_symlink_to_one_file_are_refused_by_name() {
        assert_linked_outputs_refused(
            |src, dst| std::fs::hard_link(src, dst).expect("hard link"),
            |src, dst| symlink(src, dst).expect("symlink"),
            false,
        );
    }

    /// A link and the file it points to, in one set.
    #[test]
    fn a_link_and_its_target_are_refused_by_name() {
        let tmp = tempfile::tempdir().expect("temp folder");
        let dir = tmp.path();
        let (file, link) = (dir.join("job_1.nc"), dir.join("job_2.nc"));
        std::fs::write(&file, "OLD").expect("old");
        symlink(&file, &link).expect("link");
        let err = write_all(&[(&file, "ONE"), (&link, "TWO")]).expect_err("must refuse");
        assert!(err.contains("job_1.nc") && err.contains("job_2.nc"), "{err}");
        assert_eq!(read(&file), "OLD");
    }

    /// The check at placing: a name that was free at staging but reaches a
    /// program placed earlier in the same run (two spellings of one new
    /// file on a file system without case) puts the set back.
    #[test]
    fn a_free_name_that_reaches_an_earlier_new_program_is_refused() {
        let tmp = tempfile::tempdir().expect("temp folder");
        let dir = tmp.path();
        let (a, b, c) = (dir.join("job_1.nc"), dir.join("job_2.nc"), dir.join("job_3.nc"));
        std::fs::write(&c, "OLD C").expect("old c");
        let mut placed = 0;
        let err = write_all_with(&[(&c, "NEW C"), (&a, "NEW A"), (&b, "NEW B")], |new, target| {
            std::fs::rename(new, target)?;
            placed += 1;
            if placed == 2 {
                // job_2.nc now reaches job_1.nc, as a second spelling would.
                symlink(target, &b)?;
            }
            Ok(())
        })
        .expect_err("must refuse");
        assert!(err.contains("job_1.nc") && err.contains("job_2.nc"), "{err}");
        assert_eq!(read(&c), "OLD C", "the earlier old file is put back");
        assert!(!a.exists(), "the new job_1.nc is removed");
        assert_eq!(listing(dir), ["job_2.nc", "job_3.nc"], "no temp or backup left");
    }
}
