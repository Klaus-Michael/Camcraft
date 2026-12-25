//! #6955: an operation's Browser row says that it generates (its percent,
//! "busy", or "wait") and offers a Cancel. Cancel of
//! one row stops that operation and keeps the queue; on a Regenerate batch
//! it stops the batch's running jobs and writes nothing. The words come
//! from one snapshot for each Browser pass, not one read for each row.
//! Gate map: covers ui::egui_app::browser_live (rows, Cancel), ui::gen_worker
//! (rows, cancel_generation_of) and ui::gen_batch (the watch).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc;

use solidcraft_ui_kit::browser::BrowserState;

use super::generate_progress::stale_contour;
use super::*;
use crate::egui_app::browser_kit::{self, Act, cancel_label};
use crate::egui_app::browser_tree::{Leaf, row_state};
use crate::gen_worker::{GenProgress, overlay_text};
use crate::operation_state::Word;

/// The seed (Contour1) and a second operation, Contour2.
fn two_ops() -> ShellUi {
    let mut sh = ShellUi::seeded();
    let source = model::find_by_name(&sh.state.world, "Contour1").expect("seed op");
    let def = model::operation_of(&sh.state.world, &source).expect("definition");
    sh.state.pending.push_back(CommandKind::CreateOperation {
        name: "Contour2".into(),
        tool: def.tool,
        src: def.src,
        params: def.params,
    });
    sh.state.drain_actions();
    sh
}

/// The words on operation `name`'s row, from one Browser pass.
fn live_of(st: &crate::state::State, name: &str) -> Option<String> {
    let (rows, leaves) = panes::browser_rows(st);
    let ix = leaves.iter().position(|l| matches!(l, Leaf::Op(n) if n == name)).expect("a row for the operation");
    rows[ix].live.clone()
}

type Reply = mpsc::Sender<
    Result<camcraft_app::commands::GenerateOperation, camcraft_app::commands::CommandError>,
>;

/// Contour1 runs with `total` announced steps and `done` of them done.
fn run_contour(st: &mut crate::state::State, total: u64, done: u64) -> (std::sync::Arc<std::sync::atomic::AtomicBool>, Reply) {
    let (tx, rx) = mpsc::channel();
    st.gen_jobs.run_with("Contour1", rx);
    let (flag, progress) = st.gen_jobs.running_handles().expect("a running job");
    if total > 0 {
        progress.add_total(total);
        progress.add_steps(done);
    }
    (flag, tx)
}

#[test]
fn a_running_3d_job_shows_its_percent_on_its_row() {
    let mut sh = two_ops();
    let _job = run_contour(&mut sh.state, 4, 1);
    assert_eq!(live_of(&sh.state, "Contour1").as_deref(), Some("25 %"));
    assert_eq!(live_of(&sh.state, "Contour2"), None, "an idle operation says nothing");
    // The percent grows with the job: a changed input shows at once.
    let (_, progress) = sh.state.gen_jobs.running_handles().expect("running");
    progress.add_steps(2);
    assert_eq!(live_of(&sh.state, "Contour1").as_deref(), Some("75 %"));
}

#[test]
fn a_2d_job_without_a_step_count_says_generating_only() {
    let mut sh = two_ops();
    let _job = run_contour(&mut sh.state, 0, 0);
    assert_eq!(live_of(&sh.state, "Contour1").as_deref(), Some("busy"));
}

#[test]
fn a_queued_operation_says_that_it_waits() {
    let mut sh = two_ops();
    let _job = run_contour(&mut sh.state, 0, 0);
    sh.state.gen_jobs.queue_for_test("Contour2");
    assert_eq!(live_of(&sh.state, "Contour2").as_deref(), Some("wait"));
    assert_eq!(live_of(&sh.state, "Contour1").as_deref(), Some("busy"), "the running one is not 'waiting'");
}

#[test]
fn cancel_on_a_row_stops_that_operation_and_keeps_the_queue() {
    let mut sh = two_ops();
    let (flag, _tx) = run_contour(&mut sh.state, 4, 1);
    sh.state.gen_jobs.queue_for_test("Contour2");
    assert!(sh.state.cancel_generation_of("Contour1"));
    assert!(flag.load(Ordering::Relaxed), "the running job's cancel flag is set");
    assert_eq!(sh.state.gen_jobs.queued(), ["Contour2"], "the rest of the queue is kept");
    assert_eq!(live_of(&sh.state, "Contour1"), None, "its row is quiet again");
}

#[test]
fn cancel_on_a_queued_row_takes_only_that_operation_out() {
    let mut sh = two_ops();
    let (flag, _tx) = run_contour(&mut sh.state, 4, 1);
    sh.state.gen_jobs.queue_for_test("Contour2");
    assert!(sh.state.cancel_generation_of("Contour2"));
    assert!(sh.state.gen_jobs.queued().is_empty());
    assert!(!flag.load(Ordering::Relaxed), "the running job goes on");
    assert!(!sh.state.cancel_generation_of("Contour2"), "nothing is in work for it now");
}

/// One row in the kit Browser with the live words, as the pane draws it.
fn live_row() -> Harness<'static, (BrowserState, Vec<Act>)> {
    let rows = vec![tree_rows::Row {
        label: "Op".into(),
        suffix: String::new(),
        kind: tree_rows::Kind::Op,
        icon: None,
        state: Some(row_state(Word::Stale, "2D Contour")),
        live: Some("25 %".into()),
        mark: None,
        selected: false,
        hidden: false,
        depth: 2,
    }];
    let leaves = vec![Leaf::Op("Op".into())];
    let mut h = Harness::builder().with_size(Vec2::new(248.0, 80.0)).build_ui_state(
        move |ui, (browser, acts): &mut (BrowserState, Vec<Act>)| {
            let (_, next) = browser_kit::show(ui, browser, &rows, &leaves, &HashMap::new(), None);
            acts.extend(next);
        },
        (BrowserState::default(), Vec::new()),
    );
    h.run_steps(2);
    h
}

#[test]
fn the_cancel_action_of_a_row_in_work_asks_to_cancel_that_row() {
    let mut h = live_row();
    assert_eq!(h.get_by_label("Browser: Op").value().as_deref(), Some("25 %"), "the words are the row's value");
    h.get_by_label("Browser: Op").hover();
    h.run_steps(3);
    h.get_by_label(&cancel_label("Op")).click();
    h.run_steps(2);
    assert_eq!(h.state().1, vec![Act::CancelGeneration(0)]);
}

/// The snapshot is built once for a pass, whatever the row count, and not
/// at all while nothing generates.
#[test]
fn one_snapshot_for_each_pass_and_none_when_idle() {
    let mut sh = two_ops();
    let before = crate::gen_worker::row_builds();
    let (rows, _) = panes::browser_rows(&sh.state);
    assert!(rows.iter().filter(|r| r.kind == tree_rows::Kind::Op).count() >= 2);
    assert_eq!(crate::gen_worker::row_builds(), before, "idle: no snapshot");
    let _job = run_contour(&mut sh.state, 4, 1);
    sh.state.gen_jobs.queue_for_test("Contour2");
    let before = crate::gen_worker::row_builds();
    let _ = panes::browser_rows(&sh.state);
    assert_eq!(crate::gen_worker::row_builds() - before, 1, "one for the pass, not one for each row");
}

/// A Regenerate round keeps its flag and one sink for each operation; the
/// row and the overlay read them.
#[test]
fn a_batch_row_shows_its_own_sink_and_the_overlay_counts_the_round() {
    let mut sh = two_ops();
    stale_contour(&mut sh.state);
    let (_round, _tx) = sh.state.hold_batch_for_test();
    let sink = sh.state.gen_jobs.batch.as_ref().and_then(|b| b.watch.sinks.first().map(|(_, s)| std::sync::Arc::clone(s))).expect("a sink");
    sink.add_total(4);
    sink.add_steps(2);
    let name = sh.state.gen_jobs.batch.as_ref().and_then(|b| b.round_names().next().map(str::to_owned)).expect("a name");
    assert_eq!(live_of(&sh.state, &name).as_deref(), Some("50 %"));
    let p = sh.state.generation_progress_of(&name).expect("the operation's own reading");
    assert_eq!(p.percent, Some(50), "the operation page and the Jobs tab read the sink too");
    assert_eq!(p.label, name, "the operation's own reading, not the round's overlay label");
    assert_eq!(sh.state.generation_word(&name).as_deref(), Some("Generating 50 %"), "the operation page keeps its longer words");
    let overlay = sh.state.gen_progress().expect("the overlay");
    assert!(overlay.label.contains("0 finished, round 1"), "{}", overlay.label);
    assert!(overlay_text(&GenProgress { secs: 0.0, ..overlay }).contains(" - 50 % - "), "the one operation's percent");
}

/// Cancel on the row of a batch's operation cancels the batch: the shared
/// flag is set, nothing is written, and the late round lands nothing.
#[test]
fn cancel_on_a_batch_row_sets_the_batch_flag_and_writes_nothing() {
    let mut sh = two_ops();
    stale_contour(&mut sh.state);
    let before = sh.state.history.done_len();
    let (round, tx) = sh.state.hold_batch_for_test();
    let flag = sh.state.gen_jobs.batch.as_ref().map(|b| std::sync::Arc::clone(&b.watch.cancel)).expect("a flag");
    let name = sh.state.gen_jobs.batch.as_ref().and_then(|b| b.round_names().next().map(str::to_owned)).expect("a name");
    assert!(sh.state.cancel_generation_of(&name));
    assert!(flag.load(Ordering::Relaxed), "the batch's running jobs are told to stop");
    assert!(sh.state.gen_jobs.batch.is_none(), "the batch ends");
    assert!(sh.state.status.contains("regenerate all cancelled"), "{}", sh.state.status);
    let _ = tx.send(round.finish());
    sh.state.poll_generation();
    assert_eq!(sh.state.history.done_len(), before, "a cancelled batch writes no history entry");
}

/// The overlay's Cancel sets the same flag (`abandon`).
#[test]
fn the_overlay_cancel_sets_the_batch_flag() {
    let mut sh = two_ops();
    stale_contour(&mut sh.state);
    let _held = sh.state.hold_batch_for_test();
    let flag = sh.state.gen_jobs.batch.as_ref().map(|b| std::sync::Arc::clone(&b.watch.cancel)).expect("a flag");
    sh.state.cancel_generation();
    assert!(flag.load(Ordering::Relaxed));
}

/// A real batch on the worker counts into the sinks of its round, so its
/// operations read complete when it has landed.
#[test]
fn a_real_batch_counts_into_the_sinks_of_its_round() {
    let mut sh = two_ops();
    sh.state.gen_jobs.background = true;
    stale_contour(&mut sh.state);
    sh.state.regenerate_all();
    let sinks: Vec<_> = sh.state.gen_jobs.batch.as_ref().map(|b| b.watch.sinks.iter().map(|(_, s)| std::sync::Arc::clone(s)).collect()).expect("a batch");
    assert!(!sinks.is_empty());
    sh.state.settle();
    assert!(sinks.iter().all(|s| s.reading().complete), "the worker installed each sink");
}

/// The next round keeps the flag and counts the earlier round's operations
/// as finished.
#[test]
fn the_next_round_keeps_the_flag_and_counts_the_finished_operations() {
    let first = crate::gen_batch::Watch::first(&["a".to_owned(), "b".to_owned()]);
    let flag = std::sync::Arc::clone(&first.cancel);
    assert_eq!((first.completed, first.round), (0, 1));
    let next = first.next(&["c".to_owned()]);
    assert_eq!((next.completed, next.round), (2, 2));
    assert!(std::sync::Arc::ptr_eq(&flag, &next.cancel), "one flag for the whole batch");
    assert_eq!(next.sinks.len(), 1);
}

/// Cancel on a batch row ends the batch only. A single operation that waits
/// behind the batch keeps its place in the queue and its "wait" word.
#[test]
fn cancel_on_a_batch_row_keeps_the_single_operations_queued_behind_it() {
    let mut sh = two_ops();
    stale_contour(&mut sh.state);
    let _held = sh.state.hold_batch_for_test();
    sh.state.gen_jobs.queue_for_test("Contour2");
    assert_eq!(live_of(&sh.state, "Contour2").as_deref(), Some("wait"));
    assert!(sh.state.cancel_generation_of("Contour1"));
    assert!(sh.state.gen_jobs.batch.is_none(), "the batch ends");
    assert_eq!(sh.state.gen_jobs.queued(), ["Contour2"], "the queue is kept");
}

fn rows_with_live(n: usize, live: Option<usize>) -> (Vec<tree_rows::Row>, Vec<Leaf>) {
    let rows = (0..n)
        .map(|ix| tree_rows::Row {
            label: format!("Op{ix}"),
            suffix: String::new(),
            kind: tree_rows::Kind::Op,
            icon: None,
            state: Some(row_state(Word::Stale, "2D Contour")),
            live: (Some(ix) == live).then(|| "42 %".to_owned()),
            mark: None,
            selected: false,
            hidden: false,
            depth: 2,
        })
        .collect();
    (rows, (0..n).map(|ix| Leaf::Op(format!("Op{ix}"))).collect())
}

/// The Cancel texts are made for a row in work only: none while nothing
/// generates, one for one row in work among fifty rows.
#[test]
fn only_a_row_in_work_gets_cancel_texts() {
    use crate::egui_app::browser_live::{RowActions, cancel_pairs};
    let (idle, leaves) = rows_with_live(50, None);
    let keys = browser_kit::keys(&idle, &leaves);
    let before = cancel_pairs();
    let acts = RowActions::new(&idle, &keys);
    assert_eq!(cancel_pairs(), before, "an idle frame makes no Cancel text");
    assert!(acts.of(&idle).iter().all(Vec::is_empty), "and no row has an action");
    let (busy, leaves) = rows_with_live(50, Some(7));
    let keys = browser_kit::keys(&busy, &leaves);
    let acts = RowActions::new(&busy, &keys);
    assert_eq!(cancel_pairs() - before, 1, "one text for the one row in work, not one for each row");
    let all = acts.of(&busy);
    assert_eq!(all.iter().filter(|a| !a.is_empty()).count(), 1);
    assert_eq!(all[7][0].label, cancel_label("Op7"));
}

/// A round of 300 operations: the snapshot reads each sink in hand and
/// searches none by name, and a row finds its words at once.
#[test]
fn a_round_of_300_operations_searches_no_sink_by_name() {
    let mut sh = two_ops();
    stale_contour(&mut sh.state);
    let _held = sh.state.hold_batch_for_test();
    let names: Vec<String> = (0..300).map(|n| format!("Op{n}")).collect();
    let watch = crate::gen_batch::Watch::first(&names);
    let sink = std::sync::Arc::clone(&watch.sinks[299].1);
    sink.add_total(4);
    sink.add_steps(2);
    sh.state.gen_jobs.batch.as_mut().expect("a batch").watch = watch;
    let before = crate::gen_batch::sink_finds();
    let rows = sh.state.generation_rows();
    assert_eq!(crate::gen_batch::sink_finds(), before, "no search of the sinks by name");
    assert_eq!(rows.of("Op299").map(|g| g.word.as_str()), Some("50 %"));
    assert_eq!(rows.of("Op0").map(|g| g.word.as_str()), Some("busy"));
    assert!(rows.of("Contour1").is_none());
}
