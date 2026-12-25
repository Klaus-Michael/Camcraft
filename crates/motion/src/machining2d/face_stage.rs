//! The staging and approach heights of the facer (#6549): when a stepdown
//! with no Top Z stages from the stock top, and where the plunge to a
//! level stops being a rapid. Provenance: the usual facing practice of
//! public machining handbooks (stepped depth cuts, rapid to a feed
//! height over the material); our own model.

use super::face::{FaceParams, GenError, MAX_PASSES, pass_budget};
#[path = "face_v2.rs"] pub(super) mod face_v2; // #4885: Face on the V2 path planner
use super::levels::stock_over;
use crate::cl::{MoveKind, PathBuilder};
use crate::geometry::Point3;

// Match the separation margin used by `ring_zig` for surviving post
// rounding. Four-decimal inch words are 0.00254 mm per axis. The margin
// exceeds a whole rounding cell, even when the working frame is tilted.
const MIN_LEVEL_GAP: f64 = 0.01;
const STEP_ROUNDOFF: f64 = 1e-12;
/// The largest share of the stepdown that the last bite takes over it (#8211).
const MAX_REST_SHARE: f64 = 0.02;

const FIRST_LEVEL_CLEARANCE: &str = "clearance plane not above the first cut level";

/// Bound the first bite by the material top and every later bite by the
/// preceding cut. The validated explicit Top Z is the bound if stock is
/// unknown. With stock above Top Z, retain the first cut at Top Z only
/// when that bite fits the stepdown (#2004).
pub(super) fn levels(p: &FaceParams) -> Result<Vec<f64>, GenError> {
    let Some(step) = p.stepdown else {
        if p.clearance_z <= p.cut_z {
            return Err(GenError::Invalid(FIRST_LEVEL_CLEARANCE.into()));
        }
        return Ok(vec![p.cut_z]);
    };
    let material = match (p.top_z, p.stock_top) {
        (Some(top), Some(stock)) => top.max(stock),
        (Some(top), None) | (None, Some(top)) => top,
        (None, None) => return Err(GenError::Invalid("Face stepdown needs a stock top or an explicit Top Z".into())),
    };
    let span = material - p.cut_z;
    if !span.is_finite() {
        return Err(GenError::Invalid("Face stepdown material span must be finite".into()));
    }
    pass_budget("stepdown", span.max(0.0), step)?;
    // Stock over Top Z by rounding only (a tilted frame's corner) is no stock.
    let mut z = if let Some(top) = p.top_z.filter(|&top| stock_over(top, Some(material), 1e-9 * top.abs().max(1.0))) {
        if material - top - step > step * STEP_ROUNDOFF {
            return Err(GenError::Invalid("Face stock above Top Z exceeds the first stepdown".into()));
        }
        top
    } else {
        next_level(material, p.cut_z, step)?
    };
    if p.clearance_z <= z {
        return Err(GenError::Invalid(FIRST_LEVEL_CLEARANCE.into()));
    }
    if p.clearance_z < material {
        return Err(GenError::Invalid("Face clearance plane below the staged material top".into()));
    }
    check_level_gap(p.clearance_z, z)?;
    let mut zs = Vec::new();
    for _ in 0..MAX_PASSES as usize {
        zs.push(z);
        if z == p.cut_z {
            return Ok(zs);
        }
        let next = next_level(z, p.cut_z, step)?;
        check_level_gap(z, next)?;
        z = next;
    }
    Err(GenError::Invalid("Face stepdown needs too many passes".into()))
}

fn next_level(z: f64, bottom: f64, step: f64) -> Result<f64, GenError> {
    // A rest under the post gap after this step goes into the last bite
    // (#8211): an f32 part top a little under a stated stock size leaves
    // about 2e-7 mm, which no level can take. The bite then exceeds the
    // stepdown by that rest only, and by at most 2% of the stepdown: with
    // a fine stepdown a larger rest is still refused by name.
    let rest = z - bottom - step;
    if rest <= step * STEP_ROUNDOFF || (rest < MIN_LEVEL_GAP && rest <= step * MAX_REST_SHARE) {
        return Ok(bottom);
    }
    let next = z - step;
    let bite = z - next;
    // Allow ordinary subtraction roundoff relative to the requested bite,
    // while refusing a rung that stalls or jumps at a large absolute Z.
    if !next.is_finite() || bite <= 0.0 || bite - step > step * STEP_ROUNDOFF {
        return Err(GenError::Invalid("Face stepdown cannot advance by the requested depth at this Z".into()));
    }
    Ok(next)
}

fn check_level_gap(upper: f64, lower: f64) -> Result<(), GenError> {
    if upper - lower < MIN_LEVEL_GAP {
        return Err(GenError::Invalid("Face levels are too close to post as distinct heights".into()));
    }
    Ok(())
}

/// Where the plunge to level `z` stops being a rapid (#6549): the plunge
/// height over the material the tool meets. That is the level above when
/// it was cut (no keep-out can have spared a column of it), else the
/// stock top; with neither known, the clearance plane - the whole drop
/// at plunge feed, as before. Never above the clearance plane.
pub(super) fn feed_stop(p: &FaceParams, z: f64, above: Option<f64>) -> f64 {
    let mat = match (above, p.stock_top) {
        (Some(a), Some(t)) => a.min(t),
        (Some(a), None) => a,
        (None, Some(t)) => t,
        (None, None) => return p.clearance_z,
    };
    (mat.max(z) + crate::approach::DEFAULT_PLUNGE_HEIGHT).min(p.clearance_z)
}

/// The facer's link from where the path stands to `to` on the cut
/// level: up to the clearance plane, across at it, and down at the
/// plunge feed - the level-to-level lift, used across a bridged hole.
/// The rapid down stops at `stop` (the feed height) when that is under
/// the clearance plane (#6549). A path that stands at `to` gets no link
/// (#3527: a level entered past its blocked first rows).
pub(super) fn link(b: &mut PathBuilder, to: Point3, p: &FaceParams, stop: f64) {
    let at = b.at();
    if at == to {
        return;
    }
    b.push(MoveKind::Rapid, Point3::new(at.x, at.y, p.clearance_z), None);
    b.push(MoveKind::Rapid, Point3::new(to.x, to.y, p.clearance_z), None);
    drop_to(b, to, p, stop);
}

/// The descent onto `to`: a rapid to `stop` when that is under the
/// clearance plane, then the plunge at plunge feed.
pub(super) fn drop_to(b: &mut PathBuilder, to: Point3, p: &FaceParams, stop: f64) {
    if stop < p.clearance_z {
        b.push(MoveKind::Rapid, Point3::new(to.x, to.y, stop), None);
    }
    b.push(MoveKind::Plunge, to, Some(p.plunge_feed));
}
