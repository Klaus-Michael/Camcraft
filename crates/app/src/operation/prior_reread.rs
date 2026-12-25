//! Issue #6260: generate's re-read of a convicted dive, feed plunge and undercut against the program ahead, on the sure prior grid of #6224 (`PriorCell::sure`); our own design notes (a cell-centre sample is no proof of air), no vendor material consulted.

use crate::cl::Toolpath;
use crate::stock_sim::Columns;
use crate::tools::ToolGeom;
use crate::verify::{self, Cutter, Warning};

use super::drill_prior::PriorCell;
use super::material::{GOUGE_TOL, Z_TOL};

/// The program ahead cut too (#96 review): a dive the column law
/// convicted against the raw block, and a feed plunge the depth law
/// convicted against this op's own floor (#3679), are re-read against
/// what the setup's earlier operations SURELY left standing. A
/// centre-sampled grid reads a ridge narrower than its cell as cut, so
/// it is no proof of air (#6260). No sure grid: the convictions stand.
/// Cut only when one of these laws convicted: the simulation is the
/// costly half, and a clean path needs no second word.
///
/// #7236: a carried stock has no sure grid. The advisory plunge law
/// alone then reads what the operations ahead in this setup surely cut
/// over the stock that entered it uncut ([`PriorCell::setup_sure`]), so
/// a plunge through a pocket that an earlier op of the setup cleared is
/// not named. The rapid law, which holds the post, keeps its conviction.
pub(super) fn acquit_dives(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, warns: &mut Vec<Warning>) {
    if !warns.iter().any(|w| matches!(w, Warning::RapidInStock { .. } | Warning::PlungeTooDeep { .. })) {
        return;
    }
    if let Some(dex) = prior.sure() {
        let prior = Columns::of_grid(dex);
        verify::acquit_by_prior(path, &prior, tool_r, Z_TOL, warns);
        verify::acquit_plunge_by_prior(path, &prior, tool_r, Z_TOL, warns);
        return;
    }
    if !warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. })) {
        return;
    }
    if let Some(dex) = prior.setup_sure() {
        verify::acquit_plunge_by_prior(path, &Columns::of_grid(dex), tool_r, Z_TOL, warns);
    }
}

/// #5447: an entry the ramp law convicted as steeper than the tool's
/// maximum ramp angle is re-read against what the program ahead SURELY
/// left, on the same sure grid as the dives (#6260). No sure grid: the
/// (advisory) findings stand.
pub(super) fn acquit_ramps(path: &Toolpath, cx: &verify::VerifyContext, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    if !warns.iter().any(|w| matches!(w, Warning::RampTooSteep { .. })) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    verify::acquit_ramp_by_prior(path, cx, &Columns::of_grid(dex), warns);
}

/// #1444: an undercut's Z-move and neck convictions re-read against
/// what the program ahead SURELY left - a slot cut earlier for the neck,
/// a pocket cut earlier for the entry - on the sure grid (#6260). No
/// sure grid: the convictions stand.
pub(super) fn acquit_undercut(path: &Toolpath, geom: &ToolGeom, cutter: Cutter, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    let ours = |w: &Warning| matches!(w, Warning::UndercutLift { .. } | Warning::ShankHit { part: false, .. });
    if !warns.iter().any(ours) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    let judged = Cutter::judged(geom, Some(cutter));
    verify::acquit_undercut_by_prior(path, &judged, &Columns::of_grid(dex), Z_TOL, GOUGE_TOL, warns);
}

/// #7112: a sketch mark's depth convictions against the raw stock re-read
/// on what the program ahead SURELY left (a faced top), so the budget is
/// measured from the surface the mark is cut into. `tool_r` is the
/// cutter's widest cutting radius. No sure grid: the convictions stand.
pub(super) fn acquit_marks(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, budget: f64, deep: &mut Vec<Warning>) {
    let Some(dex) = prior.sure() else { return };
    verify::acquit_marks_by_prior(path, &Columns::of_grid(dex), tool_r, budget, GOUGE_TOL, deep);
}

#[cfg(test)]
#[path = "prior_reread_tests.rs"]
mod tests;
