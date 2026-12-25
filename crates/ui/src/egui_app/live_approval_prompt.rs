//! The approval request of a live call (#7033): a modal over the shell while
//! `state.live_approval` holds a request from `camcraft-cli --ui` or an MCP
//! client. It names the operation, each resolved path and the document, and
//! the operator clicks Approve or Refuse. Approve covers that one call, once;
//! Refuse and Escape write nothing. Enter answers nothing: a decision prompt
//! has no default answer (#6176). Drawn by the kit `Confirm` (`kit_prompt`).
//! A click counts only for the request drawn in an earlier frame, and a
//! request older than its lifetime or of another document is dropped before
//! it is drawn.
//!
//! Provenance: our own layout over the kit's `Confirm`, after the overwrite
//! prompt (#3608). No HSMWorks material.

use camcraft_app::clock::Instant;
use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use crate::state::State;

/// False while a prompt that is drawn over the approval prompt is open: a
/// request then could not take its answer, so none is opened.
pub(crate) fn can_ask(state: &State) -> bool {
    !super::covered(state, super::Prompt::LiveApproval)
}

pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let now = Instant::now();
    state.live_approval.expire(state.project_path.as_deref(), now);
    let Some(serial) = state.live_approval.pending().map(camcraft_app::mcp::ApprovalRequest::serial) else {
        return;
    };
    let seen = state.live_approval.drawn(serial);
    let keys = super::takes_keys(state, super::Prompt::LiveApproval);
    let Some(request) = state.live_approval.pending() else {
        return;
    };
    let title = camcraft_app::mcp::approval_dialog_title(request.tool());
    let labels = super::Labels { ok: "Approve", left: None, cancel: "Refuse" };
    let answer = super::ask(ctx, Id::unique("live-approval-prompt"), ("status_warning", &title, Tone::Warning), &labels, keys, |ui| {
        super::message(ui, "A program outside this window asks to run one call. Check each line.");
        for line in request.lines() {
            super::message(ui, line.as_str());
        }
        super::message(ui, "Approve lets that one call run once. Refuse writes nothing.");
    });
    // A click on a request that appeared this frame was aimed at what the
    // operator saw before: it answers nothing.
    if !seen {
        return;
    }
    match answer {
        Some(Action::Ok) => {
            state.live_approval.approve(serial, state.project_path.as_deref(), now);
        }
        Some(_) => state.live_approval.refuse(serial, now),
        None => {}
    }
}
