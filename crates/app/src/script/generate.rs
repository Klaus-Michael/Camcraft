//! `cam.generate` and the MCP `generate` tool (#6127): our own verb over the GenerateOperation command; no outside source.

use super::api::{generate_targets, op_view, refusal_text};
use super::Env;

use crate::commands::{record_refusal, GenRead, GenerateOperation};
use crate::operation::OpStatus;

use serde_json::Value;

/// `cam.generate(...names)` - bring the job current. No names runs
/// every operation that is not Ok when reached in program order,
/// including operations made Stale by an earlier generation in this call;
/// named operations regenerate whatever their status, the way
/// the app's Generate button does. Each one rides its own
/// GenerateOperation command. #6127: a refusal does not stop the call -
/// every later operation is still tried, the generations stay real and
/// undoable, exactly as in the app, and the call then fails with one line
/// per refusal and the operations it generated (`outcome_text`). #6876:
/// each refusal is recorded on its operation, as one undo step.
pub(crate) fn v_generate(env: &mut Env, args: Vec<Value>) -> Result<Value, String> {
    let targets = generate_targets(env, &args)?;
    let mut done = Vec::with_capacity(targets.len());
    let mut names = Vec::with_capacity(targets.len());
    let mut refused = Vec::new();
    for (name, entity) in targets {
        if args.is_empty() && crate::operation::status_of(env.session.world(), &entity) == OpStatus::Ok {
            continue;
        }
        match GenerateOperation::new(env.session.world(), &name) {
            Ok(cmd) => {
                env.session.execute(cmd);
                done.push(op_view(env, &name, &entity, false));
                names.push(name);
            }
            Err(e) => {
                // #6876: the refusal goes on the operation, as in the app,
                // so its old cache reads Failed and never posts.
                let (world, history) = env.session.parts();
                record_refusal(world, history, &name, &e, GenRead::Now);
                refused.push(refusal_text(&name, &e));
            }
        }
    }
    match outcome_text(&refused, &names) {
        Some(text) => Err(text),
        None => Ok(Value::Array(done)),
    }
}

/// The error of a generate call that met a refusal, `None` when none was
/// refused: one `refusal_text` line per refused operation in program
/// order, then, when any was generated, `generated: A, B`. One refusal
/// with nothing generated is that refusal's text alone, as before #6127.
/// The MCP background lane answers the same text, so the two cannot differ.
pub(crate) fn outcome_text(refused: &[String], generated: &[String]) -> Option<String> {
    if refused.is_empty() {
        return None;
    }
    let mut lines = refused.to_vec();
    if !generated.is_empty() {
        lines.push(format!("generated: {}", generated.join(", ")));
    }
    Some(lines.join("\n"))
}
