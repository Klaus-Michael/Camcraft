//! #8275: the tool editor never drops an unapplied draft without a word.
//! Cancel, the way back, the list rail and the window's close button ask
//! first while the form, the holder, the body or the component stack draft
//! holds edits that are not applied (`State::unapplied_drafts`); so do the
//! doors that open another tool in the editor from outside it (`open_tool`:
//! Properties' Edit in library, a holder's users, a user holder's tools). The kit
//! decision prompt (`kit_prompt`) names each draft; "Keep editing" (and
//! Escape, and its close button) keeps them, and only the confirm, which
//! names the tool, drops them and leaves. Enter answers nothing (#6176).
//! A clean editor leaves at once, as before.
//!
//! Provenance: our own glue over the kit prompt, after the editor's Delete
//! question (`delete_prompt`); no HSMWorks material involved.

use egui::Id;
use solidcraft_ui_kit::{Action, Tone};

use super::super::kit_prompt::{self, Labels, Prompt};
use crate::state::{LeaveEditor, State};

/// The question's Cancel: the drafts stay and the editor stays open.
pub(crate) const KEEP: &str = "Keep editing";
/// The verb of the confirm, before the tool's name.
pub(crate) const DISCARD: &str = "Discard";

/// Leave the editor as `to` asks, or, while a draft holds unapplied edits,
/// ask first. A question already open is not asked again.
pub(super) fn leave(state: &mut State, to: LeaveEditor) {
    if state.unapplied_drafts().is_empty() {
        return go(state, to);
    }
    if let Some(v) = state.tool_library.as_mut() {
        v.leave_ask = Some(to);
    }
}

/// #8275: a door that opens `name` in the editor. While the editor holds
/// unapplied drafts of another tool it asks first (and shows the Tools
/// page, so Keep editing finds the drafts); the same tool keeps its drafts
/// and is shown. Else the tool opens at once, as before.
pub(crate) fn open_tool(state: &mut State, name: &str) {
    let open = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
    if open.is_none() || state.unapplied_drafts().is_empty() {
        return state.open_tool_in_library(name);
    }
    state.show_library_page(crate::state::LibraryPage::Tools);
    if open.as_deref() != Some(name) {
        leave(state, LeaveEditor::Tool(name.to_owned()));
    }
}

fn go(state: &mut State, to: LeaveEditor) {
    match to {
        LeaveEditor::List => state.close_tool_in_library(),
        LeaveEditor::Window => state.close_tool_library(),
        LeaveEditor::Tool(name) => state.open_tool_in_library(&name),
    }
}

/// Draw the question while one waits. A tool that is gone, or a draft
/// that another door applied, drops the question; the editor stays.
pub(super) fn show(ctx: &egui::Context, state: &mut State) {
    let Some(to) = state.tool_library.as_ref().and_then(|v| v.leave_ask.clone()) else {
        return;
    };
    let Some(name) = state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned) else {
        return drop_question(state);
    };
    let drafts = state.unapplied_drafts();
    if drafts.is_empty() {
        // Not a leave: a draft read at an older document is not unapplied
        // for one frame (`library_fields_changed`), so the editor stays.
        return drop_question(state);
    }
    let keys = kit_prompt::takes_keys(state, Prompt::ToolLibraryLeave);
    let ok = kit_prompt::named(DISCARD, std::slice::from_ref(&name));
    let labels = Labels { ok: &ok, left: None, cancel: KEEP };
    let title = format!("Unapplied changes in {name}");
    let answer = kit_prompt::ask(ctx, Id::unique("tool-library-leave-prompt"), ("status_warning", title.as_str(), Tone::Warning), &labels, keys, |ui| {
        kit_prompt::message(ui, message(&name, &drafts));
    });
    match answer {
        Some(Action::Ok) => {
            drop_question(state);
            go(state, to);
        }
        Some(_) => drop_question(state),
        None => {}
    }
}

/// The question's text: each draft by the name of its Apply button.
#[must_use]
pub(crate) fn message(name: &str, drafts: &[&str]) -> String {
    format!(
        "The tool '{name}' has unapplied changes in {}. Apply writes them to the tool in one undo step; {DISCARD} drops them.",
        drafts.join(", ")
    )
}

fn drop_question(state: &mut State) {
    if let Some(v) = state.tool_library.as_mut() {
        v.leave_ask = None;
    }
}
