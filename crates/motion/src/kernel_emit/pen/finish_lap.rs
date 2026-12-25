//! The finish lap of a plan as G2/G3 moves (#7613, #4895 step a7 and the fit stage): each arc of each run is one move at the cut feed, checked against the kernel arc and the proved points it replaces (`entry_arcs`).
//! Provenance: circular interpolation G2/G3 of RS-274 / ISO 6983 (an arc in XY with Z linear in the sweep); our own decision `docs/decisions/7613-plan-finish-step.md`.

use super::super::entry_arcs::{self, ArcSpec};
use super::super::{ENTRY_ARC_CHORD, EmitRefusal, FINISH_ARC_CHORD, FINISH_ARC_FIT, STEP_OFF_TOOL};
use super::Pen;
use crate::cl::PathBuilder;
use crate::geo2d::Point2;
use camcraft_pathkernel::plan::FinishStep;

/// The finish refusal of an entry-arc check failure: the fit bound or the
/// straight move, each by its own name.
fn finish_reason(r: &'static str) -> EmitRefusal {
    EmitRefusal::new(if r == ENTRY_ARC_CHORD { FINISH_ARC_CHORD } else { FINISH_ARC_FIT })
}

impl Pen {
    /// One finish lap, from where the tool stands: the lead in, the lap and
    /// the lead out, each run checked first (its proved points run along
    /// its arcs within the fit tolerance) and then written as one G2/G3
    /// move for each arc, at the cut feed. A run that does not start where
    /// the tool stands is refused (`STEP_OFF_TOOL`, `STEP_NOT_DOWN`). The
    /// moves are written only for a lap that passed each check of its runs.
    pub(in super::super) fn finish_lap(&mut self, f: &FinishStep) -> Result<(), EmitRefusal> {
        let frame = self.frame()?;
        let runs = [f.lead_in(), f.lap(), f.lead_out()];
        // Each point and arc at its true place first (#4559), and each run against its arcs.
        for run in runs {
            for p in run.pts() {
                frame.xyz(p)?;
            }
            for a in run.arcs() {
                frame.place(a.centre(), a.end_depth())?;
                let (end, depth) = a.point(1.0);
                frame.place(end, depth)?;
            }
            let specs: Vec<ArcSpec> = run.arcs().iter().map(|a| ArcSpec::of_fit(a, 0.0)).collect();
            let chords: Vec<(Point2, f64)> = run.pts().iter().map(|p| (p.at(), p.depth())).collect();
            entry_arcs::polyline_fits(&specs, &chords).map_err(finish_reason)?;
        }
        let begin = self.b.as_ref().map_or(0, PathBuilder::moves_len);
        let rate = self.f.cut();
        for run in runs {
            let first = run.pts().first().ok_or(EmitRefusal::new(STEP_OFF_TOOL))?;
            self.expect_down(frame.xyz(first)?)?;
            for a in run.arcs() {
                let b = self.b.as_mut().ok_or(EmitRefusal::new(STEP_OFF_TOOL))?;
                entry_arcs::push(b, &ArcSpec::of_fit(a, frame.z0), rate).map_err(finish_reason)?;
            }
        }
        let end = self.b.as_ref().map_or(0, PathBuilder::moves_len);
        self.out.finish_moves.push(begin..end);
        self.out.finishes = self.out.finishes.saturating_add(1);
        Ok(())
    }
}
