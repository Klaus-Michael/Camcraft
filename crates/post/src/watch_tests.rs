//! Provenance: our own tests of the post's watch (#7054 S5).

use serde_json::Value;

use super::*;
use crate::post::engine::run;

const STAGES: [Stage; 9] = [
    Stage::Copying,
    Stage::Streams,
    Stage::Stock { at: 1, of: 2 },
    Stage::Stock { at: 2, of: 2 },
    Stage::Mount { at: 1, of: 2 },
    Stage::Mount { at: 2, of: 2 },
    Stage::File { at: 2, of: 2 },
    Stage::Checked,
    Stage::Writing,
];

/// More loops than a hook may run at once, in calls: a script that stays
/// busy far longer than a test, and then ends in its own words.
const LONG: &str = "function turn() { for (var i = 0; i < 900000; i++) {} }\n\
    function stay() { for (var k = 0; k < 900000; k++) { turn(); } throw new Error(\"the end\"); }\n";

#[test]
fn the_meter_goes_up_with_the_stages_and_is_never_full() {
    let mut last = -1.0;
    for stage in STAGES {
        for (record, records) in [(0, 0), (0, 4), (3, 4), (4, 4), (9, 4)] {
            let f = Reading { stage, record, records }.fraction();
            assert!((0.0..1.0).contains(&f), "{stage:?} {record}/{records}: {f}");
        }
        let f = Reading { stage, ..Reading::default() }.fraction();
        assert!(f >= last, "{stage:?}: {f} after {last}");
        last = f;
    }
    let f = |record| Reading { stage: Stage::Mount { at: 1, of: 1 }, record, records: 10 }.fraction();
    assert!(f(9) > f(1), "the records move it inside one mount");
    assert_eq!(Reading { stage: Stage::Stock { at: 1, of: 0 }, ..Reading::default() }.fraction(), 0.05);
}

#[test]
fn a_thread_without_a_scope_never_stops_and_a_stop_is_final_in_its_scope() {
    assert_eq!((enter(Stage::Writing), check(), stopped()), (Ok(()), Ok(()), false));
    let watch = Arc::new(Watch::default());
    {
        let _scope = Scope::install(Arc::clone(&watch));
        assert_eq!((enter(Stage::Streams), check(), stopped()), (Ok(()), Ok(()), false));
        watch.stop();
        assert!(stopped());
        assert_eq!(check(), Err(STOPPED.to_owned()));
        assert_eq!(enter(Stage::Writing), Err(STOPPED.to_owned()));
    }
    assert_eq!((check(), stopped()), (Ok(()), false), "the drop takes the watch away");
}

/// A stop ends a script in the middle of one hook, not after it: the hook
/// never comes to its own last words.
#[test]
fn a_stop_ends_a_script_inside_one_hook() {
    let watch = Arc::new(Watch::default());
    let mut ctx = Context::default();
    eval(&mut ctx, LONG, Some(&watch)).expect("the functions");
    let from = Arc::clone(&watch);
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        from.stop();
    });
    let end = eval(&mut ctx, "stay()", Some(&watch));
    assert!(matches!(&end, Err(PostError::Refused(why)) if why == STOPPED), "{end:?}");
    stopper.join().expect("the stopper");
    let after = eval(&mut ctx, "1", Some(&watch));
    assert!(matches!(after, Err(PostError::Refused(_))), "a half-run script runs no more");
}

/// A script error stays the script's own words under a watch.
#[test]
fn a_watched_script_ends_as_an_unwatched_one() {
    let watch = Watch::default();
    let short = "var n = 0; function f() { for (var i = 0; i < 90000; i++) { n += i; } return n; }";
    for src in ["f()", "throw new Error(\"no\")", "missing()", "for (var i = 0; i < 2000000; i++) {}", "a b"] {
        let one = |watch: Option<&Watch>| {
            let mut ctx = Context::default();
            ctx.runtime_limits_mut().set_loop_iteration_limit(1_000_000);
            eval(&mut ctx, short, watch).expect("the function");
            eval(&mut ctx, src, watch).map(|v| v.as_number()).map_err(|e| e.to_string())
        };
        assert_eq!(one(Some(&watch)), one(None), "{src}");
    }
}

/// The engine's own run stops; a manifest read of the same thread does not
/// (its answer is kept for later posts).
#[test]
fn only_the_run_of_the_program_stops() {
    let cps = "extension = \"tap\"; function onOpen() { writeln(\"%\"); }";
    let watch = Arc::new(Watch::default());
    let _scope = Scope::install(Arc::clone(&watch));
    let stream = "PARAM OperationName \"A\"\n";
    assert_eq!(run(cps, &Value::Null, stream).expect("posts").program.trim(), "%");
    assert_eq!(watch.reading().records, 1, "the records are counted");
    watch.stop();
    let end = run(cps, &Value::Null, stream);
    assert!(matches!(&end, Err(PostError::Refused(why)) if why == STOPPED), "{end:?}");
    assert_eq!(crate::post::engine::extension_of(cps).expect("the manifest"), "tap");
}
