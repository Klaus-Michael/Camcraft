//! #3035: the stdio server (`camcraft-cli mcp`) runs a `generate` on a
//! worker thread. The session answers every other call (`get_job`,
//! `save_project`, ...) while the worker runs, and a client can drop the
//! generate with `notifications/cancelled`.
//!
//! Provenance: MCP specification revision 2025-06-18, "Cancellation"
//! (`notifications/cancelled` with `params.requestId`); the world-read /
//! pure-finish split is our own #2257 `StagedGeneration` seam, landed
//! with the same `still_current` law as the GUI's generation worker.
//!
//! The world stays on the session's thread. A worker gets only the staged
//! job, which reads no world. Its result lands through the History, as
//! the synchronous tool does, only if the operation and its cached path
//! are still what they were when the job was staged. A cancel sets the
//! worker's flag: the job stops at its next cancel point (a Z level of
//! the 3D Pocket ladder or the waterline rings, the start and end of its
//! rest simulation; `camcraft_motion::cancel`), and its result is dropped.
//! #6891: the worker, the cancel flag and the landing are the app's one
//! job service (`crate::jobs`), the same as the GUI's.

use std::collections::VecDeque;
use std::io::{BufRead, Read, Write};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{tool_err, tool_ok, Server, MAX_LINE_BYTES};
use crate::commands::{FinishedProgramRound, GenRead, StagedGeneration};
use crate::jobs::{self, GenRun, Landed, Outcome, Started};
use crate::model;
use crate::operation::OpStatus;
use crate::script::api;
use wire::{cancelled_request, tool_call_id, Call};

mod program;
mod wire;

// #7121: a running generate whose operation is gone ends at once.
mod deleted;

/// One message for the session's own thread.
pub(super) enum Event {
    /// One wire line, or the parse-error text of a line that is not one.
    Line(Result<String, String>),
    /// The input ended.
    Eof,
    /// Reading the input failed.
    Failed(std::io::Error),
    /// A worker finished the job of `ticket`.
    Done { ticket: u64, result: Box<Outcome> },
    /// #6837: a worker finished one round of `generate {"all": true}`, or its text when it panicked.
    ProgramDone { ticket: u64, round: Result<Box<FinishedProgramRound>, String> },
}

/// A test hook: each worker waits for one message before it runs.
pub(super) type Gate = Arc<Mutex<Receiver<()>>>;

/// The serve loop's state for background generation.
pub(super) struct Background {
    events: SyncSender<Event>,
    running: Option<Running>,
    program: Option<program::ProgramRun>,
    next_ticket: u64,
}

/// The one `generate` call the session waits on.
struct Running {
    id: Value,
    ticket: u64,
    current: String,
    /// #6891: the current operation's run: what it read (#6876) and the
    /// worker's cancel flag (#3035).
    job: GenRun,
    queue: VecDeque<String>,
    unnamed: bool,
    done: Vec<Value>,
    /// #6127: each refusal's text; a refusal does not stop the queue.
    refused: Vec<String>,
    cancelled: bool,
}

impl Server {
    fn generating(&self) -> bool {
        self.bg.as_ref().is_some_and(|b| b.running.as_ref().is_some_and(|r| !r.cancelled) || b.program.as_ref().is_some_and(|p| !p.cancelled))
    }

    fn on_event(&mut self, ev: Event) -> Option<String> {
        match ev {
            Event::Line(Ok(line)) => self.on_line(&line),
            Event::Line(Err(msg)) => Some(super::parse_error(&msg)),
            Event::Done { ticket, result } => self.on_done(ticket, *result).map(|v| v.to_string()),
            Event::ProgramDone { ticket, round } => self.on_program_done(ticket, round).map(|v| v.to_string()),
            Event::Eof | Event::Failed(_) => None,
        }
    }

    fn on_line(&mut self, line: &str) -> Option<String> {
        let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else {
            return self.handle_line(line);
        };
        if let Some(id) = cancelled_request(&msg) {
            self.cancel(&id);
            return None;
        }
        match wire::generate_call(&msg) {
            Some((id, Call::Names(names))) => return self.start(id, names).map(|v| v.to_string()),
            Some((id, Call::Program)) => return self.start_program(id).map(|v| v.to_string()),
            None => {}
        }
        // `open_project` and `new_document` (#6880) replace the world that the
        // worker's result lands in.
        for tool in ["open_project", "new_document"] {
            if let Some(id) = tool_call_id(&msg, tool)
                && let Some(name) = self.running_name()
            {
                let why = format!("{tool}: refused while generate runs ({name}) - wait for its worker to finish");
                return Some(answer(&id, tool_err(&why)).to_string());
            }
        }
        // #7121: this call can remove the operation of the running generate.
        let reply = self.handle_line(line);
        self.with_stopped(reply)
    }

    fn running_name(&self) -> Option<String> {
        let bg = self.bg.as_ref()?;
        bg.running.as_ref().map(|r| r.current.clone()).or_else(|| bg.program.as_ref().map(|p| p.current.clone()))
    }

    /// Keep a cancelled worker in the single-worker budget until it finishes.
    /// MCP: no answer goes out for a cancelled request.
    fn cancel(&mut self, id: &Value) {
        self.cancel_program(id);
        let Some(bg) = self.bg.as_mut() else { return };
        if let Some(run) = bg.running.as_mut().filter(|r| r.id == *id) {
            run.cancelled = true;
            run.job.cancel();
            run.queue.clear();
            tracing::info!(op = %run.current, "mcp: generate cancelled by the client; its result will be dropped");
        }
    }

    fn start(&mut self, id: Value, names: Vec<Value>) -> Option<Value> {
        if let Some(name) = self.running_name() {
            let why = format!("generate: another generate is running ({name}) - wait for its worker to finish");
            return Some(answer(&id, tool_err(&why)));
        }
        let queue = match api::generate_targets(&self.env, &names) {
            Ok(t) => t.into_iter().map(|(name, _)| name).collect(),
            Err(e) => return Some(answer(&id, tool_err(&format!("generate: {e}")))),
        };
        let unnamed = names.is_empty();
        self.advance(Running { id, ticket: 0, current: String::new(), job: GenRun::new("", GenRead::Now), queue, unnamed, done: Vec::new(), refused: Vec::new(), cancelled: false })
    }

    /// Stage the next operation and hand it to a worker; `None` while a
    /// worker runs. The answer when the queue is empty: #6127, a refused
    /// operation is noted and the queue goes on.
    fn advance(&mut self, mut run: Running) -> Option<Value> {
        loop {
            if run.cancelled {
                return None;
            }
            let Some(name) = run.queue.pop_front() else {
                let names: Vec<String> = run.done.iter().filter_map(|op| op["key"].as_str().map(str::to_owned)).collect();
                return Some(answer(&run.id, match api::outcome_text(&run.refused, &names) {
                    Some(text) => tool_err(&format!("generate: {text}")),
                    None => tool_ok(json!({ "generated": run.done })),
                }));
            };
            // Other calls can delete or re-create operations while a worker runs.
            // Retain names only and resolve the current entity at each use.
            let Some(entity) = model::find_by_name(self.env.session.world(), &name) else {
                continue;
            };
            if run.unnamed && crate::operation::status_of(self.env.session.world(), &entity) == OpStatus::Ok {
                continue;
            }
            run.current.clone_from(&name);
            let staged = match StagedGeneration::new(self.env.session.world(), &name) {
                Ok(s) => s,
                Err(e) => {
                    // A refusal at staging lands as each other refusal.
                    run.job = GenRun::new(name, GenRead::Now);
                    if let Err(reply) = self.land(&mut run, Err(e), false) {
                        return Some(reply);
                    }
                    continue;
                }
            };
            let Some(bg) = self.bg.as_mut() else {
                return Some(answer(&run.id, tool_err("generate: the session has no background lane")));
            };
            bg.next_ticket = bg.next_ticket.wrapping_add(1);
            let ticket = bg.next_ticket;
            let events = bg.events.clone();
            let deliver = move |outcome: Outcome| {
                // The session may have ended; nobody waits for the result then.
                let _ = events.send(Event::Done { ticket, result: Box::new(outcome) });
            };
            match jobs::start(staged, self.gate.clone().map(hold), deliver) {
                Started::Worker(job) => {
                    run.job = job;
                    run.ticket = ticket;
                    if let Some(bg) = self.bg.as_mut() {
                        bg.running = Some(run);
                    }
                    return None;
                }
                // No thread: the job ran here, as the synchronous tool does.
                Started::Here(job, outcome) => {
                    run.job = job;
                    if let Err(reply) = self.land(&mut run, *outcome, false) {
                        return Some(reply);
                    }
                }
            }
        }
    }

    fn on_done(&mut self, ticket: u64, result: Outcome) -> Option<Value> {
        let bg = self.bg.as_mut()?;
        if !bg.running.as_ref().is_some_and(|r| r.ticket == ticket) {
            tracing::info!("mcp: dropped the result of a cancelled generate");
            return None;
        }
        let mut run = bg.running.take()?;
        if run.cancelled {
            return None;
        }
        match self.land(&mut run, result, true) {
            Ok(()) => self.advance(run),
            Err(reply) => Some(reply),
        }
    }

    /// Land one finished generation through the app's job service (#6891):
    /// a write, or a refusal that is recorded and noted (#6127, #6876), or
    /// the answer that ends the call. A background result whose operation
    /// changed while it ran is discarded by name (#2257).
    fn land(&mut self, run: &mut Running, outcome: Outcome, background: bool) -> Result<(), Value> {
        let name = run.current.clone();
        let (world, history) = self.env.session.parts();
        match jobs::land(world, history, &run.job, outcome, background) {
            Landed::Written => {}
            // A cancelled call gets no answer (MCP); `advance` stops.
            Landed::Cancelled => return Ok(()),
            Landed::Discarded => {
                let why = format!("generate: {name} - discarded: the operation changed while it generated - generate it again");
                return Err(answer(&run.id, tool_err(&why)));
            }
            Landed::Refused { err, .. } => {
                run.refused.push(api::refusal_text(&name, &err));
                return Ok(());
            }
        }
        let Some(entity) = model::find_by_name(self.env.session.world(), &name) else {
            return Err(answer(&run.id, tool_err(&format!("generate: {name} - the operation no longer exists"))));
        };
        // #6374 S4: the notes are made with the row, from the same read of the world.
        let mut row = api::op_view(&self.env, &name, &entity, false);
        super::op_thread_notes::annotate_row(&self.env, &mut row);
        run.done.push(row);
        Ok(())
    }
}

fn answer(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// The test hook as the worker's first step: wait for one message.
fn hold(gate: Gate) -> jobs::BeforeRun {
    Box::new(move || {
        if let Ok(rx) = gate.lock() {
            let _ = rx.recv();
        }
    })
}

/// A `tools/call` of `generate` that a named-operations lane takes (the
/// live window's worker, #7031): a request with an id and no argument but
/// an optional non-empty `name` (#6837: or `all` false or null). Each other
/// form, `all: true` included, goes to the synchronous handler.
pub(super) fn generate_call(msg: &Value) -> Option<(Value, Vec<Value>)> {
    match wire::generate_call(msg)? {
        (id, Call::Names(names)) => Some((id, names)),
        (_, Call::Program) => None,
    }
}

/// The stdio loop with the background lane: a reader thread moves lines
/// in, workers move results in, and this thread owns the world and the
/// output. At the end of input a running generate still gets its answer.
pub(super) fn serve_with<R: BufRead + Send + 'static>(mut server: Server, input: R, mut output: impl Write) -> std::io::Result<()> {
    // One queued event plus the reader's current line bounds input memory.
    // Worker completion shares the queue and cannot grow it.
    let (tx, rx) = mpsc::sync_channel(1);
    server.bg = Some(Background { events: tx.clone(), running: None, program: None, next_ticket: 0 });
    // A generic blocking reader cannot be interrupted. Give it owned input so
    // an output error can return immediately. It exits on its next read/send
    // after the session drops the receiver, without retaining the session.
    std::thread::Builder::new().name("mcp-stdin".into()).spawn(move || read_lines(input, &tx))?;
    let mut ended = false;
    loop {
        if ended && !server.generating() {
            return Ok(());
        }
        // The session holds a sender itself, so the channel never closes here.
        let Ok(ev) = rx.recv() else { return Ok(()) };
        let reply = match ev {
            Event::Eof => {
                ended = true;
                None
            }
            Event::Failed(e) => return Err(e),
            other => server.on_event(other),
        };
        if let Some(reply) = reply {
            writeln!(output, "{reply}")?;
            output.flush()?;
        }
    }
}

/// One line at a time, capped at [`MAX_LINE_BYTES`]; a longer line or one
/// that is not UTF-8 goes over as its parse-error text.
fn read_lines(mut input: impl BufRead, tx: &SyncSender<Event>) {
    let mut buf = Vec::new();
    let cap = u64::try_from(MAX_LINE_BYTES).unwrap_or(u64::MAX).saturating_add(1);
    loop {
        buf.clear();
        let ev = match (&mut input).take(cap).read_until(b'\n', &mut buf) {
            Ok(0) => Event::Eof,
            Ok(_) if !buf.ends_with(b"\n") && buf.len() > MAX_LINE_BYTES => match super::skip_line(&mut input) {
                Ok(()) => Event::Line(Err(format!("line longer than {MAX_LINE_BYTES} bytes"))),
                Err(e) => Event::Failed(e),
            },
            Ok(_) => Event::Line(String::from_utf8(std::mem::take(&mut buf)).map_err(|e| format!("the line is not UTF-8: {}", e.utf8_error()))),
            Err(e) => Event::Failed(e),
        };
        let last = matches!(ev, Event::Eof | Event::Failed(_));
        if tx.send(ev).is_err() || last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #3035: a cancel sets the running worker's flag, the one that its
    /// job reads at each cancel point. Another id leaves it clear.
    #[test]
    fn a_cancel_sets_the_running_workers_flag() {
        let (events, _rx) = mpsc::sync_channel(1);
        let job = GenRun::new("First", GenRead::Now);
        let stop = job.cancel_flag();
        let run = Running {
            id: json!(10),
            ticket: 1,
            current: "First".into(),
            job,
            queue: VecDeque::new(),
            unnamed: false,
            done: Vec::new(),
            refused: Vec::new(),
            cancelled: false,
        };
        let mut server = Server::new();
        server.bg = Some(Background { events, running: Some(run), program: None, next_ticket: 1 });
        server.cancel(&json!(11));
        assert!(!stop.load(std::sync::atomic::Ordering::Relaxed), "another request's cancel");
        server.cancel(&json!(10));
        assert!(stop.load(std::sync::atomic::Ordering::Relaxed), "the running request's cancel");
    }
}
