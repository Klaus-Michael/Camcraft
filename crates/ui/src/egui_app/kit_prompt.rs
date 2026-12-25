//! The one way a small confirm prompt is drawn (#5958): SolidCraft's kit
//! `Confirm` (its modal window frame, title row, close button and footer)
//! with only CamCraft's message inside. The prompts (`unsaved_prompt`,
//! `overwrite_prompt`, `step_units_prompt`, `dxf_units_dialog`) answer through
//! the command queue; this helper only turns the kit's answer into one value.
//! Escape and the close button are Cancel. Enter answers nothing: each
//! prompt asks for a decision, and a decision prompt has no default answer
//! (UI owner decision of 8 Dec 2026, #6176), so only a click answers it.
//! Only the topmost prompt takes keys (`Prompt`, `takes_keys`); a buried one
//! ignores them.
//!
//! Button order (#6301, UI owner decision on #6176): the kit order, OK /
//! Cancel / Apply. The confirm comes first in the reading and Tab order and
//! stands rightmost, Cancel stands at its left, and the left action comes
//! last and stands leftmost. Only this helper (and `kit_window::dialog` for
//! the window footers) sets it: a prompt passes its labels, never an order.
//! A destructive confirm carries the name of what it changes (`named`).
//!
//! Provenance: our own glue over the kit's public `Confirm`; no vendor material.

use egui::{Id, Ui};
use crate::state::State;
use solidcraft_ui_kit::{Action, Confirm, Tone};

/// The answers of a prompt: the primary (rightmost), the optional secondary
/// left action and Cancel. None of them is Enter's.
pub(crate) struct Labels<'a> {
    pub ok: &'a str,
    pub left: Option<&'a str>,
    pub cancel: &'a str,
}

/// The kit prompts, in the order the shell draws them: the last active one
/// is on top.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Prompt {
    StepUnits,
    DxfUnits,
    Overwrite,
    MachineMode,
    Unsaved,
    /// The fixture library's Replace and Delete confirms (#5958).
    FixtureLibrary,
    /// The tool library's "Delete from My library" confirm (#6294).
    ToolLibraryDelete,
    /// #7697: the tool library editor's Delete of a document tool.
    ToolLibraryToolDelete,
    /// #8275: the tool library editor's leave with unapplied drafts.
    ToolLibraryLeave,
    /// The cut recipe windows' Replace and Delete questions (#6301). Their
    /// draft is window data, not state, so this one is never listed in
    /// `ORDER`: it takes keys while no listed prompt is open.
    CutRecipe,
    /// A live call that waits for the operator's approval (#7033).
    LiveApproval,
}

// The order of `shell_layout`'s draw calls: a change there changes this.
const ORDER: [Prompt; 10] = [
    Prompt::ToolLibraryDelete,
    Prompt::ToolLibraryToolDelete,
    Prompt::ToolLibraryLeave,
    Prompt::FixtureLibrary,
    Prompt::StepUnits,
    Prompt::DxfUnits,
    Prompt::Overwrite,
    Prompt::MachineMode,
    Prompt::LiveApproval,
    Prompt::Unsaved,
];

fn active(state: &State, p: Prompt) -> bool {
    match p {
        Prompt::StepUnits => state.step_units_ask.is_some(),
        Prompt::DxfUnits => state.dxf_units_prompt.is_some(),
        Prompt::Overwrite => state.save_guard.held.is_some(),
        Prompt::MachineMode => state.mode_prompt.is_some(),
        Prompt::Unsaved => state.unsaved_prompt.is_some(),
        Prompt::CutRecipe => false,
        Prompt::LiveApproval => state.live_approval.pending().is_some(),
        Prompt::ToolLibraryDelete => state.tool_library.as_ref().is_some_and(|v| v.components.delete_ask.is_some()),
        Prompt::ToolLibraryToolDelete => state.tool_library.as_ref().is_some_and(|v| v.tool_delete_ask.is_some()),
        Prompt::ToolLibraryLeave => state.tool_library.as_ref().is_some_and(|v| v.leave_ask.is_some()),
        Prompt::FixtureLibrary => matches!(
            state.fixture_lib.as_ref(),
            Some(crate::state::FixtureLibDialog::Save(d)) if d.confirm_replace.is_some()
        ) || matches!(
            state.fixture_lib.as_ref(),
            Some(crate::state::FixtureLibDialog::Insert(d)) if d.confirm_delete.is_some()
        ),
    }
}

/// True when `me` is the topmost active prompt: only that one takes keys.
pub(crate) fn takes_keys(state: &State, me: Prompt) -> bool {
    ORDER.iter().rev().find(|p| active(state, **p)).is_none_or(|top| *top == me)
}

/// True when a prompt that the shell draws over `me` is open: `me` would be
/// buried and could not take its answer (#7033).
pub(crate) fn covered(state: &State, me: Prompt) -> bool {
    ORDER.iter().skip_while(|p| **p != me).skip(1).any(|p| active(state, *p))
}

/// The title of the topmost open prompt, for the status line of a scene key
/// it holds (#8747). `None` when no listed prompt is open. The titles name
/// the prompts as the issues do; the ones that live in a holder window carry
/// that window's title, so the status names the same window either way.
/// `CutRecipe` is never in `ORDER`, so its arm is unreachable.
pub(crate) fn top_prompt(state: &State) -> Option<&'static str> {
    let top = ORDER.iter().rev().find(|p| active(state, **p))?;
    Some(match top {
        Prompt::StepUnits => "STEP units",
        Prompt::DxfUnits => "DXF units",
        Prompt::Overwrite => "Overwrite",
        Prompt::MachineMode => "Machine mode",
        Prompt::Unsaved => "Unsaved changes",
        Prompt::LiveApproval => "Live approval",
        Prompt::ToolLibraryDelete | Prompt::ToolLibraryToolDelete | Prompt::ToolLibraryLeave => "Tool library",
        Prompt::FixtureLibrary => "Fixture library",
        Prompt::CutRecipe => "Cut recipe",
    })
}

/// Draw a modal prompt. Returns the answer of this frame: `Ok`, `Apply`
/// (the left action) or `Cancel` (Cancel, Escape or the close button), or
/// `None` while the prompt waits.
pub(crate) fn ask(
    ctx: &egui::Context,
    id: Id,
    (icon, title, tone): (&str, &str, Tone),
    labels: &Labels<'_>,
    keys: bool,
    message: impl FnOnce(&mut Ui),
) -> Option<Action> {
    super::icons::ensure_kit_icons();
    // A buried prompt sees no key events: they stay for the prompt on top.
    let held = if keys {
        Vec::new()
    } else {
        ctx.input_mut(|i| {
            let (kept, taken) = std::mem::take(&mut i.events)
                .into_iter()
                .partition(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)));
            i.events = kept;
            taken
        })
    };
    let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));
    let mut confirm = Confirm::new(id, icon, title)
        .tone(tone)
        .actions(labels.ok, labels.cancel, labels.left);
    if labels.left.is_some() {
        confirm = confirm.secondary_left();
    }
    let (closed, action) = confirm.show(ctx, true, message);
    if !held.is_empty() {
        ctx.input_mut(|i| i.events.extend(held));
    }
    // No default answer: the kit's Enter answer is dropped, a click is not.
    let action = if keys && enter_pressed && action == Action::Ok { Action::None } else { action };
    if !keys {
        return None;
    }
    match action {
        Action::None if closed => Some(Action::Cancel),
        Action::None => None,
        other => Some(other),
    }
}

/// One wrapped line of a prompt's message: the kit window has a fixed
/// width, so a long sentence wraps and is never cut off.
pub(crate) fn message(ui: &mut Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(text.into()).wrap());
}

/// The label of a destructive answer: the verb and the name of what it
/// changes ("Delete Vise"), never a bare OK (#6176). Several names give
/// their count ("Replace 2 entries").
pub(crate) fn named(verb: &str, names: &[String]) -> String {
    match names {
        [one] => format!("{verb} {one}"),
        _ => format!("{verb} {} entries", names.len()),
    }
}

// #7033: the approval request of a live call.
#[path = "live_approval_prompt.rs"]
pub(crate) mod live_approval;

#[cfg(test)]
#[path = "kit_prompt_pin.rs"]
pub(crate) mod pin;
