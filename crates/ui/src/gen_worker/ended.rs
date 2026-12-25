//! #5504: how each background generation of this session ended, for the
//! Jobs tab of the Issues card. Two kinds of end, kept apart:
//! - A short log: a job that generated or was cancelled shows its end for
//!   a few seconds. Only these ends are capped, so the log never pushes a
//!   failure out.
//! - Failures that no operation state records: the worker stopped, could
//!   not start, or the result was discarded because the operation changed
//!   while it ran. They stay until the operation generates again or is
//!   deleted, never by a timer or a cap (Prime Directive: refusals stay
//!   visible).
//!
//! A recorded failure (#4480, `Word::Failed`) and a refused path
//! (`Word::PostRefused`, `Word::Blocked`) are not kept here at all: the
//! Jobs tab reads them from the one operation state (#5488), as the Issues
//! tab does, so the two tabs never disagree.
//! Ephemeral UI state: never a command, never in the project file.
//! Provenance: our own code; no HSMWorks material.

use std::collections::VecDeque;

use camcraft_app::clock::Instant;

use super::GenJobs;
use crate::operation_state::{OperationState, Word};

/// How long a generated or cancelled job keeps its row, in seconds.
pub const SHOW_SECS: f64 = 8.0;
/// The most short log items that are kept (failures are never capped).
const KEEP: usize = 6;

/// How one job ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobEnd {
    /// The path landed, and the post accepts it.
    Generated,
    /// The path landed, and the post refuses it (or the tool law blocks it).
    Refused,
    /// The generator refused, the worker stopped, or the result was dropped
    /// because the operation changed while it ran: no new path.
    Failed,
    /// The user cancelled it: no new path, the old one stays.
    Cancelled,
}

impl JobEnd {
    /// The end as a word, never as a colour alone.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            JobEnd::Generated => "generated",
            JobEnd::Refused => "refused",
            JobEnd::Failed => "failed",
            JobEnd::Cancelled => "cancelled",
        }
    }

    /// A failure: it stands until its cause goes, never by a timer.
    #[must_use]
    pub fn stays(self) -> bool {
        matches!(self, JobEnd::Refused | JobEnd::Failed)
    }
}

/// One item of the short log.
#[derive(Clone, Debug)]
pub struct EndedJob {
    /// The operation's name.
    pub name: String,
    pub end: JobEnd,
    pub at: Instant,
}

impl EndedJob {
    /// Whether the Jobs tab shows it now.
    #[must_use]
    pub fn shown(&self) -> bool {
        self.end.stays() || self.at.elapsed().as_secs_f64() < SHOW_SECS
    }
}

/// A failure that no operation state records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LostJob {
    /// The operation's name.
    pub name: String,
    /// Why no path landed.
    pub why: String,
}

/// The ends of this session: the short log (the newest last) and the
/// unrecorded failures.
#[derive(Default)]
pub struct Ended {
    log: VecDeque<EndedJob>,
    lost: Vec<LostJob>,
    /// Bumped by each new end, so the deleted-operation sweep also runs
    /// when an end lands after its operation went (a late worker end).
    rev: u64,
}

impl Ended {
    /// Log how the job of `name` ended. It replaces an older end of the
    /// same operation; over the limit, the oldest log item goes. A failure
    /// passed here is kept as an unrecorded failure, never in the log.
    pub(crate) fn push(&mut self, name: &str, end: JobEnd) {
        if end.stays() {
            self.fail(name, end.word());
            return;
        }
        self.log.retain(|j| j.name != name);
        self.log.push_back(EndedJob { name: name.to_owned(), end, at: Instant::now() });
        self.rev = self.rev.wrapping_add(1);
        while self.log.len() > KEEP {
            self.log.pop_front();
        }
    }

    /// Keep a failure of `name` that no operation state records. It stays
    /// until the operation generates again (`forget`) or is deleted.
    pub(crate) fn fail(&mut self, name: &str, why: &str) {
        self.log.retain(|j| j.name != name);
        self.lost.retain(|j| j.name != name);
        self.lost.push(LostJob { name: name.to_owned(), why: why.to_owned() });
        self.rev = self.rev.wrapping_add(1);
    }

    /// A new generation of `name` starts: its old ends leave.
    pub(crate) fn forget(&mut self, name: &str) {
        self.log.retain(|j| j.name != name);
        self.lost.retain(|j| j.name != name);
    }

    /// Keep only the ends of the operations that `live` names: a deleted
    /// operation's ends go with it, so no entry outlives its operation.
    pub(crate) fn retain(&mut self, live: impl Fn(&str) -> bool) {
        self.log.retain(|j| live(&j.name));
        self.lost.retain(|j| live(&j.name));
    }

    /// The ledger's revision: it changes each time an end is added.
    #[must_use]
    pub(crate) fn rev(&self) -> u64 {
        self.rev
    }

    /// No end is kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.log.is_empty() && self.lost.is_empty()
    }

    /// The log items the Jobs tab shows now, the newest first.
    #[must_use]
    pub fn shown(&self) -> Vec<EndedJob> {
        self.log.iter().rev().filter(|j| j.shown()).cloned().collect()
    }

    /// The unrecorded failures, the oldest first.
    #[must_use]
    pub fn lost(&self) -> &[LostJob] {
        &self.lost
    }

    /// For tests: let `secs` seconds pass for every log item.
    #[cfg(test)]
    pub(crate) fn age(&mut self, secs: f64) {
        let by = std::time::Duration::from_secs_f64(secs);
        for j in &mut self.log {
            j.at = j.at.checked_sub(by).unwrap_or(j.at);
        }
    }
}

impl GenJobs {
    /// #5504: the operations that wait, in queue order.
    #[must_use]
    pub fn queued(&self) -> Vec<String> {
        self.queue.iter().cloned().collect()
    }

    /// #5504: take operation `name` out of the queue before it starts.
    /// Returns whether it waited there.
    pub(crate) fn unqueue(&mut self, name: &str) -> bool {
        let before = self.queue.len();
        self.queue.retain(|n| n != name);
        before != self.queue.len()
    }

    /// #5504: cancel only the running job: its cancel flag is set (the
    /// #4444 cancel), its result has no listener, and the queue goes on at
    /// the next poll. Returns the operation that was running.
    pub(crate) fn cancel_running(&mut self) -> Option<String> {
        let r = self.running.take()?;
        self.rx = None;
        self.done += 1;
        r.job.cancel();
        self.ended.push(&r.name, JobEnd::Cancelled);
        Some(r.name)
    }

    /// #5504: the document is replaced: the running job and the queue are
    /// dropped (`abandon`), and every end of the old document goes.
    pub(crate) fn replace_document(&mut self) {
        let _ = self.abandon();
        // #7031: a waiting live generate call ends too.
        self.live.document_replaced();
        self.ended = Ended::default();
    }

    /// #5504: the short log items shown now, the newest first.
    #[must_use]
    pub fn ended(&self) -> Vec<EndedJob> {
        self.ended.shown()
    }

    /// #5504: the failures that no operation state records.
    #[must_use]
    pub fn lost(&self) -> &[LostJob] {
        self.ended.lost()
    }

    /// For tests: queue `name` behind the running job, without staging it.
    #[cfg(test)]
    pub(crate) fn queue_with(&mut self, name: &str) {
        self.queue.push_back(name.to_owned());
    }

    /// For tests: let `secs` seconds pass for the short log.
    #[cfg(test)]
    pub(crate) fn age_ended(&mut self, secs: f64) {
        self.ended.age(secs);
    }
}

/// #5504: the short log item of a landed job, by the operation's one state
/// (#5488). `None` when the state itself stands as a failure (a path that
/// the post refuses, or that the tool law blocks): the Jobs tab reads that
/// row from the state, as the Issues tab does.
pub(super) fn job_end(os: Option<&OperationState>) -> Option<JobEnd> {
    match os.map(|o| o.word) {
        Some(Word::Blocked | Word::PostRefused | Word::Failed) => None,
        _ => Some(JobEnd::Generated),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_number_of_ends_evicts_a_failure() {
        let mut e = Ended::default();
        for i in 0..=KEEP {
            e.fail(&format!("Bad{i}"), "the worker stopped without a result");
        }
        for i in 0..=KEEP {
            e.push(&format!("Op{i}"), JobEnd::Generated);
            e.push(&format!("Gone{i}"), JobEnd::Cancelled);
        }
        assert_eq!(e.lost().len(), KEEP + 1, "every failure stays: {:?}", e.lost());
        assert!(e.shown().len() <= KEEP, "only the short log is capped");
        e.forget("Bad0");
        assert!(!e.lost().iter().any(|j| j.name == "Bad0"), "a new run of the operation clears it");
        assert_eq!(e.lost().len(), KEEP);
    }

    #[test]
    fn retain_drops_the_ends_of_operations_that_are_gone() {
        let mut e = Ended::default();
        e.fail("Gone", "the worker stopped without a result");
        e.push("Gone", JobEnd::Cancelled);
        e.fail("Kept", "the worker could not start");
        e.retain(|n| n == "Kept");
        assert_eq!(e.lost(), [LostJob { name: "Kept".into(), why: "the worker could not start".into() }]);
        assert!(e.shown().is_empty());
        e.retain(|_| false);
        assert!(e.is_empty(), "nothing is kept for operations that are gone");
    }

    #[test]
    fn a_failure_passed_to_the_log_is_kept_as_a_failure() {
        let mut e = Ended::default();
        e.push("Bad", JobEnd::Failed);
        assert!(e.shown().is_empty(), "never a log item");
        assert_eq!(e.lost(), [LostJob { name: "Bad".into(), why: "failed".into() }]);
    }

    #[test]
    fn log_items_leave_after_their_time_and_failures_stay() {
        let mut e = Ended::default();
        e.push("Done", JobEnd::Generated);
        e.push("Stopped", JobEnd::Cancelled);
        e.fail("Bad", "the operation changed while it generated");
        assert_eq!(e.shown().len(), 2);
        e.age(SHOW_SECS + 1.0);
        assert!(e.shown().is_empty(), "generated and cancelled leave after {SHOW_SECS} s");
        assert_eq!(e.lost().len(), 1, "the failure has no timer");
    }

    #[test]
    fn a_landed_job_is_a_log_item_only_when_its_state_stands_clean() {
        assert_eq!(job_end(None), Some(JobEnd::Generated));
        let state = |word| OperationState { word, blocked: None, misfit: false, failure: None, failure_field: None, moves: 1, warnings: 0, refusing: 0, review: 0, notes: 0, skipped: 0, lost: Vec::new() };
        for word in [Word::UpToDate, Word::Review, Word::Incomplete] {
            assert_eq!(job_end(Some(&state(word))), Some(JobEnd::Generated), "{word:?}");
        }
        for word in [Word::PostRefused, Word::Blocked, Word::Failed] {
            assert_eq!(job_end(Some(&state(word))), None, "{word:?} stands from the state");
        }
    }
}
