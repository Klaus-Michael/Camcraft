//! Cutter compensation (In control, Wear) of the V2 2D Contour (#7779):
//! the straight lead of the finish stage, and the span over each lap that
//! the old planner's room law proves (`contour_comp::push_span`). Cutter
//! compensation starts and cancels on a linear move (RS-274, ISO 6983).
//! Provenance: our own design record `docs/decisions/7779-v2-contour-comp.md`.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use camcraft_pathkernel::finish::{FinishLap, LeadIn, LeadKind};
use camcraft_pathkernel::verdict::Refusal;
use camcraft_pathkernel::recipe_contour::ContourArcs;

use super::super::contour_comp::{SpanCtx, door, push_span, wanted};
use super::super::contour_params::{ContourParams, Lead};
use super::super::face::GenError;
use super::{parts, refuse};

/// The lead of the V2 lap (#8182): the Arc lead (radius), the straight
/// lead square to the wall (length; the Perpendicular lead), the straight
/// lead along the wall (length; the Linear lead), the half circle (radius;
/// the Tangential lead), or none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum LapLead {
    Arc(f64),
    Line(f64),
    Along(f64),
    Half(f64),
    Plunge,
}

impl LapLead {
    /// The radius of a round lead, or the length of a straight one; 0 for none.
    pub(super) fn size(self) -> f64 {
        match self {
            Self::Arc(v) | Self::Line(v) | Self::Along(v) | Self::Half(v) => v,
            Self::Plunge => 0.0,
        }
    }

    /// The kernel's lead in of this lead.
    pub(super) fn lead_in(self) -> Result<LeadIn, Refusal> {
        match self {
            Self::Arc(r) => LeadIn::new(LeadKind::Arc, r, std::f64::consts::FRAC_PI_2),
            Self::Line(l) => LeadIn::line(l),
            Self::Along(l) => LeadIn::along(l),
            Self::Half(r) => LeadIn::half(r),
            Self::Plunge => Ok(LeadIn::plunge()),
        }
    }

    /// The name of the lead in a refusal.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Arc(_) => "the Arc lead",
            Self::Line(_) => "the Perpendicular lead",
            Self::Along(_) => "the Linear lead",
            Self::Half(_) => "the Tangential lead",
            Self::Plunge => "no lead",
        }
    }
}

/// The length of the straight lead when `cp` asks the control to
/// compensate; none for In computer. The door of the old planner refuses
/// by name each lead that cannot carry G41/G42 and each option that a span
/// does not ride; the finish stage plans the Perpendicular lead only.
pub(super) fn line_lead(cp: &ContourParams) -> Result<Option<f64>, GenError> {
    if !wanted(cp) {
        return Ok(None);
    }
    door(cp)?;
    match cp.lead {
        Lead::Perpendicular { length } => Ok(Some(length)),
        _ => Err(refuse("plans compensation with the Perpendicular lead only")),
    }
}

/// The moves of one lap with straight leads, and its span: the lead in,
/// the half edge to the first corner, the fitted lap, the half edge back
/// to the seam and the lead out. `push_span` proves the span (straight
/// leads of at least the tool radius, the seam square to a straight cut,
/// the room law of the part contour) or refuses it by name.
pub(super) fn span(b: &mut PathBuilder, lap: &FinishLap, run: &ContourArcs, z: f64, cp: &ContourParams, prog: &Region) -> Result<(), GenError> {
    let pts = lap.lap();
    let n = pts.len();
    let ends = (lap.lead_in().last(), pts.get(1), n.checked_sub(1).and_then(|k| pts.get(k)), lap.lead_out().last());
    let (Some(&seam), Some(&corner), Some(&back), Some(&(out, lift))) = ends else {
        return Err(refuse("found no straight lead or lap to compensate"));
    };
    let lf = cp.links.approach.lead_feed(cp.feed);
    let line = |b: &mut PathBuilder, q: Point2, rise: f64, f: f64| b.push(MoveKind::Feed, Point3::new(q.x, q.y, z + rise), Some(f));
    let first = b.moves_len();
    line(b, seam, 0.0, lf);
    line(b, corner, 0.0, cp.feed);
    parts(b, &run.lap, z, cp.feed);
    line(b, back, 0.0, cp.feed);
    line(b, out, lift, lf);
    let last = b.moves_len().saturating_sub(1);
    push_span(b, &SpanCtx { prog, p: cp, picked: None }, first, last)
}

/// The moves of one lap with straight leads or none, In computer (#8182):
/// the lead in, the half edge to the first corner, the fitted lap, the half
/// edge back to the seam and the lead out, each line that has a length;
/// the leads at the lead feed `lf` (#8310).
pub(super) fn lines(b: &mut PathBuilder, lap: &FinishLap, run: &ContourArcs, z: f64, (feed, lf): (f64, f64)) -> Result<(), GenError> {
    let pts = lap.lap();
    let n = pts.len();
    let ends = (lap.lead_in().last(), pts.get(1), n.checked_sub(1).and_then(|k| pts.get(k)), lap.lead_out().last());
    let (Some(&seam), Some(&corner), Some(&back), Some(&(out, lift))) = ends else {
        return Err(refuse("found no lead or lap to program"));
    };
    let line = |b: &mut PathBuilder, q: Point2, rise: f64, f: f64| {
        let (at, to) = (b.at(), Point3::new(q.x, q.y, z + rise));
        if (to.x - at.x).hypot(to.y - at.y) > 0.0 || to.z != at.z {
            b.push(MoveKind::Feed, to, Some(f));
        }
    };
    line(b, seam, 0.0, lf);
    line(b, corner, 0.0, feed);
    parts(b, &run.lap, z, feed);
    line(b, back, 0.0, feed);
    line(b, out, lift, lf);
    Ok(())
}
