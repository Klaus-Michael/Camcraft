// Provenance: our own pins of the post job over our own fixtures and
// example catalog (#7054 S3): checked on a copy on another thread, written
// on this one, the same bytes and words as the post in the window.
use std::path::Path;

use camcraft_app::commands::{AddTool, CreateSetup, History, RenameOperation, SelectPost, SetSetupPost, SetStock};
use camcraft_app::document_copy::Staged;
use camcraft_app::posting::job::{check, in_window, publish, Checked, InWindow, PostRequest, Published, Unwritten, STOPPED};
use camcraft_app::posting::{self, agie};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::catalog::case_file;
use super::fixtures::{casting_job, face, op, two_setups, TOOL};
use super::support::{difference, mounts, open, per_op, written, Folder, Outcome};

#[cfg(unix)]
#[path = "job_publish.rs"]
mod publish_tests;

/// `request` checked on a worker thread, as the window's job does.
fn checked(live: &World, request: &PostRequest) -> Checked {
    let (staged, request) = (Staged::of(live).expect("copyable"), request.clone());
    std::thread::spawn(move || check(staged, request, None)).join().expect("the worker ends")
}

fn passed(live: &World, request: &PostRequest) -> Unwritten {
    match checked(live, request) {
        Checked::Passed(post) => post,
        other => panic!("not passed: {other:?}"),
    }
}

fn job(live: &World, request: &PostRequest) -> Outcome {
    assert_eq!(in_window(live, request), None, "the job takes it");
    let post = match checked(live, request) {
        Checked::Passed(post) => post,
        Checked::Refused(why) => return Outcome::Refused(why.reason),
        Checked::NotCopied(why) => panic!("not copied: {why}"),
    };
    match publish(post) {
        Ok(Published::Mounts(files)) => Outcome::Posted(files.iter().map(|f| written(&f.path, &f.posted)).collect()),
        Ok(Published::PerOp(files, _)) => Outcome::Posted(files.iter().map(|f| written(&f.path, &f.posted)).collect()),
        Err(why) => Outcome::Refused(why),
    }
}

fn program(dir: &Path) -> PostRequest {
    PostRequest::Program(dir.join("job.nc"))
}

fn each_op(dir: &Path) -> PostRequest {
    PostRequest::PerOp { dir: dir.to_path_buf(), program: "job".into() }
}

/// The names in a folder, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> =
        std::fs::read_dir(dir).expect("folder").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    out.sort();
    out
}

/// A document of two mounts that posts: a face in each setup, on a box of
/// its own; Setup2 has its own post.
pub fn two_mounts() -> World {
    let (world, mut h) = (new_world(), History::default());
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    for (setup, name) in [("Setup1", "Face1"), ("Setup2", "Face2")] {
        h.execute(&world, CreateSetup::new(&world, None, None).expect(setup));
        let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
        h.execute(&world, stock.expect("box"));
        let mut params = face();
        if let OpParams::Face { cut_z, .. } = &mut params {
            *cut_z = Height::fixed(19.5);
        }
        op(&world, &mut h, name, TOOL, SrcRef::Stock, params);
    }
    h.execute(&world, SetSetupPost::new(&world, "Setup2", Some(PostRef::Named("Siemens 840D".into()))).expect("own post"));
    world
}

/// Post in the window and on the job, each way, and compare. Returns how
/// many files the program post wrote.
fn same(label: &str, live: &World) -> usize {
    let (a, b) = (Folder::new(&format!("{label}-win")), Folder::new(&format!("{label}-job")));
    let here = mounts(live, &a.0);
    assert_eq!(difference(&here, &job(live, &program(&b.0))), None, "{label}: one program");
    assert_eq!(names(&a.0), names(&b.0), "{label}: the same files, no other file");
    let (c, d) = (Folder::new(&format!("{label}-win-op")), Folder::new(&format!("{label}-job-op")));
    assert_eq!(difference(&per_op(live, &c.0), &job(live, &each_op(&d.0))), None, "{label}: one file per operation");
    assert_eq!(names(&c.0), names(&d.0), "{label}: the same files per operation");
    match here {
        Outcome::Posted(files) => files.len(),
        Outcome::Refused(why) => panic!("{label}: the fixture must post: {why}"),
    }
}

#[test]
fn a_background_post_writes_the_bytes_of_the_sync_post() {
    assert_eq!(same("casting", &casting_job(true)), 1);
    assert_eq!(same("mounts", &two_mounts()), 2, "one file for each mount");
    for case in ["2d/contour-tabs", "2d/hole-work", "turning/bushing", "probing/probe-face"] {
        same(case.rsplit('/').next().unwrap_or(case), &open(&case_file(case)));
    }
}

/// Nothing reaches the disk before `publish`, and a dropped post (Cancel)
/// leaves the previous file as it was.
#[test]
fn nothing_is_written_before_publish_and_a_dropped_post_keeps_the_old_file() {
    let live = two_mounts();
    for request in [program, each_op] {
        let dir = Folder::new("unwritten");
        std::fs::write(dir.0.join("job.nc"), "OLD").expect("old file");
        let post = passed(&live, &request(&dir.0));
        assert_eq!(names(&dir.0), ["job.nc"], "the check writes no file, no temporary file");
        drop(post);
        assert_eq!(names(&dir.0), ["job.nc"]);
        assert_eq!(std::fs::read_to_string(dir.0.join("job.nc")).expect("read"), "OLD");
    }
}

/// A write that fails gives the words of the post in the window, and every
/// previous file stands: one program, several mounts, one per operation.
#[test]
fn publish_writes_the_bytes_and_atomicity_of_the_sync_path() {
    let (one, two) = (casting_job(true), two_mounts());
    for (tag, live, request) in [("one", &one, program as fn(&Path) -> PostRequest), ("many", &two, program), ("ops", &two, each_op)] {
        let dir = Folder::new(&format!("atomic-{tag}"));
        let sync = |d: &Path| if tag == "ops" { per_op(live, d) } else { mounts(live, d) };
        let Outcome::Posted(files) = sync(&dir.0) else { panic!("{tag}: the fixture must post") };
        // The last destination becomes a folder: its file cannot be placed.
        let (last, rest) = files.split_last().expect("a file");
        std::fs::remove_file(dir.0.join(&last.name)).expect("remove");
        std::fs::create_dir(dir.0.join(&last.name)).expect("a folder in its place");
        for f in rest {
            std::fs::write(dir.0.join(&f.name), "OLD").expect("old file");
        }
        let before = names(&dir.0);
        let Outcome::Refused(here) = sync(&dir.0) else { panic!("{tag}: the write must fail") };
        let Outcome::Refused(there) = job(live, &request(&dir.0)) else { panic!("{tag}: the job's write must fail") };
        assert_eq!(here, there, "{tag}: the same words");
        assert_eq!(names(&dir.0), before, "{tag}: no file more or less");
        for f in rest {
            assert_eq!(std::fs::read_to_string(dir.0.join(&f.name)).expect("read"), "OLD", "{tag}: {}", f.name);
        }
    }
}

#[test]
fn leftover_files_are_read_after_the_write() {
    let (live, dir) = (two_mounts(), Folder::new("leftover"));
    let post = passed(&live, &each_op(&dir.0));
    // It comes after the check: only a reading at the write can see it.
    std::fs::write(dir.0.join("job_09_Gone.nc"), "OLD").expect("earlier file");
    let Ok(Published::PerOp(files, left)) = publish(post) else { panic!("published") };
    assert_eq!(files.len(), 2);
    assert_eq!(left, [dir.0.join("job_09_Gone.nc")]);
}

#[test]
fn a_folder_that_went_during_the_check_is_refused_in_the_posts_words() {
    let (live, dir) = (two_mounts(), Folder::new("gone"));
    let post = passed(&live, &each_op(&dir.0));
    std::fs::remove_dir_all(&dir.0).expect("remove");
    assert_eq!(publish(post).err(), posting::post_per_op(&live, &dir.0, "job").err());
    assert!(!dir.0.exists());
}

/// The deficits of the casting are not acknowledged: the gate refuses.
#[test]
fn a_refusal_from_the_job_reads_as_the_sync_refusal() {
    let (live, dir) = (casting_job(false), Folder::new("refusal"));
    let here = mounts(&live, &dir.0);
    assert!(matches!(&here, Outcome::Refused(why) if why.starts_with("post blocked")), "{here:?}");
    assert_eq!(difference(&here, &job(&live, &program(&dir.0))), None);
    assert!(names(&dir.0).is_empty());
}

#[test]
fn a_check_that_panics_is_a_refusal_and_writes_nothing() {
    let (live, dir) = (casting_job(true), Folder::new("panic"));
    let staged = Staged::of(&live).expect("copyable");
    let request = program(&dir.0);
    let end = std::thread::spawn(move || check(staged, request, Some(Box::new(|| panic!("a test panic"))))).join().expect("no panic leaves the job");
    assert!(matches!(end, Checked::Refused(why) if why.reason == STOPPED));
    assert!(names(&dir.0).is_empty());
}

/// The posts that stay in the window: a native Agie job by cause, and what
/// refuses before any long check.
#[test]
fn an_agie_job_and_an_early_refusal_stay_in_the_window() {
    let dir = Folder::new("route");
    let live = casting_job(true);
    let mut h = History::default();
    assert_eq!(in_window(&live, &each_op(&dir.0)), None);
    assert_eq!(in_window(&live, &each_op(&dir.0.join("missing"))), Some(InWindow::Refuses));
    let options = posting::post_options(&live);
    posting::post_options_set(&live, camcraft_app::schema::PostOptions { per_op: true, ..options });
    assert_eq!(in_window(&live, &program(&dir.0)), Some(InWindow::Refuses), "Output is one file per operation");
    posting::post_options_set(&live, options);
    h.execute(&live, SelectPost::new(&live, PostRef::Named(agie::POST.into())).expect("Agie post"));
    assert!(matches!(in_window(&live, &program(&dir.0)), Some(InWindow::Because(why)) if why.contains("Agie")));
}

/// The print sees a change of the file, and one of a session value that
/// the file does not hold; an undo gives the first value back.
#[test]
fn the_print_sees_each_change_the_post_reads() {
    let (live, mut h) = two_setups();
    let print = Staged::of(&live).and_then(|s| s.print()).expect("print");
    assert!(print.still(&live));
    h.execute(&live, RenameOperation::new(&live, "Face1", "Other").expect("rename"));
    assert!(!print.still(&live), "a change of the document");
    // A change that keeps the length of the text: only the hash sees it.
    let other = Staged::of(&live).and_then(|s| s.print()).expect("print");
    h.execute(&live, RenameOperation::new(&live, "Face1", "Ether").expect("rename"));
    assert!(!other.still(&live), "a change of the same length");
    assert!(h.undo(&live));
    assert!(h.undo(&live));
    assert!(print.still(&live), "the undone document is the first one");

    let (marked, bare) = (casting_job(true), casting_job(false));
    let of = |w: &World| Staged::of(w).and_then(|s| s.print()).expect("print");
    assert!(of(&marked) != of(&bare), "the acknowledgement counts");
}

#[test]
fn per_op_missing_folder_keeps_sync_refusal_order() {
    let (live, dir) = (casting_job(false), Folder::new("review-refusal-order"));
    let request = each_op(&dir.0);
    assert_eq!(in_window(&live, &request), None);
    std::fs::remove_dir(&dir.0).unwrap();
    let sync = posting::post_per_op(&live, &dir.0, "job").unwrap_err();
    let background = match checked(&live, &request) {
        Checked::Refused(why) => why.reason,
        Checked::Passed(post) => publish(post).unwrap_err(),
        other => panic!("unexpected outcome {other:?}"),
    };
    assert_eq!(background, sync, "the destination vanished after dispatch, and the gate also refuses");
}

#[test]
fn split_one_mount_by_setup_with_nondefault_options() {
    let live = two_mounts();
    let mut h = History::default();
    h.execute(&live, SetSetupPost::new(&live, "Setup2", None).unwrap());
    let mut opts = posting::post_options(&live);
    opts.between_setups = camcraft_app::schema::BetweenSetups::FilePerSetup;
    opts.skip_stops = true;
    posting::post_options_set(&live, opts);
    assert_eq!(same("review-explicit-split", &live), 2);
}

#[test]
fn a_job_uses_the_captured_script_and_refuses_a_changed_script_at_publish() {
    use camcraft_app::posting::job::{Inputs, check_with_inputs};

    let (live, dir) = (two_mounts(), Folder::new("script-changed"));
    let script = dir.0.join("external.cps");
    let source = posting::builtin_post_text("Siemens 840D").unwrap();
    std::fs::write(&script, source).unwrap();
    let mut history = History::default();
    let selected = PostRef::File(script.to_string_lossy().into_owned());
    history.execute(&live, SetSetupPost::new(&live, "Setup2", Some(selected)).unwrap());

    let request = program(&dir.0);
    let inputs = Inputs::capture(&live, &request);
    let staged = Staged::of(&live).unwrap();
    std::fs::write(&script, "invalid JavaScript @").unwrap();
    let result = std::thread::spawn(move || check_with_inputs(staged, request, None, inputs, Default::default())).join().unwrap();
    let Checked::Passed(post) = result else { panic!("the worker must check the captured script: {result:?}") };
    let why = publish(post).unwrap_err();
    assert!(why.contains("external.cps changed while"), "{why}");
    assert_eq!(names(&dir.0), ["external.cps"]);
}

#[cfg(unix)]
#[test]
fn a_post_does_not_follow_a_redirected_output_directory() {
    use std::os::unix::fs::symlink;

    let (live, dir) = (two_mounts(), Folder::new("directory-redirect"));
    let first = dir.0.join("first");
    let other = dir.0.join("other");
    let link = dir.0.join("selected");
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&other).unwrap();
    symlink(&first, &link).unwrap();
    for request in [program(&link), each_op(&link)] {
        let post = passed(&live, &request);
        std::fs::remove_file(&link).unwrap();
        symlink(&other, &link).unwrap();
        let why = publish(post).unwrap_err();
        assert!(why.contains("selected changed while"), "{why}");
        assert!(names(&first).is_empty() && names(&other).is_empty());
        std::fs::remove_file(&link).unwrap();
        symlink(&first, &link).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn a_window_fallback_checks_only_the_links_it_writes() {
    use camcraft_app::posting::job::Inputs;
    use std::os::unix::fs::symlink;

    let (live, dir) = (two_mounts(), Folder::new("fallback-links"));
    let files = posting::post_per_op(&live, &dir.0, "job").unwrap();
    let target = dir.0.join("target.keep");
    let other = dir.0.join("other.keep");
    std::fs::write(&target, "OLD").unwrap();
    std::fs::write(&other, "OTHER").unwrap();
    let output = &files[0].path;
    std::fs::remove_file(output).unwrap();
    symlink(&target, output).unwrap();
    let unrelated = dir.0.join("unrelated");
    symlink(&target, &unrelated).unwrap();
    let inputs = Inputs::capture(&live, &each_op(&dir.0));

    std::fs::remove_file(&unrelated).unwrap();
    symlink(&other, &unrelated).unwrap();
    inputs.verify().unwrap();
    inputs.with_window_destinations(|| posting::post_per_op(&live, &dir.0, "job")).unwrap();
    let approved = std::fs::read_to_string(&target).unwrap();
    assert_ne!(approved, "OLD");

    std::fs::remove_file(output).unwrap();
    symlink(&other, output).unwrap();
    let why = inputs.with_window_destinations(|| posting::post_per_op(&live, &dir.0, "job")).unwrap_err();
    assert!(why.contains("destination") && why.contains("changed"), "{why}");
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "OTHER");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), approved);
}
