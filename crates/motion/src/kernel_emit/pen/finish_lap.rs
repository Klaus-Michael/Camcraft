//! The finish lap of a plan as G2/G3 moves (#7613, #4895 step a7 and the fit stage): each arc of each run is one move at the cut feed, checked against the kernel arc and the proved points it replaces (`entry_arcs`); each line part of a straight run (#7800) is one G1 move, checked against the proved points it replaces.
//! Provenance: circular and linear interpolation G2/G3/G1 of RS-274 / ISO 6983 (an arc in XY with Z linear in the sweep); our own decisions `docs/decisions/7613-plan-finish-step.md` and `docs/decisions/7800-v2-finish-line-parts.md`.

use super::super::entry_arcs::{self, ArcSpec, ENTRY_FIT_TOL};
use super::super::{ENTRY_ARC_CHORD, EmitRefusal, FINISH_ARC_CHORD, FINISH_ARC_FIT, FINISH_LINE_FIT, STEP_OFF_TOOL};
use super::{Frame, Pen};
use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use camcraft_pathkernel::KERNEL_TOL;
use camcraft_pathkernel::fit::FitPart;
use camcraft_pathkernel::plan::{FinishRun, FinishStep};

/// The finish refusal of an entry-arc check failure: the fit bound or the
/// straight move, each by its own name.
fn finish_reason(r: &'static str) -> EmitRefusal {
    EmitRefusal::new(if r == ENTRY_ARC_CHORD { FINISH_ARC_CHORD } else { FINISH_ARC_FIT })
}

/// The distance in the plane from `q` to the segment `a`-`b`.
fn to_segment(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - t * dx).hypot(q.y - a.y - t * dy)
}

/// The proved points of `run` against its parts. A run of arcs only is
/// checked as before #7800: each point along the arcs within the fit
/// tolerance. A run with a line part is split at the end of each part (a
/// part of `fit::fit_lap` ends on a point of the run): the points of an arc
/// part along that arc, the points of a line part on that line, each within
/// the fit tolerance; a part that ends on no point of the run is refused
/// by the name of its kind (`FINISH_ARC_FIT` or `FINISH_LINE_FIT`), and so
/// are points after the end of the last part.
fn run_fits(run: &FinishRun) -> Result<(), EmitRefusal> {
    let chords: Vec<(Point2, f64)> = run.pts().iter().map(|p| (p.at(), p.depth())).collect();
    if run.parts().iter().all(|p| !p.is_line()) {
        let specs: Vec<ArcSpec> = run.parts().iter().filter_map(FitPart::arc).map(|a| ArcSpec::of_fit(&a, 0.0)).collect();
        return entry_arcs::polyline_fits(&specs, &chords).map_err(finish_reason);
    }
    let mut i = 0_usize;
    for part in run.parts() {
        let end = part.to();
        let off_fit = EmitRefusal::new(if part.is_line() { FINISH_LINE_FIT } else { FINISH_ARC_FIT });
        let j = (i + 1..chords.len()).find(|&j| (chords[j].0.x - end.x).hypot(chords[j].0.y - end.y) <= KERNEL_TOL).ok_or(off_fit)?;
        let span = chords.get(i..=j).ok_or(off_fit)?;
        match *part {
            FitPart::Arc(a) => entry_arcs::polyline_fits(&[ArcSpec::of_fit(&a, 0.0)], span).map_err(finish_reason)?,
            FitPart::Line(a, b) => {
                let off = |q: &(Point2, f64)| to_segment(q.0, a, b);
                if span.iter().map(off).any(|d| !d.is_finite() || d > ENTRY_FIT_TOL) {
                    return Err(EmitRefusal::new(FINISH_LINE_FIT));
                }
            }
        }
        i = j;
    }
    let last = run.parts().last().map_or(FINISH_LINE_FIT, |p| if p.is_line() { FINISH_LINE_FIT } else { FINISH_ARC_FIT });
    if i + 1 == chords.len() { Ok(()) } else { Err(EmitRefusal::new(last)) }
}

/// Each point and each part end of `run` at its true place (#4559).
fn placed(frame: Frame, run: &FinishRun) -> Result<(), EmitRefusal> {
    for p in run.pts() {
        frame.xyz(p)?;
    }
    let flat = run.pts().first().map_or(0.0, |p| p.depth());
    for part in run.parts() {
        match *part {
            FitPart::Arc(a) => {
                frame.place(a.centre(), a.end_depth())?;
                let (end, depth) = a.point(1.0);
                frame.place(end, depth)?;
            }
            FitPart::Line(_, to) => {
                frame.place(to, flat)?;
            }
        }
    }
    Ok(())
}

impl Pen {
    /// One finish lap, from where the tool stands: the lead in, the lap and
    /// the lead out, each run checked first (its proved points run along
    /// its parts within the fit tolerance) and then written as one G2/G3
    /// move for each arc and one G1 move for each line part, at the cut
    /// feed. A run that does not start where the tool stands is refused
    /// (`STEP_OFF_TOOL`, `STEP_NOT_DOWN`). The moves are written only for a
    /// lap that passed each check of its runs.
    pub(in super::super) fn finish_lap(&mut self, f: &FinishStep) -> Result<(), EmitRefusal> {
        let frame = self.frame()?;
        let runs = [f.lead_in(), f.lap(), f.lead_out()];
        for run in runs {
            placed(frame, run)?;
            run_fits(run)?;
        }
        let begin = self.b.as_ref().map_or(0, PathBuilder::moves_len);
        let rate = self.f.cut();
        for run in runs {
            let first = run.pts().first().ok_or(EmitRefusal::new(STEP_OFF_TOOL))?;
            self.expect_down(frame.xyz(first)?)?;
            let flat = first.depth();
            for part in run.parts() {
                let b = self.b.as_mut().ok_or(EmitRefusal::new(STEP_OFF_TOOL))?;
                match *part {
                    FitPart::Arc(a) => entry_arcs::push(b, &ArcSpec::of_fit(&a, frame.z0), rate).map_err(finish_reason)?,
                    FitPart::Line(_, to) => b.push(MoveKind::Feed, frame.place(to, flat)?, Some(rate)),
                }
            }
        }
        let end = self.b.as_ref().map_or(0, PathBuilder::moves_len);
        self.out.finish_moves.push(begin..end);
        self.out.finishes = self.out.finishes.saturating_add(1);
        Ok(())
    }
}
