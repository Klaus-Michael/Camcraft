//! The Review row of an operation (#8033): the lead sentence, then the
//! entry status lines the operation page's banner shows, whether or not
//! the operation also carries a verify warning, so the Issues row names the
//! same level (a dive down a wall) in both cases.
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::model;
use flecs_ecs::prelude::Entity;

use super::rows::{Fix, IssueRow, Level};
use crate::operation_state::OperationState;

/// The row of an operation that reads Review: a warning count in the lead
/// when there are verify warnings, entry notes when there are none.
pub(super) fn review_row(state: &crate::state::State, e: &Entity, name: String, st: &OperationState) -> IssueRow {
    let w = &state.world;
    let (level, lead) = if st.warnings > 0 {
        (Level::Review, format!("{name} has {} to review.{}", st.warning_count_text(), crate::operation_state::chip_tail(state, e)))
    } else {
        (Level::Note, format!("{name} has entry notes to review."))
    };
    let lines = model::with_toolpath(w, e, |tp| crate::egui_app::approach_page::entry_status_lines(&tp.path.notes)).unwrap_or_default();
    let cause = lines.iter().fold(lead, |s, l| format!("{s}\n{l}"));
    IssueRow { level, cause, fix: Fix::Open(name.clone()), op: Some(name) }
}
