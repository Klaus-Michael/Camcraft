//! #6721: with "Regenerate toolpaths when a linked model changes" on, the
//! link check's re-import is followed by a regeneration of the operations
//! that the update left Stale: a second undo step after the update's. Off,
//! the check is as before (the operations only go Stale). Pinned here: a
//! changed file waits one check to settle (two writes, one import, one
//! regeneration); an op Stale for another cause is left for the user; a
//! failing op keeps its path and Stale tag and is named; a change during a
//! running batch is imported after it; an update that lands under a
//! running generation regenerates when it ends, unless the update was
//! undone or the preference turned off; Cancel and a new document take
//! the mark and a waiting regeneration away; a linked STEP and `.sc` file end
//! Current; nothing is posted or saved.
//! Provenance: our own tests over our own fixtures (`testdata/models`).

use super::*;
use camcraft_app::commands::DeleteEntity;

/// The job of `linked_job` with the preference on.
fn on(path: &Path) -> State {
    let mut state = linked_job(path);
    state.regenerate_linked = true;
    state
}

/// The cached path of `name`, as text to compare.
fn toolpath(state: &State, name: &str) -> Option<String> {
    model::find_by_name(&state.world, name).and_then(|e| model::toolpath_of(&state.world, &e)).map(|t| format!("{:?}", t.path))
}

fn op_status(state: &State, name: &str) -> OpStatus {
    operation::status_of(&state.world, &model::find_by_name(&state.world, name).expect(name))
}

/// The file of `Dir` with one side wall left out: an open mesh, which the
/// import takes and every generator refuses ("cannot be sliced").
fn open_box() -> String {
    let full = box_stl(10.0, 10.0, 5.0);
    let mut facets = full.split(" facet normal");
    let mut out = facets.next().unwrap_or_default().to_owned();
    // Facets 5 and 6 are the y = 0 wall (`box_stl`'s third quad).
    for (k, facet) in facets.enumerate() {
        if k != 4 && k != 5 {
            out.push_str(" facet normal");
            out.push_str(facet);
        }
    }
    out
}

#[test]
fn off_the_operations_only_go_stale_as_before() {
    let dir = Dir::new("regen-off");
    let mut state = linked_job(&dir.part());
    assert!(!state.regenerate_linked, "off by default");
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 2, "imported at the first check, as before: {}", state.status);
    assert_eq!(status(&state), OpStatus::Stale, "and nothing regenerates");
    assert!(state.status.starts_with("updated part"), "{}", state.status);
    tick(&mut state, &mut at, 2);
    assert_eq!(status(&state), OpStatus::Stale);
    assert!(state.history.undo(&state.world));
    assert_eq!(rev(&state), 1, "the one undo step is the update");
}

#[test]
fn on_the_change_regenerates_as_a_second_undo_step() {
    let dir = Dir::new("regen-on");
    let mut state = on(&dir.part());
    let old = toolpath(&state, "Face1");
    let mut at = Instant::now() + INTERVAL;
    dir.write(16.0, 10.0, 5.0);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 1, "the changed file waits one check to settle");
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 2, "{}", state.status);
    assert_eq!(status(&state), OpStatus::Ok, "{}", state.status);
    assert_eq!(
        state.status,
        "part: its file changed - imported again, regenerating its Stale operations - regenerated 1 operation(s)"
    );
    assert_ne!(toolpath(&state, "Face1"), old, "a new path");
    assert!(std::fs::read_dir(&dir.0).expect("dir").count() == 1, "nothing posted or saved beside the part");

    assert!(state.history.undo(&state.world), "undo the regeneration");
    assert_eq!((rev(&state), status(&state)), (2, OpStatus::Stale));
    assert!(state.history.undo(&state.world), "undo the update");
    assert_eq!((rev(&state), status(&state)), (1, OpStatus::Ok));
    assert_eq!(toolpath(&state, "Face1"), old);
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 1, "the undo stays");
}

#[test]
fn an_op_stale_for_another_cause_is_left_for_the_user() {
    let dir = Dir::new("regen-other");
    let mut state = on(&dir.part());
    let w = &state.world;
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("tool");
    state.history.execute(w, AddTool::new(w, "EM-0600-4FL", tool).expect("add tool"));
    let op = CreateOperation::new(w, "Face2", "EM-0600-4FL", SrcRef::Entity("part".into()), face()).expect("Face2");
    state.history.execute(w, op);
    state.history.execute(w, GenerateOperation::new(w, "Face2").expect("generate"));
    state.history.execute(w, DeleteEntity::new(w, "EM-0600-4FL").expect("delete its tool"));
    assert_eq!(op_status(&state, "Face2"), OpStatus::Stale, "Stale before the change");
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 2);
    assert_eq!(op_status(&state, "Face1"), OpStatus::Ok, "{}", state.status);
    assert_eq!(op_status(&state, "Face2"), OpStatus::Stale, "left for the user");
    assert!(state.status.ends_with("regenerated 1 operation(s)"), "not run, not named: {}", state.status);
}

#[test]
fn a_failing_op_keeps_its_path_and_stale_tag_and_is_named() {
    let dir = Dir::new("regen-fail");
    let mut state = on(&dir.part());
    let old = toolpath(&state, "Face1");
    let mut at = Instant::now() + INTERVAL;
    std::fs::write(dir.part(), open_box()).expect("write an open part");
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 2, "the open mesh imports: {}", state.status);
    assert_eq!(status(&state), OpStatus::Stale, "{}", state.status);
    assert_eq!(toolpath(&state, "Face1"), old, "its old path");
    assert!(
        state.status.starts_with("part: its file changed - imported again, regenerating its Stale operations - nothing regenerated - Face1: "),
        "{}",
        state.status
    );
    assert!(state.history.undo(&state.world), "the update is the last undo step");
    assert_eq!(rev(&state), 1);
}

#[test]
fn two_writes_within_a_check_give_one_import_and_one_regeneration() {
    let dir = Dir::new("regen-debounce");
    let mut state = on(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 7.0);
    tick(&mut state, &mut at, 2);
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 1, "still moving: not imported");
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    tick(&mut state, &mut at, 2);
    assert_eq!(rev(&state), 2, "one import of the settled file: {}", state.status);
    assert_eq!(status(&state), OpStatus::Ok);
    let source = model::find_by_name(&state.world, "part").and_then(|e| model_source::of(&state.world, &e));
    assert_eq!(source, model_source::read(&dir.part()).ok(), "of the last write");
    assert!(state.history.undo(&state.world));
    assert_eq!((rev(&state), status(&state)), (2, OpStatus::Stale), "one regeneration");
    assert!(state.history.undo(&state.world));
    assert_eq!((rev(&state), status(&state)), (1, OpStatus::Ok), "one update");
}

#[test]
fn a_change_during_a_running_batch_is_imported_and_regenerated_after_it() {
    let dir = Dir::new("regen-busy");
    let mut state = linked_job(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 7.0);
    tick(&mut state, &mut at, 2);
    assert_eq!((rev(&state), status(&state)), (2, OpStatus::Stale));
    // "Regenerate all stale" runs on the worker; the test holds its round.
    state.gen_jobs.background = true;
    let (round, tx) = state.hold_batch_for_test();
    state.regenerate_linked = true;
    dir.write(10.0, 10.0, 8.0);
    for _ in 0..3 {
        at += Duration::from_secs(2);
        check(&mut state, at);
        assert!(state.pending.is_empty() && !state.import_in_progress(), "no import while the batch runs");
    }
    assert_eq!(rev(&state), 2);
    tx.send(round.finish()).expect("the batch listens");
    state.settle();
    assert_eq!(status(&state), OpStatus::Ok, "the batch finished whole: {}", state.status);
    // Wait for the real condition (the import landed), not a fixed tick count:
    // on a loaded host the second check may run before the file reads stable.
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    while rev(&state) != 3 && std::time::Instant::now() < deadline {
        tick(&mut state, &mut at, 2);
    }
    assert_eq!(rev(&state), 3, "then the change is imported: {}", state.status);
    assert_eq!(status(&state), OpStatus::Ok, "and regenerated: {}", state.status);
    assert_eq!(state.status, "regenerated 1 operation(s)");
}

/// The update lands while a single generation runs (the user started one
/// during the import): the regeneration waits for it. `keep` leaves the
/// preference on; off, the waiting regeneration is dropped.
fn update_under_a_generation(keep: bool) -> State {
    let dir = Dir::new(if keep { "regen-wait-on" } else { "regen-wait-off" });
    let mut state = on(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    at += Duration::from_secs(2);
    check(&mut state, at);
    assert_eq!(state.pending.len(), 1, "the import is queued: {}", state.status);
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_jobs.run_with("Face1", rx);
    while rev(&state) < 2 {
        state.drain_actions();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(status(&state), OpStatus::Stale, "the regeneration waits");
    state.regenerate_linked = keep;
    drop(tx);
    state.settle();
    // The next frame: the link check runs before the generation's poll.
    state.settle();
    assert!(!state.gen_jobs.busy());
    state
}

#[test]
fn a_regeneration_waits_for_a_running_generation() {
    let state = update_under_a_generation(true);
    assert_eq!(status(&state), OpStatus::Ok, "it ran after the generation: {}", state.status);
}

#[test]
fn an_undo_of_the_update_drops_a_waiting_regeneration() {
    let dir = Dir::new("regen-wait-undo");
    let mut state = on(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    at += Duration::from_secs(2);
    check(&mut state, at);
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_jobs.run_with("Face1", rx);
    while rev(&state) < 2 {
        state.drain_actions();
        std::thread::sleep(Duration::from_millis(2));
    }
    state.run(CommandKind::Undo);
    assert_eq!(rev(&state), 1);
    // A later edit makes the op Stale for its own cause: left for the user.
    let mut params = face();
    if let OpParams::Face { stepover, .. } = &mut params {
        *stepover = 2.0;
    }
    let edit = camcraft_app::commands::EditOperationParams::new(&state.world, "Face1", params).expect("edit");
    state.history.execute(&state.world, edit);
    assert_eq!(status(&state), OpStatus::Stale);
    drop(tx);
    state.settle();
    state.settle();
    assert_eq!((rev(&state), status(&state)), (1, OpStatus::Stale), "not regenerated: {}", state.status);
    assert!(state.history.undo(&state.world), "the last step is the edit");
    assert_eq!(status(&state), OpStatus::Ok);
}

#[test]
fn turning_the_preference_off_drops_a_waiting_regeneration() {
    let state = update_under_a_generation(false);
    assert_eq!(status(&state), OpStatus::Stale, "{}", state.status);
}

/// A queued link import that is cancelled is not the link's any more: a
/// manual import of the same file after it does not regenerate.
#[test]
fn a_cancelled_link_import_leaves_a_later_manual_import_alone() {
    let dir = Dir::new("regen-cancel");
    let mut state = on(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(16.0, 10.0, 5.0);
    tick(&mut state, &mut at, 2);
    at += Duration::from_secs(2);
    check(&mut state, at);
    assert_eq!(state.pending.len(), 1, "the link import is queued: {}", state.status);
    // The import starts (its result held by the test), then Cancel.
    state.pending.clear();
    let (_tx, rx) = std::sync::mpsc::channel();
    let (_stop, ended) = state.import_with_for_test(dir.part(), rx);
    state.cancel_import();
    ended.store(true, std::sync::atomic::Ordering::Release);
    state.run(CommandKind::ImportFile(dir.part()));
    state.settle();
    assert_eq!(rev(&state), 2, "the manual import lands: {}", state.status);
    assert_eq!(status(&state), OpStatus::Stale, "and nothing regenerates: {}", state.status);
}

/// A regeneration that waits under a running generation goes with its
/// document: a new document whose model "part" stands at the same revision,
/// with a Stale operation, is not regenerated.
#[test]
fn a_waiting_regeneration_goes_with_its_document() {
    use camcraft_app::commands::{ImportModel, UpdateModel};
    use camcraft_app::geometry::{Point3, cube};
    let dir = Dir::new("regen-new-doc");
    let mut state = on(&dir.part());
    let mut at = Instant::now() + INTERVAL;
    dir.write(10.0, 10.0, 8.0);
    tick(&mut state, &mut at, 2);
    at += Duration::from_secs(2);
    check(&mut state, at);
    let (tx, rx) = std::sync::mpsc::channel();
    state.gen_jobs.run_with("Face1", rx);
    while rev(&state) < 2 {
        state.drain_actions();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(status(&state), OpStatus::Stale, "the regeneration waits");
    state.discard_confirmed = true;
    state.run(CommandKind::NewDocument);
    assert!(model::find_by_name(&state.world, "part").is_none(), "a new document: {}", state.status);
    // The new document, built without a frame between: "part" at revision
    // 2 (an import and an update) with a Stale Face1.
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let stock = SetStock::new(w, StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock");
    state.history.execute(w, stock);
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    state.history.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    let op = CreateOperation::new(w, "Face1", TOOL, SrcRef::Entity("part".into()), face()).expect("Face1");
    state.history.execute(w, op);
    state.history.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    state.history.execute(w, UpdateModel::new(w, "part", cube(Point3::ZERO, Point3::new(16.0, 10.0, 5.0))).expect("update"));
    assert_eq!((rev(&state), status(&state)), (2, OpStatus::Stale));
    drop(tx);
    state.settle();
    state.settle();
    assert_eq!(status(&state), OpStatus::Stale, "not regenerated in the new document: {}", state.status);
}

fn testdata(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models").join(name)
}

/// A linked `.sc` and STEP part whose file is replaced by another design
/// (another size) ends Current with no click.
#[test]
fn a_linked_sc_and_step_file_end_current() {
    for (from, to) in [("design_units_cm.sc", "design_units_m.sc"), ("box.step", "filleted_block.step")] {
        let dir = Dir::new("regen-cad");
        let ext = from.rsplit('.').next().unwrap_or_default();
        let part = dir.0.join(format!("part.{ext}"));
        std::fs::copy(testdata(from), &part).expect("copy");
        let mut state = on(&part);
        let mut at = Instant::now() + INTERVAL;
        std::fs::copy(testdata(to), &part).expect("change");
        tick(&mut state, &mut at, 2);
        tick(&mut state, &mut at, 2);
        assert_eq!(rev(&state), 2, "{from} -> {to}: {}", state.status);
        assert_eq!(status(&state), OpStatus::Ok, "{from} -> {to}: {}", state.status);
    }
}
