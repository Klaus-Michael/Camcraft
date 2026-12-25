//! Thin-wall / open-bay adaptive dispatch and open-side air-plan helpers
//! extracted from [`super::pocket_hsm`] to keep both files concise.
//!
//! Provenance: clean-room thin-wall dispatch (#17) and open-side air entry
//! (#1950; Held 1991). No vendor material consulted.

use crate::geo2d::{Loop, Point2, Region};

use super::adaptive::{
    AdaptivePlan, AdaptiveSpec, ThinOutcome, ThinWallPolicy, boundary_dist, first_crossing, plan_from_air, plan_thin_aware,
};
use super::face::GenError;
use super::pocket::PocketParams;
use super::pocket_hsm::{EntryRoom, HSM_REST_MAX, HsmPlanned, over_budget};

/// The triangle whose centroid is `c` and whose inscribed circle has
/// radius `inr`: `dive_room` finds exactly `c` in it.
pub(super) fn triangle_about(c: Point2, inr: f64) -> Result<Region, GenError> {
    let pts = (0..3)
        .map(|k| {
            let a = std::f64::consts::FRAC_PI_2 + k as f64 * std::f64::consts::TAU / 3.0;
            Point2::new(c.x + 2.0 * inr * a.cos(), c.y + 2.0 * inr * a.sin())
        })
        .collect();
    Ok(Region::new(vec![Loop::new(pts)?])?)
}

/// Issue #1950: the gap (mm) between the stock and the tool's disc at an
/// air entry - the plunge touches no stock.
const AIR_ENTRY_GAP: f64 = 0.005;

/// Issue #1950: is the tool's disc of radius `r` about `e` fully in the
/// air outside `stock` (the stock outline, a prism in Z), with
/// [`AIR_ENTRY_GAP`] to spare? A plunge there from the clearance plane
/// meets no stock at any height. `false` for a non-finite point.
pub(crate) fn in_air(stock: &Region, e: Point2, r: f64) -> bool {
    e.x.is_finite() && e.y.is_finite() && !stock.is_empty() && !stock.contains(e) && boundary_dist(stock, e) >= r + AIR_ENTRY_GAP
}

/// Issue #1950: the piece `comp` planned from the air outside `stock` -
/// its plan and the stock-clipped area it cuts, or why it is over the
/// load bound; `None` where no stock is given or the piece has no air
/// side (the growth spiral plans it).
pub(super) type AirPlanned = Option<Result<(AdaptivePlan, f64), String>>;

pub(super) fn air_plan(reach: &Region, comp: &Region, spec: &AdaptiveSpec, stock: Option<&Region>) -> Result<AirPlanned, GenError> {
    let Some(st) = stock.filter(|s| !s.is_empty()) else { return Ok(None) };
    let mat = reach.intersect(st)?;
    let Some(air) = plan_from_air(&mat, st, comp, spec)? else { return Ok(None) };
    Ok(Some(match air.over {
        Some(why) => Err(format!("cut from the air {why}")),
        None => {
            let mut pl = air.plan;
            pl.notes.push(format!(
                "adaptive: the air plan reads at most {:.1}% of D at ({:.2}, {:.2}) ({:.1}% at a run end; {:.2} deg under the bound; {} spiral and {} open fronts)",
                air.worst.0 * 100.0,
                air.worst.1.x,
                air.worst.1.y,
                air.ends.0 * 100.0,
                air.slack_deg,
                air.fronts.0,
                air.fronts.1
            ));
            Ok((pl, mat.area()))
        }
    }))
}

/// Attempt level-wide thin-wall / open-bay adaptive planning when `thin_stock`
/// is supplied and no explicit pre-drilled hole seat is active. Appends a named
/// decline note on any refusal/budget/post-check failure and returns `Ok(None)`
/// so `pocket_hsm` falls through to standard adaptive.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_thin_aware(
    center: &Region,
    p: &PocketParams,
    first: &AdaptiveSpec,
    st: &Region,
    air_only: bool,
    room: Option<EntryRoom>,
    wall_height_mm: Option<f64>,
    notes: &mut Vec<String>,
) -> Result<Option<HsmPlanned>, GenError> {
    let r = p.tool_diameter * 0.5;
    let height_mm = wall_height_mm.unwrap_or_else(|| (p.top_z - p.bottom_z).max(p.stepdown).max(0.0));
    let thin_res = match plan_thin_aware(center, st, first, height_mm, ThinWallPolicy::default()) {
        Ok(outcome) => outcome,
        Err(GenError::Cancelled) => return Err(GenError::Cancelled),
        Err(e) => ThinOutcome::Declined(format!("planner error: {e}")),
    };
    match thin_res {
        ThinOutcome::NotApplicable => Ok(None),
        ThinOutcome::Declined(why) => {
            notes.push(format!("adaptive: thin-wall plan declined ({why}) - standard adaptive used"));
            Ok(None)
        }
        ThinOutcome::Planned(tp) => {
            let reach = center.offset(r)?;
            let cut_area = reach.intersect(st)?.area();
            let rest_share = if cut_area > 0.0 { tp.plan.rest / cut_area } else { 0.0 };
            let levels = super::equal_steps::cut_levels_for(p.top_z, &p.links.approach, p.bottom_z, p.stepdown)?.len();
            let outside_ok = !air_only
                || tp
                    .plan
                    .passes
                    .first()
                    .and_then(|w| w.first())
                    .is_some_and(|&p0| in_air(st, p0, r));
            let decline = tp
                .plan
                .refused
                .clone()
                .or_else(|| (!outside_ok).then(|| "Pass starts at Outside requires starting in open air past stock edge".into()))
                .or_else(|| {
                    (rest_share > HSM_REST_MAX)
                        .then(|| format!("rest {:.1}% exceeds {:.1}% limit", rest_share * 100.0, HSM_REST_MAX * 100.0))
                })
                .or_else(|| first_crossing(&tp.plan.passes).map(|x| format!("path crosses itself at ({:.2}, {:.2})", x.x, x.y)))
                .or_else(|| over_budget(&tp.plan.travel, levels));
            if let Some(why) = decline {
                notes.push(format!("adaptive: thin-wall plan declined ({why}) - standard adaptive used"));
                return Ok(None);
            }
            let mut all_notes = std::mem::take(notes);
            all_notes.extend(tp.plan.notes);
            if let Some(band) = tp.recommended_band_mm
                && band + 1e-3 < p.stepdown
            {
                all_notes.push(format!(
                    "adaptive: thin-wall stiffness recommends Z height bands <= {band:.2} mm (stepdown is {:.2} mm)",
                    p.stepdown
                ));
            }
            Ok(Some((
                tp.plan.passes,
                all_notes,
                rest_share,
                room,
                tp.plan.joins,
                tp.plan.feed_scales,
                tp.plan.travel,
                None,
            )))
        }
    }
}
