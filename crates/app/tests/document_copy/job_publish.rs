//! Publication of checked job output through the writer shared with the window.
//! Provenance: CamCraft's post job and shared destination rule (#7417).

use super::{casting_job, each_op, mounts, names, passed, per_op, program, publish, two_mounts, Outcome, PostRequest, Published};
use flecs_ecs::prelude::World;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

fn output_names(live: &World, request: fn(&Path) -> PostRequest) -> [String; 2] {
    let dir = tempfile::tempdir().expect("name probe folder");
    let outcome = match request(dir.path()) {
        PostRequest::Program(_) => mounts(live, dir.path()),
        PostRequest::PerOp { .. } => per_op(live, dir.path()),
    };
    let Outcome::Posted(files) = outcome else { panic!("the fixture must post: {outcome:?}") };
    files.into_iter().map(|file| file.name).collect::<Vec<_>>().try_into().expect("two outputs")
}

#[derive(Clone, Copy)]
enum LinkMode {
    SymlinkBefore,
    HardLinkBefore,
    HardLinkAfter,
}

fn refuse_shared(request: fn(&Path) -> PostRequest, mode: LinkMode) {
    let live = two_mounts();
    let [first_name, second_name] = output_names(&live, request);
    let out = tempfile::tempdir().expect("output folder");
    let spare = out.path().join("previous.keep");
    fs::write(&spare, "OTHER OLD PROGRAM").expect("spare program");
    let (first, second) = (out.path().join(&first_name), out.path().join(&second_name));
    fs::write(&first, "OLD PROGRAM").expect("previous program");
    match mode {
        LinkMode::SymlinkBefore => symlink(&first, &second).expect("symbolic link before checking"),
        LinkMode::HardLinkBefore => fs::hard_link(&first, &second).expect("hard link before checking"),
        LinkMode::HardLinkAfter => {}
    }
    let post = passed(&live, &request(out.path()));
    if matches!(mode, LinkMode::HardLinkAfter) {
        // A hard link keeps the selected path spelling. The writer must
        // compare the file identities that exist at publication.
        fs::hard_link(&first, &second).expect("hard link after checking");
    }
    let mut expected = [first_name.clone(), second_name.clone(), "previous.keep".into()];
    expected.sort();
    assert_eq!(names(out.path()), expected, "the check leaves no temp files");

    let why = publish(post).expect_err("two checked programs reach one file");
    assert!(why.contains("both names reach one file"), "{why}");
    assert!(why.contains(&first_name) && why.contains(&second_name), "{why}");
    for path in [&first, &second] {
        assert_eq!(fs::read_to_string(path).expect("previous program"), "OLD PROGRAM");
    }
    assert_eq!(fs::read_to_string(spare).expect("spare program"), "OTHER OLD PROGRAM");
    assert_eq!(
        fs::symlink_metadata(&second).expect("second name").is_symlink(),
        matches!(mode, LinkMode::SymlinkBefore),
    );
    assert_eq!(names(out.path()), expected, "no temp files remain");
}

#[test]
fn a_post_job_refuses_shared_mount_outputs_linked_before_check() {
    refuse_shared(program, LinkMode::SymlinkBefore);
}

#[test]
fn a_post_job_refuses_hard_linked_mount_outputs_before_check() {
    refuse_shared(program, LinkMode::HardLinkBefore);
}

#[test]
fn a_post_job_refuses_shared_mount_outputs_linked_after_check() {
    refuse_shared(program, LinkMode::HardLinkAfter);
}

#[test]
fn a_post_job_refuses_shared_per_op_outputs_linked_before_check() {
    refuse_shared(each_op, LinkMode::SymlinkBefore);
}

#[test]
fn a_post_job_refuses_hard_linked_per_op_outputs_before_check() {
    refuse_shared(each_op, LinkMode::HardLinkBefore);
}

#[test]
fn a_post_job_refuses_shared_per_op_outputs_linked_after_check() {
    refuse_shared(each_op, LinkMode::HardLinkAfter);
}

#[test]
fn a_post_job_refuses_a_symbolic_link_added_after_check() {
    let live = two_mounts();
    for request in [program as fn(&Path) -> PostRequest, each_op] {
        let [first_name, second_name] = output_names(&live, request);
        let dir = tempfile::tempdir().expect("output folder");
        let (first, second) = (dir.path().join(&first_name), dir.path().join(&second_name));
        fs::write(&first, "FIRST OLD PROGRAM").expect("first program");
        fs::write(&second, "SECOND OLD PROGRAM").expect("second program");
        let post = passed(&live, &request(dir.path()));
        let saved = dir.path().join("second.keep");
        fs::rename(&second, &saved).expect("keep previous second program");
        symlink(&first, &second).expect("symbolic link after checking");
        let mut expected = [first_name, second_name.clone(), "second.keep".into()];
        expected.sort();
        assert_eq!(names(dir.path()), expected, "the check leaves no temp files");

        let why = publish(post).expect_err("the selected output changed after check");
        assert!(why.contains(&second_name) && why.contains("changed while the post was checking"), "{why}");
        assert_eq!(fs::read_to_string(&first).expect("first program"), "FIRST OLD PROGRAM");
        assert_eq!(fs::read_to_string(saved).expect("saved program"), "SECOND OLD PROGRAM");
        assert_eq!(fs::read_link(second).expect("new link stays"), first);
        assert_eq!(names(dir.path()), expected, "no temp files remain");
    }
}

#[test]
fn a_post_job_publishes_one_file_through_its_checked_link() {
    let live = casting_job(true);
    let out = tempfile::tempdir().expect("output folder");
    let share = tempfile::tempdir().expect("target folder");
    let target = share.path().join("machine.nc");
    fs::write(&target, "OLD PROGRAM").expect("previous program");
    let request = program(out.path());
    symlink(&target, request.target()).expect("output link");
    let post = passed(&live, &request);
    assert_eq!(fs::read_to_string(&target).expect("previous program"), "OLD PROGRAM");

    let Published::Mounts(files) = publish(post).expect("publish one program") else { panic!("expected a mount") };
    let [file] = files.as_slice() else { panic!("one mount: {files:?}") };
    assert_eq!(file.path.as_path(), request.target());
    assert_eq!(fs::read_link(request.target()).expect("original link stays"), target);
    assert_ne!(file.posted.program, "OLD PROGRAM");
    assert_eq!(fs::read_to_string(&target).expect("new program"), file.posted.program);
    assert_eq!(names(out.path()), ["job.nc"]);
    assert_eq!(names(share.path()), ["machine.nc"]);
}
