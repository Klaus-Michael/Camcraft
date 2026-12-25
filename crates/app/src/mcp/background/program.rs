//! #6837: `generate {"all": true}` on the stdio server's worker lane - the app's ProgramBatch (#6827), one round per worker, landed as one RegenerateProgram; our own lane, with the staged-round law of the ribbon's batch (crates/ui gen_batch).
//!
//! The world stays on the session's thread. A worker gets one staged
//! round, which reads no world. Nothing reaches the History before the
//! last round lands: a cancel, a panic, a changed round or a document that
//! changed between rounds (a new or removed undo entry, an undo, an
//! opened project) drops the whole batch, and the document is as it was.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::{answer, Event, Gate};
use crate::commands::{FinishedProgramRound, ProgramBatch, ProgramRound};
use crate::mcp::tools::generate::program_outcome;
use crate::mcp::{tool_err, tool_ok, Server};

/// The one `generate {"all": true}` call the session waits on.
pub(super) struct ProgramRun {
    id: Value,
    ticket: u64,
    /// The operation of the round a worker runs.
    pub(super) current: String,
    batch: ProgramBatch,
    /// The History when the call started: its identity and its entries.
    snapshot: (u64, Vec<u64>),
    pub(super) cancelled: bool,
    stop: Arc<AtomicBool>,
}

impl Server {
    fn history_snapshot(&self) -> (u64, Vec<u64>) {
        (self.env.session.history().identity(), self.env.session.history().done_entry_ids())
    }

    pub(super) fn start_program(&mut self, id: Value) -> Option<Value> {
        if let Some(name) = self.running_name() {
            let why = format!("generate: another generate is running ({name}) - wait for its worker to finish");
            return Some(answer(&id, tool_err(&why)));
        }
        let batch = ProgramBatch::new(self.env.session.world());
        let snapshot = self.history_snapshot();
        let stop = Arc::new(AtomicBool::new(false));
        self.advance_program(ProgramRun { id, ticket: 0, current: String::new(), batch, snapshot, cancelled: false, stop })
    }

    /// Stage the next round and hand it to a worker; `None` while a worker
    /// runs. With no round left, the batch lands as one undo step.
    fn advance_program(&mut self, mut run: ProgramRun) -> Option<Value> {
        loop {
            let Some(round) = run.batch.next_round(self.env.session.world()) else {
                let reply = match program_outcome(&mut self.env, run.batch.finish()) {
                    Ok(value) => tool_ok(value),
                    Err(text) => tool_err(&format!("generate: {text}")),
                };
                return Some(answer(&run.id, reply));
            };
            run.current = round.name().to_owned();
            let Some(bg) = self.bg.as_mut() else {
                return Some(answer(&run.id, tool_err("generate: the session has no background lane")));
            };
            bg.next_ticket = bg.next_ticket.wrapping_add(1);
            let ticket = bg.next_ticket;
            match spawn(round, ticket, Arc::clone(&run.stop), bg.events.clone(), self.gate.clone()) {
                Ok(()) => {
                    run.ticket = ticket;
                    bg.program = Some(run);
                    return None;
                }
                // No thread: run the round here, as the synchronous tool does.
                Err(Some(round)) => run.batch.land(self.env.session.world(), round.finish()),
                Err(None) => {
                    let why = format!("generate: {} - the worker could not start; nothing was written", run.current);
                    return Some(answer(&run.id, tool_err(&why)));
                }
            }
        }
    }

    /// Land one finished round in the batch (not in the History), or
    /// discard the whole batch when the document changed meanwhile.
    pub(super) fn on_program_done(&mut self, ticket: u64, round: Result<Box<FinishedProgramRound>, String>) -> Option<Value> {
        let bg = self.bg.as_mut()?;
        if !bg.program.as_ref().is_some_and(|r| r.ticket == ticket) {
            tracing::info!("mcp: dropped a round of a cancelled regenerate all");
            return None;
        }
        let mut run = bg.program.take()?;
        if run.cancelled {
            return None;
        }
        let round = match round {
            Ok(round) => *round,
            Err(why) => return Some(answer(&run.id, tool_err(&format!("generate: {why} - nothing was written")))),
        };
        if self.history_snapshot() != run.snapshot || !run.batch.still_current(self.env.session.world(), &round) {
            let why = "generate: regenerate all discarded: the document changed while it ran - nothing was written; run it again";
            return Some(answer(&run.id, tool_err(why)));
        }
        run.batch.land(self.env.session.world(), round);
        self.advance_program(run)
    }

    /// A cancel keeps the run in the single-worker budget until its worker
    /// finishes; nothing of the batch lands. MCP: no answer for it.
    pub(super) fn cancel_program(&mut self, id: &Value) {
        let Some(run) = self.bg.as_mut().and_then(|b| b.program.as_mut()).filter(|r| r.id == *id) else {
            return;
        };
        run.cancelled = true;
        run.stop.store(true, Ordering::Relaxed);
        tracing::info!(op = %run.current, "mcp: regenerate all cancelled by the client; nothing is written");
    }
}

/// Run `round` on a worker thread; hand it back if no thread starts.
fn spawn(round: ProgramRound, ticket: u64, stop: Arc<AtomicBool>, events: SyncSender<Event>, gate: Option<Gate>) -> Result<(), Option<Box<ProgramRound>>> {
    let slot = Arc::new(Mutex::new(Some(round)));
    let worker_slot = Arc::clone(&slot);
    let started = std::thread::Builder::new().name("mcp-regenerate".into()).spawn(move || {
        let Some(round) = worker_slot.lock().ok().and_then(|mut s| s.take()) else { return };
        if let Some(gate) = gate
            && let Ok(rx) = gate.lock()
        {
            let _ = rx.recv();
        }
        let name = round.name().to_owned();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| round.finish_cancellable(stop)))
            .map(Box::new)
            .map_err(|_| format!("{name}: internal error - the generator stopped unexpectedly (a bug; please report it)"));
        // The session may have ended; nobody waits for the result then.
        let _ = events.send(Event::ProgramDone { ticket, round: result });
    });
    match started {
        Ok(_) => Ok(()),
        Err(e) => {
            tracing::warn!("mcp: no regenerate worker ({e}); generating on the session thread");
            Err(slot.lock().ok().and_then(|mut s| s.take()).map(Box::new))
        }
    }
}
