// Provenance: our own timing probe of the post job's stop (#7054 S5). It
// reads the public API only. Run it with:
// cargo test -p camcraft-app --release --test files_d_to_h -- probe_stop --ignored --nocapture --test-threads=1
use std::sync::Arc;
use std::time::{Duration, Instant};

use camcraft_app::document_copy::Staged;
use camcraft_app::posting;
use camcraft_app::posting::job::{check_with_inputs, Checked, Inputs, PostRequest, Watch};

use super::catalog::case_file;
use super::support::{open, Folder};

/// A whole post with and without a watch, then one that is stopped at each
/// tenth of its time: how long the worker runs on after the stop.
#[test]
#[ignore = "measurement probe (#7054 S5): run with --release -- --ignored --nocapture --test-threads=1"]
fn probe_how_fast_a_stop_ends_a_long_post() {
    for case in ["2d/adaptive-pocket", "multiaxis/wrapped", "multiaxis/wrap-right-inch", "3d/rough-finish"] {
        let live = open(&case_file(case));
        let dir = Folder::new("probe-stop");
        let request = PostRequest::Program(dir.0.join("job.nc"));
        let run = |stop: Option<Duration>| {
            let (staged, inputs, watch) = (Staged::of(&live).expect("stage"), Inputs::capture(&live, &request), Arc::new(Watch::default()));
            let (on, ask) = (Arc::clone(&watch), request.clone());
            let from = Instant::now();
            let worker = std::thread::spawn(move || check_with_inputs(staged, ask, None, inputs, on));
            let Some(after) = stop else {
                let end = worker.join().expect("ends");
                return (from.elapsed(), Duration::ZERO, watch.reading(), matches!(end, Checked::Passed(_)));
            };
            std::thread::sleep(after);
            let at = watch.reading();
            let pressed = Instant::now();
            watch.stop();
            let end = worker.join().expect("ends");
            (from.elapsed(), pressed.elapsed(), at, matches!(end, Checked::Passed(_)))
        };
        let from = Instant::now();
        let posted = posting::post_mounts(&live, &dir.0.join("window.nc")).is_ok();
        let window = from.elapsed();
        let (whole, _, _, passed) = run(None);
        println!("STOP|{case}|window {window:.1?} posted {posted}|job {whole:.1?} passed {passed}");
        for tenth in 1..10 {
            let (_, took, at, passed) = run(Some(whole * tenth / 10));
            assert!(!passed, "a stopped post never passes");
            println!("STOP|{case}|at {tenth}0 %|{:?} {}/{} meter {:.2}|ended after {took:.1?}", at.stage, at.record, at.records, at.fraction());
        }
    }
}
