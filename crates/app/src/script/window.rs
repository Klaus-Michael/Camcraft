//! `camcraft-cli --ui script` (#3850): a job script whose verbs run on a
//! running window. The script stays in this process; each `cam` verb
//! that reads or changes the document goes over the window's link as
//! the MCP tool that is its twin (`cam.save` is `save_project`, ...), so
//! the window answers it on its own History and behind its own live
//! gate, exactly like a `--ui call`. There is no second command set. A
//! verb with no twin is refused by name; `cam.log` and `cam.result`
//! stay local (they touch only the run's console and parked value).
//!
//! Provenance: our own mapping of our own script verbs onto our own MCP
//! tools (docs/decisions/3850-cli-ui-script.md). Clean-room, public
//! sources only.

use std::cell::RefCell;
use std::rc::Rc;

use boa_engine::Source;
use serde_json::{json, Map, Value};

use super::{arg_str, boot, engine_text, only_keys, outcome, Env, ScriptOutcome, Verb};
use crate::mcp::link_client::Session;

/// Run one job script with its verbs on the window of `session`.
#[must_use]
pub fn run_on_window(source: &str, session: Session) -> ScriptOutcome {
    let mut fresh = Env::fresh();
    fresh.window = Some(session);
    // The lifetime law of `super::run`: env is declared before the
    // context, so the raw pointer the host closure carries outlives it.
    let env = Rc::new(RefCell::new(fresh));
    let mut ctx = match boot(Rc::as_ptr(&env)) {
        Ok(ctx) => ctx,
        Err(e) => return outcome(&env, Value::Null, Err(e)),
    };
    match ctx.eval(Source::from_bytes(source.as_bytes())) {
        Ok(v) => {
            let out = v.to_json(&mut ctx).ok().flatten().unwrap_or(Value::Null);
            outcome(&env, out, Ok(()))
        }
        Err(e) => outcome(&env, Value::Null, Err(engine_text(&e))),
    }
}

/// One verb: on the window when the run has one, else the verb itself.
pub(crate) fn verb(env: &mut Env, verb: &Verb, args: Vec<Value>) -> Result<Value, String> {
    if matches!(verb.name, "log" | "result") {
        return (verb.f)(env, args);
    }
    let Some(session) = env.window.as_mut() else {
        return (verb.f)(env, args);
    };
    let calls = translate(verb.name, &args)?;
    let mut answers = Vec::with_capacity(calls.len());
    for (tool, tool_args) in calls {
        match remote(session, &tool, &tool_args) {
            Ok(answer) => answers.push(answer),
            Err((why, findings)) => {
                env.refused = findings;
                return Err(why);
            }
        }
    }
    Ok(join(verb.name, answers))
}

/// One tool call on the window: its answer, or its refusal text and the
/// findings that came with it (#5859).
fn remote(session: &mut Session, tool: &str, args: &Value) -> Result<Value, (String, Vec<Value>)> {
    let result = session.call(tool, args).map_err(|e| (e.to_string(), Vec::new()))?;
    let text = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    if result["isError"] == Value::Bool(true) {
        let findings = result["structuredContent"]["findings"].as_array().cloned().unwrap_or_default();
        return Err((text, findings));
    }
    Ok(result.get("structuredContent").cloned().unwrap_or(Value::String(text)))
}

/// The answers of a verb's tool calls as the verb's one answer.
fn join(name: &str, answers: Vec<Value>) -> Value {
    if name == "generate" {
        let ops: Vec<Value> = answers
            .into_iter()
            .flat_map(|a| a.get("generated").and_then(Value::as_array).cloned().unwrap_or_default())
            .collect();
        return Value::Array(ops);
    }
    answers.into_iter().next_back().unwrap_or(Value::Null)
}

/// A verb and its arguments as the window's tool calls, or a refusal.
pub(crate) fn translate(name: &str, args: &[Value]) -> Result<Vec<(String, Value)>, String> {
    let one = |tool: &str, a: Value| Ok(vec![(tool.to_owned(), a)]);
    match name {
        "call" => {
            if args.len() > 2 {
                return Err(format!("call takes at most two arguments (tool, args), got {}", args.len()));
            }
            let tool = arg_str(args, 0, "a tool name")?;
            let tool_args = match args.get(1) {
                None | Some(Value::Null) => json!({}),
                Some(v @ Value::Object(_)) => v.clone(),
                Some(other) => return Err(format!("arguments for \"{tool}\" must be an object, got {other}")),
            };
            one(&tool, tool_args)
        }
        "save" => {
            if args.len() > 2 {
                return Err(format!("save takes a path and one options object, got {} arguments", args.len()));
            }
            let mut a = positional(args.get(..1).unwrap_or(args), &["path"])?;
            if let Some(opts) = args.get(1).filter(|v| !v.is_null()) {
                a.extend(only_keys(opts, &["overwrite"])?);
            }
            one("save_project", Value::Object(a))
        }
        "import" => one("import_model", Value::Object(positional(args, &["path", "name", "facet_budget", "units"])?)),
        "importDxf" => one("import_dxf", with_options(args, "path")?),
        "importSvg" => one("import_svg", with_options(args, "path")?),
        "insertText" => one("insert_text", with_options(args, "text")?),
        "exportTools" => one("export_tool_library", Value::Object(positional(args, &["path", "format", "units"])?)),
        "importTools" => one(
            "import_tool_library",
            Value::Object(positional(args, &["path", "mode", "holders", "format", "units"])?),
        ),
        "generate" => {
            if args.is_empty() {
                return one("generate", json!({}));
            }
            (0..args.len())
                .map(|i| Ok(("generate".to_owned(), json!({ "name": arg_str(args, i, "an operation name")? }))))
                .collect()
        }
        "verify" | "check" => match args {
            [] => one("verify", json!({})),
            [_] => one("verify", json!({ "name": arg_str(args, 0, "an operation name")? })),
            _ => Err("takes at most one operation name on a window (the window's verify tool checks one or all)".into()),
        },
        "post" => post(args),
        "load" => Err("is not available on a window: a script cannot open a file over the window's document - \
open the file in the window (File > Open)"
            .into()),
        "operations" => Err("is not available on a window: read the operations with cam.call(\"get_job\")".into()),
        "report" => Err("is not available on a window: read the job with cam.call(\"get_job\") and cam.verify()".into()),
        other => Err(format!("is not available on a window: cam.{other} has no window tool")),
    }
}

/// `cam.post({to, cps?})` as the `post` tool; `program` and `options`
/// have no argument there, so they are refused by name.
fn post(args: &[Value]) -> Result<Vec<(String, Value)>, String> {
    let opts = only_keys(args.first().unwrap_or(&Value::Null), &["to", "cps", "program", "options"])?;
    for key in ["program", "options"] {
        if opts.get(key).is_some_and(|v| !v.is_null()) {
            return Err(format!("\"{key}\" is not available on a window: the window's post tool takes only to and cps"));
        }
    }
    let mut a = Map::new();
    match opts.get("to") {
        Some(Value::String(s)) => a.insert("output".to_owned(), json!(s)),
        Some(_) => return Err("\"to\" must be a path string".into()),
        None => return Err("a \"to\" path is required - a program that exists nowhere is not a result".into()),
    };
    match opts.get("cps") {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) => {
            a.insert("post".to_owned(), json!(s));
        }
        Some(_) => return Err("\"cps\" must be a built-in name or a .cps path".into()),
    }
    Ok(vec![("post".to_owned(), Value::Object(a))])
}

/// Positional arguments as named tool arguments; a null is left out.
fn positional(args: &[Value], keys: &[&str]) -> Result<Map<String, Value>, String> {
    if args.len() > keys.len() {
        return Err(format!("takes at most {} argument(s) ({}), got {}", keys.len(), keys.join(", "), args.len()));
    }
    Ok(keys
        .iter()
        .zip(args)
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect())
}

/// `(first, options?)`: the options object with `first` under `key`.
fn with_options(args: &[Value], key: &str) -> Result<Value, String> {
    if args.len() > 2 {
        return Err(format!("takes a {key} and one options object, got {} arguments", args.len()));
    }
    let mut a = match args.get(1) {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(m)) => m.clone(),
        Some(_) => return Err("an options object was expected".into()),
    };
    a.insert(key.to_owned(), json!(arg_str(args, 0, &format!("a {key}"))?));
    Ok(Value::Object(a))
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
