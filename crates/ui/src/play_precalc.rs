//! The transport's line for the stock removal calculated before
//! playback (#2181): progress while it runs, a Cancel button, and the
//! word "incomplete" when it stopped early; and the line that names the
//! operation the stock simulation stops before (#2280); the line that
//! says the stock is hidden (#3315); the line that says a program of
//! several setups is drawn on the uncut stock (#8226); and the line that
//! says the replay timeline is cut short (#5741). Provenance: our own
//! transport bar (`egui_app::shell`); nothing from vendor binaries.
//!
//! The line is display state only: no command, nothing undoable, and
//! nothing that the Deviate verdict or the post gate reads.

use camcraft_app::sim::Script;
use camcraft_app::stock_play::Precalc;
use camcraft_app::stock_view::MULTI_SETUP_REFUSAL;

use crate::state::State;

/// The sentence for a calculation state, or `None` when there is
/// nothing to say (no calculation, or a finished one).
#[must_use]
pub fn precalc_readout(p: &Precalc) -> Option<String> {
    let pct = |done: usize, total: usize| done.saturating_mul(100).checked_div(total).unwrap_or(100);
    match p {
        Precalc::Off | Precalc::Ready { .. } => None,
        Precalc::Running { done, total } => {
            Some(format!("Calculating the stock removal: {}% - playback starts when it is done", pct(*done, *total)))
        }
        Precalc::Incomplete { done, total, why } => Some(format!(
            "Stock removal incomplete ({why} at {}%) - the stock after that point is calculated during playback",
            pct(*done, *total)
        )),
    }
}

/// The Cancel button's label.
pub const CANCEL: &str = "Cancel";

/// The sentence when the stock simulation stops before `op` (#2280):
/// it has no toolpath, so nothing after it is shown cut.
#[must_use]
pub fn stop_readout(op: &str) -> String {
    format!("Stock simulation stops before {op}: it has no toolpath. Generate it to see the rest.")
}

/// The stop sentence for the running playback, when it stops early.
#[must_use]
pub fn playback_stop(state: &State) -> Option<String> {
    state.field_play.as_ref()?.index().stop().map(stop_readout)
}

/// True while the calculation before playback runs (#2611). The stock
/// on screen stays uncut until the calculation ends, so the transport
/// holds its playhead (and its scrub) as the line says: a tool that
/// moved on would show cuts that the picture does not have.
#[must_use]
pub fn holds_playhead(state: &State) -> bool {
    state.field_play.as_ref().is_some_and(|p| matches!(p.precalc(), Precalc::Running { .. }))
}

/// One frame of the transport clock: `Sim::advance`, held while the
/// calculation runs (`holds_playhead`).
pub(crate) fn advance_playhead(state: &mut State, dt: f64, total: f64) {
    if holds_playhead(state) {
        return;
    }
    if let Some(sim) = state.sim.as_mut() {
        sim.advance(dt, total);
    }
}

/// The line when the active setup's Stock row is hidden (#3315): the
/// simulation draws no stock body then, so the user is told why.
pub const STOCK_HIDDEN_NOTE: &str =
    "The stock is hidden, so the material removal is not shown. Show the Stock row in the Browser to see it.";

/// `STOCK_HIDDEN_NOTE` while the active stock is hidden, else `None`.
#[must_use]
pub fn stock_hidden_note(state: &State) -> Option<&'static str> {
    state.active_stock_hidden().then_some(STOCK_HIDDEN_NOTE)
}

/// The playback card's words while the block on screen is uncut (#8226).
pub const UNCUT_STOCK_WORDS: &str = "Uncut stock shown (display only)";

/// True while the picture shows the raw stock block of the active setup:
/// the stock is not hidden, and neither the Deviate sheet nor the traced
/// stock is drawn in its place.
#[must_use]
pub fn stock_drawn_uncut(state: &State) -> bool {
    crate::play_setup::verdict(state).is_none() && !matches!(state.field_view, Some(Ok(_))) && !state.active_stock_hidden()
}

/// The refusal of a program that crosses setups, while the simulation
/// shows the uncut block for it (#8226), else `None`.
fn uncut_across_setups(state: &State) -> Option<&str> {
    match &state.field_view {
        Some(Err(why)) if why.starts_with(MULTI_SETUP_REFUSAL) && stock_drawn_uncut(state) => Some(why),
        _ => None,
    }
}

/// The line that says the drawn stock is uncut and which stock the
/// operations use (#8226), else `None`.
#[must_use]
pub fn uncut_stock_note(state: &State) -> Option<String> {
    uncut_across_setups(state).map(|why| format!("The simulation shows the uncut stock, for display only: {why}."))
}

/// `UNCUT_STOCK_WORDS` whenever `uncut_stock_note` has a line.
#[must_use]
pub fn uncut_stock_words(state: &State) -> Option<&'static str> {
    uncut_across_setups(state).map(|_| UNCUT_STOCK_WORDS)
}

/// The line while the replay timeline is cut short (#5741).
pub const TRUNCATED_NOTE: &str = "Replay incomplete: the timeline stops early (too many moves, or too long to time). \
     The tool and the stock after that point are not shown.";

/// `TRUNCATED_NOTE` whenever the timeline is truncated - empty, zero
/// long or a playable prefix alike - else `None`.
#[must_use]
pub fn truncated_note(sc: &Script) -> Option<&'static str> {
    sc.truncated.then_some(TRUNCATED_NOTE)
}

/// Draw `truncated_note` as its own line, when there is one.
pub(crate) fn truncated_row(ui: &mut egui::Ui, sc: &Script) {
    if let Some(note) = truncated_note(sc) {
        ui.label(note);
    }
}

/// Draw the lines under the transport bar, when there are any.
pub(crate) fn transport_row(ui: &mut egui::Ui, state: &State, sc: &Script) {
    // #5741: before everything - the replay is cut short whether or not
    // the stock is shown or calculated.
    truncated_row(ui, sc);
    // #3315: before the worker check - a hidden stock is said whether
    // or not the stock removal is being calculated.
    if let Some(note) = stock_hidden_note(state) {
        ui.label(note);
    }
    // #8226: before the worker check too - a refused picture has no worker.
    if let Some(note) = uncut_stock_note(state) {
        ui.label(note);
    }
    let Some(play) = state.field_play.as_ref() else {
        return;
    };
    // #2280: its own line, never a clause on the status line.
    if let Some(text) = playback_stop(state) {
        ui.label(text);
    }
    if precalc_row(ui, &play.precalc()) {
        play.cancel_precalc();
    }
}

/// The line for a calculation state: the readout, and Cancel while it
/// runs. `true` when Cancel was clicked this frame. Draws nothing when
/// the readout has nothing to say.
pub(crate) fn precalc_row(ui: &mut egui::Ui, p: &Precalc) -> bool {
    let Some(text) = precalc_readout(p) else {
        return false;
    };
    ui.horizontal(|ui| {
        ui.label(text);
        matches!(p, Precalc::Running { .. })
            && ui.button(CANCEL).on_hover_text("Stop the calculation and calculate the stock during playback").clicked()
    })
    .inner
}
