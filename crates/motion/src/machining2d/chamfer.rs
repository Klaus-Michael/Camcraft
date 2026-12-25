//! 2D chamfer: a cone-ruled ride along the picked edge (M2.4 B).
//!
//! Provenance: the chamfer mill's cut law is machine-tool handbook
//! geometry - a conical cutter whose tangent generatrix lies ON the
//! chamfer face. The face joins the point `width` back from the wall
//! (in the top plane) to the point `width * tan(angle)` down the wall;
//! a cone of half-angle from the axis `90 - angle` degrees, riding the
//! wall with its virtual tip at the corner, has exactly that surface.
//! The included angle across such a tool's cone is `180 - 2 * angle`
//! (a 90-degree chamfer mill for a 45-degree chamfer, the shop's own
//! catalog law). Written clean-room from that geometry, no vendor
//! material; the CL convention (moves carry TIP positions) is this
//! codebase's own, so the posted Z is the corner depth.
//! A positive tip offset (`minimum_cone_radius`) moves the cone axis
//! toward air and lowers the virtual tip so the selected band remains
//! tangent to that same face.
//!
//! The path is one closed circuit per picked loop at one constant Z -
//! `top_z - (minimum_cone_radius + width) * tan(angle_deg)`, the virtual
//! tip the moves carry. The authored edge-break depth remains
//! `width * tan(angle_deg)`. The zero-radius ride keeps its old path.
//! The congruence doors (the tool's cone, its reach) stand in the
//! app's dispatch where the Tool is visible; here the law is stated
//! on the face alone. Prime Directive: refused before cut, never
//! approximated.

use crate::cl::{EdgeBreak, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::path_picks::PathPicks;

use super::arcs::{ARC_FIT_TOL, fit_arcs_sided};
use super::trace_picks::seat_closed_rings;
use super::face::GenError;
use super::levels::{Motion, run_level_walks};

/// One chamfer ride's numbers. `top_z` is the plane the chamfer's wide
/// end opens in (the picked edge's top); both the authored break depth
/// and virtual cone-tip depth follow from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChamferParams {
    /// Horizontal extent of the chamfer face in the top plane.
    pub width: f64,
    /// The face's angle from that plane, degrees in (0, 90).
    pub angle_deg: f64,
    /// Inner radius of the selected cone band, measured from its axis.
    pub minimum_cone_radius: f64,
    pub clearance_z: f64,
    /// Hop plane; validated at or above `top_z`, never the corner -
    /// between the corner and the top the wall still stands.
    pub retract_z: Option<f64>,
    pub top_z: f64,
    pub feed: f64,
    pub plunge_feed: f64,
    /// Climb milling under M3 (#1555): the material stays on the RIGHT
    /// of travel - a boss edge rides clockwise, a bore edge
    /// counter-clockwise; conventional reverses each loop.
    pub climb: bool,
    /// The picked region is a bore's air (Side Inside), not the part's
    /// material: which side of each boundary the operation selected.
    /// False is the generator's Outside law for both Auto and Outside.
    pub inside: bool,
}

impl ChamferParams {
    pub(super) fn validate(&self) -> Result<(), GenError> {
        let mut finite = [
            self.width,
            self.angle_deg,
            self.clearance_z,
            self.top_z,
            self.feed,
            self.plunge_feed,
        ]
        .into_iter()
        .all(f64::is_finite);
        finite &= self.retract_z.is_none_or(f64::is_finite);
        if !finite {
            return Err(GenError::Invalid("parameters must be finite".into()));
        }
        if self.width <= 0.0 {
            return Err(GenError::Invalid("chamfer width must be positive".into()));
        }
        if !self.minimum_cone_radius.is_finite() {
            return Err(GenError::Invalid(
                "tip offset must be finite".into(),
            ));
        }
        if self.minimum_cone_radius < 0.0 {
            return Err(GenError::Invalid(
                "tip offset must be non-negative".into(),
            ));
        }
        if !(0.0..90.0).contains(&self.angle_deg) {
            return Err(GenError::Invalid(
                "chamfer angle must be between 0 and 90 degrees".into(),
            ));
        }
        if self.feed <= 0.0 || self.plunge_feed <= 0.0 {
            return Err(GenError::Invalid("feeds must be positive".into()));
        }
        if self.clearance_z < self.top_z {
            return Err(GenError::Invalid("clearance plane below the chamfer's top plane".into()));
        }
        if self.retract_z.is_some_and(|rz| rz < self.top_z) {
            return Err(GenError::Invalid("retract plane sits inside the material".into()));
        }
        Ok(())
    }

    /// The depth of the authored edge break.
    #[must_use]
    pub fn break_depth(&self) -> f64 {
        if self.minimum_cone_radius == 0.0 {
            // Preserve the legacy subtraction and its rounding in EdgeBreak
            // metadata and the open-wall probes, not just in move positions.
            self.top_z - self.tip_z()
        } else {
            self.width * self.angle_deg.to_radians().tan()
        }
    }

    /// The lower edge of the authored chamfer, on the selected wall.
    #[must_use]
    pub fn corner_z(&self) -> f64 {
        if self.minimum_cone_radius == 0.0 {
            self.tip_z()
        } else {
            self.top_z - self.break_depth()
        }
    }

    /// The virtual cone tip that the CL move carries.
    #[must_use]
    pub fn tip_z(&self) -> f64 {
        self.top_z
            - (self.minimum_cone_radius + self.width)
                * self.angle_deg.to_radians().tan()
    }
}

/// Chamfer every loop of the picked region: one circuit per loop, in
/// `|area|` order for determinism (trace's ordering law), at the virtual
/// cone-tip depth. A positive radius offsets the ride on the selected
/// air side; zero takes the old path without an offset call.
pub fn chamfer(region: &crate::geo2d::Region, p: &ChamferParams) -> Result<Toolpath, GenError> {
    chamfer_with_tolerance(region, p, ARC_FIT_TOL)
}

/// Chamfer a closed region using the operation's tolerance for fitting circular feed moves.
pub fn chamfer_with_tolerance(
    region: &crate::geo2d::Region,
    p: &ChamferParams,
    tolerance: f64,
) -> Result<Toolpath, GenError> {
    chamfer_picked(region, p, tolerance, &PathPicks::default(), 0.0)
}

/// Chamfer closed model boundaries under start and exit picks. The whole
/// loop still runs in its original direction. A picked pass requires a zero
/// tip offset so the authored edge is also the line on which the tool tip runs.
/// `reach` is the maximum distance in mm from a pick to the chamfer line.
pub fn chamfer_picked(
    region: &Region,
    p: &ChamferParams,
    tolerance: f64,
    picks: &PathPicks,
    reach: f64,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    if let Some(why) = picks.refusal() {
        return Err(GenError::Invalid(why));
    }
    if !picks.is_empty() && p.minimum_cone_radius != 0.0 {
        return Err(GenError::Invalid(
            "2D Chamfer: start and exit points require a zero tip offset".into(),
        ));
    }
    if region.is_empty() {
        return Err(GenError::Empty("empty chamfer region".into()));
    }
    let mut loops: Vec<&Loop> = region.loops().iter().collect();
    loops.sort_by(|x, y| y.area().abs().total_cmp(&x.area().abs()));
    let z = p.tip_z();
    if !z.is_finite() {
        return Err(GenError::Invalid("virtual cone tip left the finite horizon".into()));
    }
    let mut original: Vec<Vec<Point2>> = Vec::with_capacity(loops.len());
    for l in &loops {
        // A stored loop keeps its region on the left: the material for a
        // boss edge (climb reverses it), the bore's air for an Inside
        // pick (climb keeps it) - material right of travel either way.
        let mut pass: Vec<Point2> = super::ring::walked(l.points(), p.climb == p.inside, false);
        if let Some(&start) = pass.first() {
            pass.push(start);
        }
        original.push(pass);
    }
    // The stretches the edge break is declared on: the whole selected
    // loops, unless the tip offset skips a span of them.
    let mut break_edges: Vec<Vec<Point2>> = original.clone();
    let mut notes: Vec<String> = Vec::new();
    let passes = if !picks.is_empty() {
        let rings = original.iter().map(|pass| {
            pass.iter().take(pass.len().saturating_sub(1)).copied().collect()
        }).collect();
        seat_closed_rings(rings, picks, reach, "2D Chamfer", "chamfer")?
    } else if p.minimum_cone_radius == 0.0 {
        original.clone()
    } else {
        let distance = if p.inside {
            -p.minimum_cone_radius
        } else {
            p.minimum_cone_radius
        };
        let offset = region.offset(distance).map_err(|e| {
            GenError::Invalid(format!(
                "the tip offset of {} mm failed: {e}",
                p.minimum_cone_radius
            ))
        })?;
        if offset.is_empty() || offset.loops().len() != loops.len() {
            return Err(GenError::Invalid(format!(
                "the tip offset of {} mm folds, disappears, or changes the selected loop count; pick a smaller offset or a gentler boundary",
                p.minimum_cone_radius
            )));
        }
        // Loop count alone misses a narrow branch (or inlet) disappearing
        // while its parent loop survives. Undo the offset with sharp joins:
        // this restores ordinary inset corners without rounding them away.
        // Every span of every original boundary must survive that round trip.
        // Two round-join flattenings (5 um each) and the micron lattice are
        // the only allowance; the chamfer width must never hide a lost span.
        let restored = offset.offset_sharp(-distance)?;
        let restored_edges: Vec<Vec<Point2>> = restored
            .loops()
            .iter()
            .map(|l| {
                let mut edge = l.points().to_vec();
                if let Some(&first) = edge.first() {
                    edge.push(first);
                }
                edge
            })
            .collect();
        let surviving = Region::sweep(&restored_edges, 0.011)?;
        // A span that the round trip loses is one the cone cannot reach at
        // its tip offset (#5621): the ride skips it, the edge break is
        // declared on the kept stretches only, and each skipped stretch is
        // named. Nothing kept at all is still refused.
        let mut kept: Vec<Vec<Point2>> = Vec::new();
        for edge in &original {
            for lost in seam_joined(surviving.clip_polyline(edge, false)?) {
                notes.push(skipped_note(p.minimum_cone_radius, &lost));
            }
            kept.extend(seam_joined(surviving.clip_polyline(edge, true)?));
        }
        if kept.is_empty() {
            return Err(GenError::Invalid(format!(
                "the tip offset of {} mm loses a selected boundary span; pick a smaller offset or a gentler boundary",
                p.minimum_cone_radius
            )));
        }
        if !notes.is_empty() {
            break_edges = kept;
        }
        let mut shifted: Vec<&Loop> = offset.loops().iter().collect();
        shifted.sort_by(|x, y| y.area().abs().total_cmp(&x.area().abs()));
        shifted
            .iter()
            .map(|l| {
                let mut pass: Vec<Point2> =
                    super::ring::walked(l.points(), p.climb == p.inside, false);
                if let Some(&start) = pass.first() {
                    pass.push(start);
                }
                pass
            })
            .collect()
    };

    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    // The one level the ride owns: not a ladder - the cone's
    // generatrix meets the wall at exactly one depth.
    let motion = ride_motion(p);
    let fit_tolerance = tolerance.min(ARC_FIT_TOL);
    let walks: Vec<_> = passes.iter()
        .map(|pass| fit_arcs_sided(pass, fit_tolerance, Some(p.climb)))
        .collect();
    run_level_walks(&mut b, &passes, &[z], &motion, Some(&walks), None, None);
    let cur = b.at();
    b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, p.clearance_z), None);

    let mut path = b.finish();
    if !path.all_finite() {
        return Err(GenError::Invalid("path left the finite horizon".into()));
    }
    // The break this ride was asked to cut (#303): each picked loop at
    // the top plane, the face's depth and slope from the two authored
    // numbers - never read back off the moves, so the sim judges the
    // ride against the promise.
    let slope = p.angle_deg.to_radians().tan();
    path.notes = notes;
    path.breaks = break_edges
        .iter()
        .map(|pass| EdgeBreak {
            edge: pass.iter().map(|q| Point3::new(q.x, q.y, p.top_z)).collect(),
            depth: p.break_depth(),
            slope,
            volume: None,
        })
        .filter(EdgeBreak::is_sane)
        .collect();
    Ok(path)
}

/// The ride's heights (#7442): the first entry rapids to the hop plane and
/// feeds only from there. With no retract plane that plane is clearance.
pub(super) fn ride_motion(p: &ChamferParams) -> Motion {
    Motion::new(p.clearance_z, p.retract_z, p.feed, p.plunge_feed)
        .with_top(p.retract_z.unwrap_or(p.clearance_z))
}

/// Join the first and last stretch of a closed loop's clip when they meet
/// at the loop's seam, so that one stretch is never split in two there.
fn seam_joined(mut stretches: Vec<Vec<Point2>>) -> Vec<Vec<Point2>> {
    if stretches.len() >= 2 {
        let joins = match (stretches.last().and_then(|s| s.last()), stretches[0].first()) {
            (Some(end), Some(start)) => (end.x - start.x).hypot(end.y - start.y) < 1e-9,
            _ => false,
        };
        if joins {
            let first = stretches.remove(0);
            if let Some(last) = stretches.last_mut() {
                last.extend(first.into_iter().skip(1));
            }
        }
    }
    stretches
}

/// The note that names one skipped stretch of a selected boundary.
fn skipped_note(offset: f64, lost: &[Point2]) -> String {
    let length: f64 = lost.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
    let (a, b) = match (lost.first(), lost.last()) {
        (Some(a), Some(b)) => (*a, *b),
        _ => (Point2::new(0.0, 0.0), Point2::new(0.0, 0.0)),
    };
    format!(
        "2D Chamfer: the tip offset of {offset} mm skips {length:.3} mm of the selected boundary from X{:.3} Y{:.3} to X{:.3} Y{:.3} (no room for the cone there); pick a smaller tip offset or a wider boundary to cut it",
        a.x, a.y, b.x, b.y
    )
}
