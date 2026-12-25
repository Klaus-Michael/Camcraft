//! The AI chat seam on the State: wake, selection context, prompts and the MCP inbox (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    pub fn set_ai_wake(&mut self, wake: crate::egui_app::ai_chat::WakeFn) {
        self.ai_chat.set_wake(wake);
    }

    /// Snapshot active viewport pick mode and geometry picks (#1942) for the
    /// live `get_selection` MCP tool while keeping `ui -> app` layering.
    #[must_use]
    pub fn selection_context(&self) -> camcraft_app::mcp::SelectionContext {
        let pick_mode = match self.geo_pick {
            GeoPick::Model => camcraft_app::mcp::PickMode::Model,
            GeoPick::Face => camcraft_app::mcp::PickMode::Face,
            GeoPick::Edge => camcraft_app::mcp::PickMode::Edge,
            GeoPick::Vertex => camcraft_app::mcp::PickMode::Vertex,
        };
        camcraft_app::mcp::SelectionContext {
            pick_mode: Some(pick_mode),
            geometry_picks: self.op_ui.geo.clone(),
            active_operation: (!self.op_ui.name.is_empty()).then(|| self.op_ui.name.clone()),
            selected_entities: self.selected_names(),
        }
    }

    pub(crate) fn submit_ai_prompt(&mut self) {
        if self.ai_chat.is_running() {
            return;
        }
        while self.history.in_group() {
            let _ = self.history.cancel_group();
        }
        // Each turn owns a fresh receiver. Old worker senders cannot reach a later turn.
        self.reset_ai_inbox();
        let snapshot = if self.ai_chat.selected_preset().fallback_mode
            != camcraft_app::mcp::provider::FallbackMode::Native
        {
            self.project_snapshot_json()
        } else {
            serde_json::Value::Null
        };
        self.ai_chat.submit(
            &self.world,
            (self.selected_names(), self.selected_operation()),
            &self.history,
            &self.ai_mcp_tx,
            None,
            snapshot,
        );
        if self.ai_chat.is_running() {
            let label = self
                .ai_chat
                .turns()
                .last()
                .map_or_else(|| "AI chat turn".to_owned(), |t| format!("AI chat: {}", t.prompt));
            self.history.begin_group(label);
        }
    }

    fn reset_ai_inbox(&mut self) {
        let (tx, inbox) = camcraft_app::mcp::Inbox::channel();
        self.ai_mcp_tx = tx;
        self.ai_mcp_inbox = Some(inbox);
    }

    /// Retire pending work and drafts for the document being replaced.
    pub(super) fn reset_document_work(&mut self) {
        self.ai_chat.invalidate_document();
        self.reset_ai_inbox();
        self.abandon_imports();
        self.sketch_ui.text = None;
        self.sketch_ui.typed.clear();
        self.mode_prompt = None;
    }

    fn project_snapshot_json(&mut self) -> serde_json::Value {
        let req = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "tools/call",
            "params": { "name": "get_job", "arguments": {} }
        })
        .to_string();
        let ans = camcraft_app::mcp::answer_live(
            &self.world,
            &mut self.history,
            self.project_path.as_deref(),
            &req,
        );
        let Some(reply) = ans.reply else {
            return serde_json::json!({});
        };
        serde_json::from_str::<serde_json::Value>(&reply)
            .ok()
            .and_then(|v| v.get("result")?.get("structuredContent").cloned())
            .unwrap_or_else(|| serde_json::json!({}))
    }
}
