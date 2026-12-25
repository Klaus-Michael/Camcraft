// Provenance: our own pins of the stop points and the progress of the post
// job (#7054 S5), over our own fixtures: a stop at any stage is a refusal
// that writes nothing and goes no further, and a refused post never reads
// as complete.
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use camcraft_app::commands::{History, SetSetupPost};
use camcraft_app::document_copy::Staged;
use camcraft_app::posting::job::{check_hold, check_with_inputs, publish, Checked, HoldChecked, Inputs, PostRequest, Stage, Watch, CANCELLED};
use camcraft_app::posting::{op_streams, sim_clause};
use camcraft_app::schema::PostRef;
use camcraft_post::watch::Scope;
use flecs_ecs::prelude::World;

use super::fixtures::casting_job;
use super::job::two_mounts;
use super::support::Folder;

fn program(dir: &Path) -> PostRequest {
    PostRequest::Program(dir.join("job.nc"))
}

fn each_op(dir: &Path) -> PostRequest {
    PostRequest::PerOp { dir: dir.to_path_buf(), program: "job".into() }
}

/// `request` checked on a worker, under `watch`.
fn checked(live: &World, request: PostRequest, watch: &Arc<Watch>) -> Checked {
    let (staged, inputs, watch) = (Staged::of(live).expect("copyable"), Inputs::capture(live, &request), Arc::clone(watch));
    std::thread::spawn(move || check_with_inputs(staged, request, None, inputs, watch)).join().expect("the worker ends")
}

fn stages(per_op: bool) -> Vec<Stage> {
    let mut out = vec![Stage::Copying, Stage::Streams, Stage::Stock { at: 1, of: 2 }, Stage::Stock { at: 2, of: 2 }];
    for at in [1, 2] {
        out.push(if per_op { Stage::File { at, of: 2 } } else { Stage::Mount { at, of: 2 } });
    }
    out.push(Stage::Checked);
    out
}

/// A stop at each stage, the one between two operations of the stock check
/// included: a refusal by name, nothing on the disk, and no later stage.
#[test]
fn a_stop_between_operations_is_a_refusal_never_a_pass() {
    let live = two_mounts();
    for (per_op, request) in [(false, program as fn(&Path) -> PostRequest), (true, each_op)] {
        for stage in stages(per_op) {
            let dir = Folder::new(&format!("stop-{per_op}"));
            std::fs::write(dir.0.join("job.nc"), "OLD").expect("old file");
            let watch = Arc::new(Watch::default());
            watch.stop_at(stage);
            let end = checked(&live, request(&dir.0), &watch);
            assert!(matches!(&end, Checked::Refused(why) if why.reason == CANCELLED), "{stage:?}: {end:?}");
            assert_eq!(watch.reading().stage, stage, "the post went on after its stop");
            assert_eq!(std::fs::read_dir(&dir.0).expect("folder").count(), 1, "{stage:?}: no file more");
            assert_eq!(std::fs::read_to_string(dir.0.join("job.nc")).expect("read"), "OLD");
        }
    }
}

/// The dialog's hold: a stop is never its pass, at any stage.
#[test]
fn a_stopped_hold_is_a_refusal() {
    let live = two_mounts();
    for stage in stages(false).into_iter().filter(|s| *s != Stage::Checked && *s != Stage::Streams) {
        let (staged, watch) = (Staged::of(&live).expect("copyable"), Arc::new(Watch::default()));
        watch.stop_at(stage);
        let on = Arc::clone(&watch);
        let end = std::thread::spawn(move || check_hold(staged, false, None, on)).join().expect("the worker ends");
        assert!(matches!(&end, HoldChecked::Held(Err(why)) if why == CANCELLED), "{stage:?}: {end:?}");
        assert_eq!(watch.reading().stage, stage);
    }
}

/// The gate's stock clause blocks on a stopped walk. As a "not judged"
/// note it would let the program through.
#[test]
fn a_stopped_stock_check_is_a_problem_not_a_note() {
    let live = two_mounts();
    let plain = sim_clause(&live);
    assert_eq!(plain.problem, None);
    let watch = Arc::new(Watch::default());
    let _scope = Scope::install(Arc::clone(&watch));
    assert_eq!(sim_clause(&live), plain, "a watch alone changes no verdict");
    watch.stop();
    assert_eq!(sim_clause(&live).problem.as_deref(), Some(CANCELLED));
}

/// The streams have a stop point for each operation.
#[test]
fn a_stop_ends_the_streams_between_two_operations() {
    let live = two_mounts();
    let watch = Arc::new(Watch::default());
    let _scope = Scope::install(Arc::clone(&watch));
    assert_eq!(op_streams(&live).expect("streams").len(), 2);
    watch.stop();
    assert_eq!(op_streams(&live).err().as_deref(), Some(CANCELLED));
}

/// Two mounts whose second post is `script`.
fn with_script(dir: &Folder, script: &str) -> World {
    let live = two_mounts();
    let file = dir.0.join("own.cps");
    std::fs::write(&file, script).expect("script");
    let post = PostRef::File(file.to_string_lossy().into_owned());
    History::default().execute(&live, SetSetupPost::new(&live, "Setup2", Some(post)).expect("own post"));
    live
}

/// A refusal of the gate, and one of the script on the last mount: the
/// reading never comes to "checks passed", and the meter never to its end.
/// "Writing" is said by the write alone, and a stop before it writes nothing.
#[test]
fn progress_never_reaches_complete_on_a_refusal() {
    let dir = Folder::new("progress");
    let swallow = with_script(&dir, "function onCommand(c) { return false; }");
    for (tag, live, last) in [
        ("gate", casting_job(false), Stage::Stock { at: 1, of: 1 }),
        ("script", swallow, Stage::Mount { at: 2, of: 2 }),
    ] {
        let watch = Arc::new(Watch::default());
        let end = checked(&live, program(&dir.0), &watch);
        assert!(matches!(&end, Checked::Refused(why) if why.reason != CANCELLED), "{tag}: {end:?}");
        assert_eq!(watch.reading().stage, last, "{tag}");
        assert!(watch.reading().fraction() < 0.97, "{tag}: {:?}", watch.reading());
    }
    for request in [program(&dir.0), each_op(&dir.0)] {
        for stop in [true, false] {
            let watch = Arc::new(Watch::default());
            let Checked::Passed(post) = checked(&two_mounts(), request.clone(), &watch) else { panic!("it passes") };
            assert_eq!(watch.reading().stage, Stage::Checked, "nothing is written yet");
            let before = std::fs::read_dir(&dir.0).expect("folder").count();
            if stop {
                watch.stop();
                assert_eq!(publish(post).err().as_deref(), Some(CANCELLED));
                assert_eq!(std::fs::read_dir(&dir.0).expect("folder").count(), before);
            } else {
                assert!(publish(post).is_ok());
                assert_eq!(watch.reading().stage, Stage::Writing);
                assert_eq!(std::fs::read_dir(&dir.0).expect("folder").count(), before + 2);
            }
        }
    }
}

/// A script that stays in one hook ends at the stop too. (Not `onOpen`: the
/// choice of a post runs that once, on an empty stream.)
#[test]
fn a_stop_ends_a_post_inside_the_script_run() {
    let dir = Folder::new("inside");
    let busy = "function turn() { for (var i = 0; i < 900000; i++) {} }\n\
        function onSection() { for (var k = 0; k < 900000; k++) { turn(); } }";
    let live = with_script(&dir, busy);
    let watch = Arc::new(Watch::default());
    let on = Arc::clone(&watch);
    let stopper = std::thread::spawn(move || {
        let from = Instant::now();
        while on.reading().stage != (Stage::Mount { at: 2, of: 2 }) && from.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(200));
        on.stop();
        Instant::now()
    });
    let end = checked(&live, program(&dir.0), &watch);
    let took = stopper.join().expect("the stopper").elapsed();
    assert!(matches!(&end, Checked::Refused(why) if why.reason == CANCELLED), "{end:?}");
    assert_eq!(watch.reading().stage, Stage::Mount { at: 2, of: 2 });
    assert!(took < Duration::from_secs(20), "the stop took {took:?}");
}
