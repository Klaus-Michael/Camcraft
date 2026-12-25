//! #5504 with #4480: the Issues tab and the Jobs tab read failed and
//! refused operations from the one operation state, so they agree in every
//! case: a failure, an input edit, an undo of the failure record, a deleted
//! operation, a foreground failure, a cancelled re-run after a failure and
//! a good run. A failure that no state records (a discarded result) stays
//! in Jobs until the operation generates again; the short log never hides
//! a failure, and its generated and cancelled items leave after their time.
//! Gate map: covers ui::egui_app::issues_card (jobs, rows) and
//! ui::gen_worker (ended, land).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::{CommandError, StagedGeneration};

use super::super::pane_fold::{make_stale, seeded};
use super::*;
use crate::egui_app::issues_card::jobs::{self, JobCounts, JobKind};
use crate::gen_worker::ended::{JobEnd, SHOW_SECS};

const WHY: &str = "Contour1: the test refuses it";

/// The generator refuses Contour1 on the worker (the result is sent
/// through a channel the test holds, so no frame races a real generator).
fn refuse_contour(h: &mut H) {
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    assert!(tx.send(Err(CommandError::Machining(WHY.into()))).is_ok());
    h.run_steps(3);
}

/// The operation that a fix of an Issues row names.
fn op_of(fix: &Fix) -> Option<String> {
    match fix {
        Fix::Regenerate(n) | Fix::ChooseTool(n) | Fix::Open(n) | Fix::Correct(n) => Some(n.clone()),
        Fix::ChooseMachine(_)
        | Fix::ChoosePost(_)
        | Fix::ChooseOffset(_)
        | Fix::ShowRefusal
        | Fix::ShowFixture(_)
        | Fix::ConfirmGap(_) | Fix::SeatFixture(_) | Fix::ConfirmHang(_) | Fix::ConfirmHeld(_) | Fix::ConfirmSeat(_)
        | Fix::ShowModel(_)
        | Fix::ShowImportFailure
        | Fix::ShowChecks
        | Fix::SetSeparation(_)
        | Fix::OpenSettings
        | Fix::Dismiss(_)
        | Fix::ShowStockSource(_)
        | Fix::ToolLibrary(_) => None,
        Fix::Reselect(n) => Some(n.clone()),
    }
}

/// Check that the two tabs agree, and return the Jobs tab's standing rows
/// (operation, end) for the case's own asserts.
fn agree(h: &H, case: &str) -> Vec<(String, JobEnd)> {
    let st = &h.state().state;
    let issues = rows::collect(st);
    let mut failed_in_issues: Vec<(String, String)> = issues
        .iter()
        .filter(|r| r.level == Level::Failed)
        .filter_map(|r| op_of(&r.fix).map(|n| (n, r.cause.clone())))
        .collect();
    failed_in_issues.sort();
    let job_rows = jobs::collect(st);
    let mut standing: Vec<(String, JobEnd, String)> = job_rows
        .iter()
        .filter_map(|r| match &r.kind {
            JobKind::Standing(s) if s.in_issues => Some((r.name.clone(), s.end, s.why.clone())),
            _ => None,
        })
        .collect();
    standing.sort_by(|a, b| a.0.cmp(&b.0));
    let names = |v: &[(String, String)]| v.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    assert_eq!(
        names(&failed_in_issues),
        standing.iter().map(|x| x.0.clone()).collect::<Vec<_>>(),
        "{case}: the same operations fail in Issues {issues:?} and in Jobs {job_rows:?}"
    );
    for ((_, cause), (name, end, why)) in failed_in_issues.iter().zip(&standing) {
        if *end == JobEnd::Failed {
            assert!(cause.contains(why.as_str()), "{case}: {name} has the same reason: Issues {cause:?}, Jobs {why:?}");
        }
    }
    let counts = Counts::from_rows(&issues);
    let jc = JobCounts::of(&job_rows);
    assert_eq!(counts.failed, jc.failed + jc.refused, "{case}: the counts agree: Issues {counts:?}, Jobs {jc:?}");
    standing.into_iter().map(|(n, e, _)| (n, e)).collect()
}

fn contour(end: JobEnd) -> Vec<(String, JobEnd)> {
    vec![("Contour1".to_owned(), end)]
}

fn none() -> Vec<(String, JobEnd)> {
    Vec::new()
}

#[test]
fn issues_and_jobs_agree_in_every_case() {
    // The seed: the post refuses Contour1.
    let mut h = seeded();
    assert_eq!(agree(&h, "seed"), contour(JobEnd::Refused));

    // A failure, then an input edit: both tabs drop the failure at once.
    refuse_contour(&mut h);
    assert_eq!(agree(&h, "failure"), contour(JobEnd::Failed));
    make_stale(&mut h);
    assert_eq!(agree(&h, "input edit"), none(), "stale is no failure");

    // An undo of the failure record: the seed's state again in both.
    let mut h = seeded();
    refuse_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(2);
    assert_eq!(agree(&h, "undo"), contour(JobEnd::Refused));
    h.state_mut().state.pending.push_back(CommandKind::Redo);
    h.run_steps(2);
    assert_eq!(agree(&h, "redo"), contour(JobEnd::Failed));

    // A deleted operation: no row in either tab, no dead name.
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(2);
    assert_eq!(agree(&h, "delete"), none());
    assert!(!jobs::collect(&h.state().state).iter().any(|r| r.name == "Contour1"), "no row with a dead name");

    // A foreground failure (not on the worker) shows in both.
    let mut h = seeded();
    h.state_mut().state.land_for_test("Contour1", Err(CommandError::Machining(WHY.into())), false);
    h.run_steps(2);
    assert_eq!(agree(&h, "foreground failure"), contour(JobEnd::Failed));

    // A good run clears it in both.
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(4);
    assert_eq!(agree(&h, "good run"), contour(JobEnd::Refused), "the seed's own state again");
}

/// A cancelled re-run after a failure: the failure stays in both tabs; the
/// cancel is a short log item that leaves after its time, and the failed
/// row never does. The tab label says it in words.
#[test]
fn a_cancelled_rerun_after_a_failure_keeps_the_failure_in_both_tabs() {
    let mut h = seeded();
    refuse_contour(&mut h);
    let (_tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    jobs::apply(&mut h.state_mut().state, jobs::JobAsk::CancelRunning);
    h.run_steps(2);
    assert_eq!(agree(&h, "cancelled re-run"), contour(JobEnd::Failed));
    let cancelled = |h: &H| {
        jobs::collect(&h.state().state).iter().any(|r| r.name == "Contour1" && matches!(r.kind, JobKind::Ended(JobEnd::Cancelled, _)))
    };
    assert!(cancelled(&h), "the cancel shows for a while");
    h.state_mut().state.gen_jobs.age_ended(SHOW_SECS + 1.0);
    h.run_steps(2);
    assert!(!cancelled(&h), "the cancel leaves after {SHOW_SECS} s");
    assert_eq!(agree(&h, "after the short log's time"), contour(JobEnd::Failed), "the failure has no timer");
    open_card(&mut h);
    assert!(h.query_by_label("Jobs 0 \u{b7} 1 failed").is_some(), "the tab label says it in words");
    h.get_by_label("Jobs 0 \u{b7} 1 failed").click();
    h.run_steps(3);
    let texts: Vec<String> = super::super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(
        texts.iter().any(|t| t.starts_with("Contour1 \u{b7} no new toolpath: ") && t.ends_with("- see Issues")),
        "the failed row sends to Issues: {texts:?}"
    );
}

/// A result discarded because the operation changed while it ran is
/// recorded by no state: the Jobs tab keeps it as failed, with its cause
/// and no Issues reference, until the operation generates again.
#[test]
fn an_unrecorded_failure_stays_until_the_operation_generates_again() {
    let mut h = seeded();
    let staged = StagedGeneration::new(&h.state().state.world, "Contour1").expect("the seed stages");
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    make_stale(&mut h);
    assert!(tx.send(staged.finish()).is_ok());
    h.run_steps(3);
    assert!(h.state().state.status.contains("discarded"), "{}", h.state().state.status);
    let lost = |h: &H| {
        jobs::collect(&h.state().state)
            .into_iter()
            .find(|r| matches!(&r.kind, JobKind::Standing(s) if !s.in_issues))
            .and_then(|r| match r.kind {
                JobKind::Standing(s) => Some((r.name, s)),
                _ => None,
            })
    };
    let (name, s) = lost(&h).expect("the discarded run stays in Jobs");
    assert_eq!((name.as_str(), s.end), ("Contour1", JobEnd::Failed));
    assert_eq!(jobs::standing_text(&name, &s), "Contour1 \u{b7} no new toolpath: the operation changed while it generated");
    assert_eq!(JobCounts::of(&jobs::collect(&h.state().state)).failed, 1);
    h.state_mut().state.gen_jobs.age_ended(SHOW_SECS * 10.0);
    assert!(lost(&h).is_some(), "no timer takes it");
    h.state_mut().state.pending.push_back(CommandKind::GenerateOperation("Contour1".into()));
    h.run_steps(4);
    assert!(lost(&h).is_none(), "a new run clears it");
}
