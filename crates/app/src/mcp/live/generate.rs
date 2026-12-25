//! #7031: a live `generate` call (`camcraft-cli --ui ... call generate`, or
//! an agent's call into the window) that the window runs on its own
//! background generation worker, with its progress overlay and its Cancel,
//! instead of on the UI thread. This type keeps the wire side of the call:
//! which operations it names, what landed and what was refused, and the
//! one answer at the end. The window stages and lands each operation
//! through its worker, so a result lands only while its operation is
//! unchanged (#2257), and a cancelled run lands nothing.
//!
//! The answer is the one that the synchronous tool and the stdio
//! background lane (#3035) give: the same targets (`generate_targets`), the
//! same skip of Ok operations in a call with no name, the same rows
//! (`op_view`) and the same refusal text (`outcome_text`, #6127).
//!
//! Provenance: our own code over this crate's MCP handler and the #2257
//! `StagedGeneration` seam (JSON-RPC 2.0 framed as the public MCP
//! specification, 2025-06-18); no HSMWorks material.

use std::collections::VecDeque;
use std::path::Path;

use flecs_ecs::prelude::World;
use serde_json::{json, Value};

use super::{live_env, refuse_before_dispatch, LiveAnswer, LiveOptions};
use crate::commands::{CommandError, History};
use crate::mcp::background::generate_call;
use crate::mcp::{tool_err, tool_ok};
use crate::model;
use crate::operation::OpStatus;
use crate::script::api;

/// What [`start_live_generate`] made of one wire line.
#[derive(Debug)]
pub enum LiveStart {
    /// Not a `generate` call that a worker takes: answer the line with
    /// [`super::answer_live_with`].
    Other,
    /// The call is answered now, without a worker (a refusal).
    Answered(LiveAnswer),
    /// The call waits for the window's worker.
    Started(LiveGenerate),
}

/// One live `generate` call while the window's worker runs it.
#[derive(Debug)]
pub struct LiveGenerate {
    id: Value,
    queue: VecDeque<String>,
    /// A call with no name skips the operations that are Ok when reached.
    unnamed: bool,
    done: Vec<Value>,
    refused: Vec<String>,
}

/// Take `line` as a background generate call when it is one: a
/// `tools/call` of `generate` with an id and no argument but an optional
/// name. Each other line is [`LiveStart::Other`].
pub fn start_live_generate(
    world: &World,
    history: &mut History,
    doc_path: Option<&Path>,
    line: &str,
    options: &LiveOptions,
) -> LiveStart {
    let Ok(msg) = serde_json::from_str::<Value>(line.trim()) else {
        return LiveStart::Other;
    };
    let Some((id, names)) = generate_call(&msg) else {
        return LiveStart::Other;
    };
    let args = msg.get("params").and_then(|p| p.get("arguments")).cloned().unwrap_or_else(|| json!({}));
    let args = if args.is_null() { json!({}) } else { args };
    if let Some(refused) = refuse_before_dispatch(&msg, "generate", &args, options) {
        return LiveStart::Answered(refused);
    }
    let env = live_env(world, std::mem::take(history), doc_path, options);
    let targets = api::generate_targets(&env, &names);
    *history = env.session.into_parts().1;
    match targets {
        Ok(t) => LiveStart::Started(LiveGenerate {
            id,
            queue: t.into_iter().map(|(name, _)| name).collect(),
            unnamed: names.is_empty(),
            done: Vec::new(),
            refused: Vec::new(),
        }),
        Err(e) => LiveStart::Answered(LiveAnswer {
            reply: Some(answer(&id, tool_err(&format!("generate: {e}")))),
            tool: Some("generate".to_owned()),
            doc_stamp: None,
        }),
    }
}

impl LiveGenerate {
    /// The next operation to generate, or `None` when the call is done.
    /// An operation deleted since the call came is passed over; so is an
    /// Ok one in a call with no name.
    pub fn next(&mut self, world: &World) -> Option<String> {
        while let Some(name) = self.queue.pop_front() {
            let Some(entity) = model::find_by_name(world, &name) else { continue };
            if self.unnamed && crate::operation::status_of(world, &entity) == OpStatus::Ok {
                continue;
            }
            return Some(name);
        }
        None
    }

    /// `name` landed through the History: its row goes in the answer.
    /// `Err` is the final answer when the operation is gone.
    pub fn landed(&mut self, world: &World, history: &mut History, name: &str) -> Result<(), String> {
        let Some(entity) = model::find_by_name(world, name) else {
            return Err(self.ends_with(&format!("{name} - the operation no longer exists")));
        };
        let env = live_env(world, std::mem::take(history), None, &LiveOptions::default());
        self.done.push(api::op_view(&env, name, &entity, false));
        *history = env.session.into_parts().1;
        Ok(())
    }

    /// The text of a refusal of `name`, as the answer gives it.
    #[must_use]
    pub fn refusal_text(name: &str, err: &CommandError) -> String {
        api::refusal_text(name, err)
    }

    /// `name` was refused (#6127: the queue goes on); `text` is its
    /// [`Self::refusal_text`].
    pub fn refused(&mut self, text: String) {
        self.refused.push(text);
    }

    /// The answer when the queue is done.
    #[must_use]
    pub fn finish(&self) -> String {
        let names = self.generated();
        answer(&self.id, match api::outcome_text(&self.refused, &names) {
            Some(text) => tool_err(&format!("generate: {text}")),
            None => tool_ok(json!({ "generated": self.done })),
        })
    }

    /// The answer when the result of `name` was discarded: its operation
    /// changed while it generated.
    #[must_use]
    pub fn discarded(&self, name: &str) -> String {
        self.ends_with(&format!("{name} - discarded: the operation changed while it generated - generate it again"))
    }

    /// The answer when the run of `name` stopped with no result: a Cancel
    /// in the window, or a new document. Nothing of `name` landed.
    #[must_use]
    pub fn cancelled(&self, name: &str) -> String {
        self.ends_with(&format!(
            "{name} - cancelled in the window before it finished; no new toolpath was written and its old toolpath stays"
        ))
    }

    /// The answer when the window's document was replaced while the call
    /// waited: nothing more of the call runs.
    #[must_use]
    pub fn replaced(&self) -> String {
        self.ends_with("cancelled: the window's document was replaced (New or Open) before the call finished; nothing more was generated")
    }

    /// The operation that the call hands to the worker next, if any.
    #[must_use]
    pub fn peek(&self) -> Option<&str> {
        self.queue.front().map(String::as_str)
    }

    /// The answer when the worker of `name` ended with no result.
    #[must_use]
    pub fn failed(&self, name: &str, why: &str) -> String {
        self.ends_with(&format!("{name} - {why}"))
    }

    /// An answer that names the operations that landed before the end, as
    /// a refusal does (`outcome_text`): they stay, each its own undo step.
    fn ends_with(&self, line: &str) -> String {
        let mut lines = self.refused.clone();
        lines.push(line.to_owned());
        let names = self.generated();
        if !names.is_empty() {
            lines.push(format!("generated: {}", names.join(", ")));
        }
        answer(&self.id, tool_err(&format!("generate: {}", lines.join("\n"))))
    }

    fn generated(&self) -> Vec<String> {
        self.done.iter().filter_map(|op| op["key"].as_str().map(str::to_owned)).collect()
    }

    /// The answer of a second call while this one runs.
    #[must_use]
    pub fn busy_answer(&self, running: &str) -> String {
        answer(&self.id, tool_err(&format!("generate: another generate is running ({running}) - wait for its worker to finish")))
    }
}

fn answer(id: &Value, result: Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}
