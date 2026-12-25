//! #6555 (S2): the note of a Contour whose first pass at Top Z runs in air. The level read looks over the box of the path, so stock at a corner of that box keeps the level at Top although the tool meets none of it; with a stay-down level link the pass takes the only lead-in. Our own design notes, no vendor material consulted.

use super::super::super::drill_prior::PriorCell;
use super::super::Z_TOL;
use super::LevelStock;
use crate::cl::{MoveKind, Toolpath};
use crate::machining2d::{Lead, capsule_region};

/// The prefix of the note ([`LevelStock::air_pass_note`]).
pub const AIR_PASS_NOTE: &str = "Air pass at Top Z:";

/// How close an arc of the pass is followed (mm); the tool grows by it.
const CHORD_TOL: f64 = 0.01;

impl LevelStock<'_> {
    /// A note for `path` (closed rings planned with `lead`) when its pass
    /// at Top meets no stock that the grid shows, and the tool then goes
    /// down from that pass without a retract, so the first pass that cuts
    /// has no lead-in. It changes no move and blocks nothing. The path is
    /// read first: the stock is read only for such a path, on the grid
    /// that the level read already cut.
    pub fn air_pass_note(&self, path: &Toolpath, lead: Lead, prior: &mut PriorCell) -> Option<String> {
        let top = self.top.filter(|z| z.is_finite())?;
        if lead == Lead::None || !(self.upright && self.boxed && self.analytic) || !prior.has_ahead() || !goes_down_from(path, top) {
            return None;
        }
        for m in path.moves.iter().filter(|m| cuts_at(m, top)) {
            for (a, b) in m.chords(CHORD_TOL) {
                let swept = capsule_region(a, b, self.tool_r + CHORD_TOL).ok()?;
                // No reading, or stock over Top: not an air pass.
                prior.lowered_top(f64::MAX, &swept).filter(|z| *z <= top + Z_TOL)?;
            }
        }
        Some(format!(
            "{AIR_PASS_NOTE} an earlier operation already cut the stock on this pass. The tool then goes down at the wall \
             without a new lead-in. To keep the lead-in on the first cut, face the whole stock to Top Z first, \
             or set Between levels to Clearance plane"
        ))
    }
}

fn cuts_at(m: &crate::cl::Move, z: f64) -> bool {
    m.kind == MoveKind::Feed && (m.from.z - z).abs() <= Z_TOL && (m.to.z - z).abs() <= Z_TOL
}

/// Whether the tool goes under `top` from a pass at `top` without a
/// retract between them.
fn goes_down_from(path: &Toolpath, top: f64) -> bool {
    let mut on_pass = false;
    for m in &path.moves {
        if m.to.z > top + Z_TOL {
            on_pass = false;
        } else if cuts_at(m, top) {
            on_pass = true;
        } else if on_pass && m.to.z < top - Z_TOL {
            return true;
        }
    }
    false
}
