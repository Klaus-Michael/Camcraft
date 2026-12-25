//! #7121: a `generate` whose operation leaves the document while its
//! worker runs ends at once. The session answers the waiting call with a
//! refusal by name and sets the worker's cancel flag, so the worker stops
//! at its next cancel point. Before, the call waited for a result that
//! could not land, and the client had no way to stop the worker.
//!
//! Provenance: our own design over the #3035 background lane and the
//! #6891 job service; no HSMWorks material.
//!
//! The stopped worker keeps the lane's one worker slot until it ends, as
//! a cancelled one does: a client cannot start workers without a limit.

use serde_json::Value;

use super::{answer, tool_err, Server};
use crate::model;
use crate::script::api;

impl Server {
    /// `reply` of the call that the session handled, then, on its own line,
    /// the answer of a running `generate` that this call stopped.
    pub(super) fn with_stopped(&mut self, reply: Option<String>) -> Option<String> {
        let Some(stopped) = self.stop_orphan() else {
            return reply;
        };
        Some(match reply {
            Some(reply) => format!("{reply}\n{stopped}"),
            None => stopped.to_string(),
        })
    }

    /// Stop the running generate when no operation has its name now (a
    /// delete, an undone add, a rename). The answer ends the waiting call:
    /// it names the operation, each refusal before it, the queued
    /// operations that the call leaves, and what it generated.
    fn stop_orphan(&mut self) -> Option<Value> {
        let run = self.bg.as_mut()?.running.as_mut().filter(|r| !r.cancelled)?;
        if model::find_by_name(self.env.session.world(), &run.current).is_some() {
            return None;
        }
        run.cancelled = true;
        run.job.cancel();
        tracing::info!(op = %run.current, "mcp: the operation of the running generate is gone; its worker stops");
        run.refused.push(format!("{} - stopped: the operation was deleted or renamed while it generated", run.current));
        if !run.queue.is_empty() {
            let left: Vec<String> = run.queue.drain(..).collect();
            run.refused.push(format!("not generated: {}", left.join(", ")));
        }
        let names: Vec<String> = run.done.iter().filter_map(|op| op["key"].as_str().map(str::to_owned)).collect();
        let text = api::outcome_text(&run.refused, &names).unwrap_or_default();
        Some(answer(&run.id, tool_err(&format!("generate: {text}"))))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::mpsc;

    use serde_json::json;

    use super::super::{Background, Running};
    use super::*;
    use crate::commands::GenRead;
    use crate::jobs::GenRun;

    fn running(server: &mut Server, current: &str) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        let (events, _rx) = mpsc::sync_channel(1);
        let job = GenRun::new(current, GenRead::Now);
        let stop = job.cancel_flag();
        let run = Running {
            id: json!(10),
            ticket: 1,
            current: current.into(),
            job,
            queue: VecDeque::from(["Second".to_owned()]),
            unnamed: false,
            done: Vec::new(),
            refused: Vec::new(),
            cancelled: false,
        };
        server.bg = Some(Background { events, running: Some(run), program: None, next_ticket: 1 });
        stop
    }

    /// The worker's flag is the one that its job reads at each cancel
    /// point. A run whose operation is gone sets it, one time.
    #[test]
    fn a_run_whose_operation_is_gone_sets_the_workers_flag() {
        let mut server = Server::new();
        let stop = running(&mut server, "Gone");
        let reply = server.with_stopped(Some("{}".into())).expect("two lines");
        assert!(stop.load(std::sync::atomic::Ordering::Relaxed), "the worker is told to stop");
        let (first, second) = reply.split_once('\n').expect("the call's answer, then the stopped call's");
        assert_eq!(first, "{}");
        let second: Value = serde_json::from_str(second).expect("JSON");
        assert_eq!(second["id"], json!(10));
        assert_eq!(second["result"]["isError"], json!(true));
        assert_eq!(
            second["result"]["content"][0]["text"],
            json!("generate: Gone - stopped: the operation was deleted or renamed while it generated\nnot generated: Second")
        );
        assert_eq!(server.with_stopped(None), None, "one answer for the stopped call");
        assert_eq!(server.running_name().as_deref(), Some("Gone"), "the worker keeps its slot until it ends");
    }
}
