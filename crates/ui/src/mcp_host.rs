//! The GUI's live MCP host (#183): each frame, the agent's waiting calls
//! are answered on the UI thread against the window's own document and
//! History through `camcraft_app::mcp::answer_live`, so the browser
//! shows an agent's step and Ctrl+Z undoes it like any user step.
//! Provenance: our own code over our own app seam; no HSMWorks material.

use crate::state::State;
use crate::state::DocumentId;
use serde_json::{Map, Value, json};

/// Answer every waiting request. Safe to call every frame; never blocks
/// (each agent waits for its answer, so there is rarely more than one).
pub fn pump(state: &mut State) {
    let waiting: Vec<_> = state
        .mcp
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in waiting {
        answer_request(state, request, false);
    }
    // #3751: `camcraft-cli --ui` calls take the same door as an agent's.
    // The link file follows the open project, for `--window <project>`.
    if let Some(link) = state.ui_link.as_mut() {
        link.note_project(state.project_path.as_deref());
    }
    let link_waiting: Vec<_> = state
        .ui_link
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in link_waiting {
        answer_request(state, request, false);
    }
    let ai_waiting: Vec<_> = state
        .ai_mcp_inbox
        .as_ref()
        .map_or_else(Vec::new, |inbox| std::iter::from_fn(|| inbox.next()).collect());
    for request in ai_waiting {
        if state.ai_chat.accepts_mcp_requests() {
            answer_request(state, request, true);
        }
        // Dropping a stale request disconnects its reply channel without executing it.
    }
}

fn answer_request(state: &mut State, request: camcraft_app::mcp::Request, track_ai_turn: bool) {
    if let Some(reply) = document_save_refusal(state, request.line()) {
        request.answer(Some(reply));
        return;
    }
    if let Some(path) = state.active_document_post_target() {
        if let Some(refusal) = camcraft_app::mcp::busy_post_refusal(request.line(), path) {
            request.answer(refusal.reply);
            return;
        }
        if let Some(reply) = document_post_refusal(request.line(), path) {
            request.answer(Some(reply));
            return;
        }
    }
    if let Some(reply) = answer_document_call(state, request.line()) {
        request.answer(Some(reply));
        return;
    }
    let before_entries = state.history.done_entry_ids();
    let before_revision = state.history.revision();
    let before_groups = camcraft_app::model_group::groups(&state.world);
    // #7033: a gated call from the CLI or an MCP client opens a request in
    // the window and runs only after the operator's click there.
    let approved = if track_ai_turn {
        state.ai_chat.take_approved_call()
    } else {
        let base = std::env::current_dir().ok();
        let window = camcraft_app::mcp::ApprovalWindow {
            document: state.project_path.as_deref(),
            base: base.as_deref(),
            can_ask: crate::egui_app::kit_prompt::live_approval::can_ask(state),
        };
        match state.live_approval.gate(request.line(), &window, camcraft_app::clock::Instant::now()) {
            camcraft_app::mcp::Verdict::Run(approved) => approved,
            camcraft_app::mcp::Verdict::Answer(reply) => {
                if state.live_approval.pending().is_some() {
                    *state.status = "agent: a call waits for your approval".to_owned();
                }
                request.answer(reply);
                return;
            }
        }
    };
    let options = camcraft_app::mcp::LiveOptions {
        gate: camcraft_app::mcp::LiveGate {
            approved,
            auto_approve_non_critical: false,
        },
        selection: Some(state.selection_context()),
        read_only: state.project_read_only,
        // #3608: an agent's save over the window's file meets the window's stamp.
        doc_stamp: state.save_guard.stamp.clone(),
    };
    // #7031: a generate call of the CLI or an agent runs on the worker and
    // is answered when it ends; the AI chat's turn stays synchronous.
    let request = if track_ai_turn {
        request
    } else {
        match crate::mcp_generate::take(state, request, &options) {
            Some(request) => request,
            None => return,
        }
    };
    let answer = camcraft_app::mcp::answer_live_with(
        &state.world,
        &mut state.history,
        state.project_path.as_deref(),
        request.line(),
        &options,
    );
    if track_ai_turn {
        state.ai_chat.note_mcp_execution(&before_entries, &state.history);
    }
    // #6892: a tool may have changed the document, and a moved history
    // revision says that it did. Every view keyed on the document version
    // refetches, the same as after an undo.
    if answer.tool.is_some() || state.history.revision() != before_revision {
        state.doc_version += 1;
    }
    if let Some(tool) = &answer.tool {
        *state.status = format!("agent: {tool}");
    }
    if before_groups != camcraft_app::model_group::groups(&state.world) {
        state.note_external_model_group_change();
    }
    // #3608: after an agent's save over the window's file, the window keeps
    // the new stamp, so its own next Save does not ask about our own write.
    if let Some(stamp) = answer.doc_stamp.filter(|s| state.project_path.as_deref() == Some(s.path())) {
        state.save_guard.stamp = Some(stamp);
    }
    request.answer(answer.reply);
}

fn document_save_refusal(state: &State, line: &str) -> Option<String> {
    let message: Value = serde_json::from_str(line).ok()?;
    if message.get("method")?.as_str()? != "tools/call" {
        return None;
    }
    let params = message.get("params")?;
    if params.get("name")?.as_str()? != "save_project" {
        return None;
    }
    let path = params.get("arguments")?.get("path")?.as_str()?;
    let path = std::path::Path::new(path);
    if !state.document_for_path(path).is_some_and(|id| id != state.document_id()) {
        return None;
    }
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let why = format!("save_project refused: {} is open in another document", path.display());
    Some(tool_reply(id, Err(why)))
}

fn document_post_refusal(line: &str, path: &std::path::Path) -> Option<String> {
    let message: Value = serde_json::from_str(line).ok()?;
    if message.get("method")?.as_str()? != "tools/call" {
        return None;
    }
    let params = message.get("params")?;
    let name = params.get("name")?.as_str()?;
    if !matches!(name, "activate_document" | "close_document") {
        return None;
    }
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let why = format!("{name} refused: the window post to {} is still running or stopping", path.display());
    Some(tool_reply(id, Err(why)))
}

fn answer_document_call(state: &mut State, line: &str) -> Option<String> {
    let message: Value = serde_json::from_str(line).ok()?;
    if message.get("method").and_then(Value::as_str) != Some("tools/call") {
        return None;
    }
    let params = message.get("params")?;
    let name = params.get("name").and_then(Value::as_str)?;
    if !matches!(
        name,
        "list_documents" | "activate_document" | "close_document"
    ) {
        return None;
    }
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    let empty = Map::new();
    let args = match params.get("arguments") {
        Some(Value::Object(args)) => args,
        Some(_) => return Some(tool_reply(id, Err("arguments must be an object".into()))),
        None => &empty,
    };
    let result = match name {
        "list_documents" => {
            if !args.is_empty() {
                Err(String::from("list_documents: unknown argument"))
            } else {
                Ok(list_documents(state))
            }
        }
        "activate_document" => activate_document(state, args),
        "close_document" => close_document(state, args),
        _ => return None,
    };
    Some(tool_reply(id, result))
}

fn argument_id(name: &str, args: &Map<String, Value>) -> Result<DocumentId, String> {
    if args.len() != 1 || !args.contains_key("id") {
        return Err(format!("{name}: expected only integer argument \"id\""));
    }
    let value = args
        .get("id")
        .and_then(Value::as_u64)
        .filter(|id| *id > 0)
        .ok_or_else(|| format!("{name}: \"id\" must be a positive integer"))?;
    Ok(DocumentId::from_value(value))
}

fn list_documents(state: &State) -> Value {
    let documents: Vec<_> = state.document_summaries().iter().map(document_json).collect();
    json!({
        "documents": documents,
        "active": state.document_id().value()
    })
}

fn document_json(document: &crate::state::DocumentSummary) -> Value {
    json!({
        "id": document.id.value(),
        "name": document.name,
        "path": document.path.as_ref().map(|path| path.display().to_string()),
        "dirty": document.dirty,
        "read_only": document.read_only,
        "active": document.active
    })
}

fn activate_document(state: &mut State, args: &Map<String, Value>) -> Result<Value, String> {
    let id = argument_id("activate_document", args)?;
    let known = state
        .document_summaries()
        .into_iter()
        .find(|document| document.id == id)
        .ok_or_else(|| format!("activate_document: document {} is not open", id.value()))?;
    if !state.activate_document_from_mcp(known.id) {
        return Err(format!("activate_document: {}", state.status));
    }
    *state.status = format!("activated document {}", id.value());
    let active = state
        .document_summaries()
        .into_iter()
        .find(|document| document.active)
        .ok_or_else(|| String::from("activate_document: the active document is missing"))?;
    Ok(json!({ "active": document_json(&active) }))
}

fn close_document(state: &mut State, args: &Map<String, Value>) -> Result<Value, String> {
    let requested = argument_id("close_document", args)?;
    let id = state
        .document_summaries()
        .into_iter()
        .find(|document| document.id == requested)
        .map(|document| document.id)
        .ok_or_else(|| format!("close_document: document {} is not open", requested.value()))?;
    state.request_close_document_from_mcp(id);
    let closed = state
        .document_summaries()
        .iter()
        .all(|document| document.id != id);
    let needs_user = matches!(
        &state.unsaved_prompt,
        Some(crate::state::CommandKind::CloseDocument(prompt_id)) if *prompt_id == id
    );
    if !closed && !needs_user {
        return Err(format!("close_document: {}", state.status));
    }
    Ok(json!({
        "closed": closed,
        "needs_user": needs_user,
        "active": state.document_id().value()
    }))
}

fn tool_reply(id: Value, answer: Result<Value, String>) -> String {
    let result = match answer {
        Ok(structured) => json!({
            "content": [{ "type": "text", "text": structured.to_string() }],
            "structuredContent": structured,
            "isError": false
        }),
        Err(error) => json!({
            "content": [{ "type": "text", "text": error }],
            "isError": true
        }),
    };
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

/// The status strip's note while the server listens, so the user can
/// see the window is open to an agent.
#[must_use]
pub fn badge(state: &State) -> Option<String> {
    state.mcp.as_ref()?.addr().map(|addr| format!("MCP listening on {addr}"))
}
