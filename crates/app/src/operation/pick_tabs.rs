//! The 2D Contour's stated tab positions at the operation door (#7882):
//! `picks.tabs` is read by the 2D Contour only, so on every other kind a
//! position is refused by the kind's name, never ignored; on a contour the
//! kernel's own door speaks (the count is the number of positions, no start
//! point beside them), and a tilted (3+2) contour refuses them as it
//! refuses a start or exit point. The kernel refuses each position it
//! cannot place when it plans (`machining2d::contour_tab_at`).
//!
//! Provenance: our own rule over the operation's pick door
//! (`pick_kinds::pick_refusal`); no vendor material consulted.

use crate::path_picks::PathPicks;

use super::types::OpParams;

/// Why the stated tab positions of `params` cannot be taken, or `None`.
pub(super) fn refusal(params: &OpParams, picks: &PathPicks) -> Option<String> {
    if picks.tabs.is_empty() {
        return None;
    }
    let OpParams::Contour { tilt, tab_count, .. } = params else {
        return Some(format!(
            "{}: a tab position is taken by the 2D Contour only - clear the tab positions on this operation",
            params.kind().info().label
        ));
    };
    if tilt.is_some() {
        return Some("a tab position is not taken on a tilted (3+2) contour yet - clear it or the tilt".into());
    }
    crate::machining2d::tab_positions_refusal(*tab_count, picks)
}

#[cfg(test)]
#[path = "pick_tabs_tests.rs"]
mod tests;
