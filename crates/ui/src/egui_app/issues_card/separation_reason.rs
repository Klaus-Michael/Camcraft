//! The Classic Cut 2S separation requirement before the post step (#6384). When that post is chosen
//! and the job lacks the separation cut length that the post refuses without, the Post pane shows a
//! state word and this row holds the reason, with a link to the setting. The limit is
//! `camcraft_post::agie::separation`, read through `posting::agie::separation_gap`: the same
//! function the export refuses with. The row is built when its inputs change (the #2238 frame-cost
//! rule in `crates/ui/AGENTS.md`): the slot holds the inputs themselves (the active Wire Contour operations
//! and the post state as values, with no digest), compared in place on each frame without a build. It is never
//! keyed on the edit revision. One slot, replaced, so it never grows and a document open replaces it.
//! Provenance: our own code; no HSMWorks material.

use std::sync::{Arc, Mutex};

use camcraft_app::posting::agie::{SeparationInputs, separation_gap_of, separation_inputs};

use super::rows::{Fix, IssueRow, Level};
use crate::state::State;

/// The gap of the current inputs: one slot, replaced when they change.
#[derive(Default)]
pub(crate) struct SeparationReason {
    slot: Mutex<Option<(SeparationInputs, Option<Arc<IssueRow>>)>>,
    /// How many times the gap was computed (the counter test reads it).
    #[cfg(test)]
    built: std::sync::atomic::AtomicUsize,
    /// How many times the owned inputs were built (a hit builds none).
    #[cfg(test)]
    inputs_built: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl SeparationReason {
    pub(crate) fn built(&self) -> usize {
        self.built.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub(crate) fn inputs_built(&self) -> usize {
        self.inputs_built.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How many gaps the slot holds: 0 or 1 (the leak test reads it).
    pub(crate) fn len(&self) -> usize {
        self.slot.lock().ok().and_then(|s| s.as_ref().and_then(|(_, g)| g.as_ref().map(|_| 1))).unwrap_or(0)
    }
}

/// The row now (the gap's), from the slot while the inputs are unchanged.
pub(crate) fn gap(state: &State) -> Option<Arc<IssueRow>> {
    let cache = &state.checks_cache.separation;
    let mut slot = cache.slot.lock().ok()?;
    // A hit builds nothing: the stored inputs are compared with the world in place.
    if let Some((seen, g)) = slot.as_ref()
        && seen.same_as(&state.world)
    {
        return g.clone();
    }
    let inputs = separation_inputs(&state.world);
    #[cfg(test)]
    cache.inputs_built.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _span = crate::frame_cost::span("issues_separation");
    #[cfg(test)]
    cache.built.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let g = separation_gap_of(&state.world, &inputs).map(|g| {
        Arc::new(IssueRow {
            level: Level::Failed,
            cause: g.cause,
            fix: Fix::SetSeparation(g.setup),
            op: None,
        })
    });
    *slot = Some((inputs, g.clone()));
    g
}

/// Add the row, when the chosen post would refuse the job for its separation.
pub(crate) fn collect(state: &State, out: &mut Vec<IssueRow>) {
    out.extend(gap(state).map(|row| (*row).clone()));
}

/// The Post pane's name row: the post's label, and the state word beside it while the chosen post
/// would refuse the job for its separation. The reason is the Issues row, not this pane.
pub(crate) fn post_row(ui: &mut egui::Ui, state: &State, words: &str) {
    solidcraft_ui_kit::value_row(ui, "Post", words);
    if gap(state).is_some() {
        solidcraft_ui_kit::status_line(ui, NEEDS_SEPARATION, solidcraft_ui_kit::StatusTone::Warning);
    }
}

/// The state word of the Post pane.
pub(crate) const NEEDS_SEPARATION: &str = "Needs separation";
