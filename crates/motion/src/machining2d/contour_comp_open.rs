//! Control-side and wear cutter compensation on open contours (#5433):
//! the parameter door, wall-offset helper, and [`CompSpan`] builder for
//! sided open sketch chains, open contour boundaries, and picked open
//! edge runs.
//!
//! Provenance: RS-274 / ISO 6983 G41 / G42 / G40 startup and cancel
//! block rules and general machining-handbook practice for open-profile
//! cutter compensation (linear engage/cancel of at least one cutter
//! radius, perpendicular leads or tangent arcs preceded/followed by
//! straight extensions clear of the finished wall). Clean-room model;
//! no vendor material consulted.

use crate::cl::{CompSpan, MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::Link;

use super::arcs::{fit_arcs_sided, walk_tangent};
use super::contour::{ContourParams, Lead, air_side};
use super::contour_comp::{self, refused, refused_as, side_of, wanted, wear};
use super::contour_comp_open_geom::{open_corners, push_prog_lead_in, push_prog_lead_out, push_prog_walk};
use super::contour_comp_room as room;
use super::contour_run_offset::offset_run_side;
use super::face::GenError;
use super::ring::dist;

/// Resolved open-run cutter-centre ride, optional Control-mode wall contour, and notes.
pub(super) struct OpenRide {
    pub(super) ride: Vec<Point2>,
    pub(super) wall: Option<Vec<Point2>>,
    pub(super) notes: Vec<String>,
}

/// Build the programmed wall polyline at `leave` mm from `source` on
/// the cutter's side (`tool_left`), oriented in climb order (finished
/// material on its RIGHT, cutter on its LEFT).
pub fn open_wall_at_leave(source: &[Point2], leave: f64, tool_left: bool) -> Result<Vec<Point2>, GenError> {
    if source.len() < 2 {
        return Err(GenError::Empty("an open contour wall needs at least two points".into()));
    }
    if leave < -1e-9 {
        // #7434: an undersize wall stands on the material side of the
        // chain; that side's ride already runs in the wall's order.
        return offset_run_side(source, -leave, !tool_left)?.ok_or_else(|| {
            GenError::Invalid(format!(
                "the open contour's stock-to-leave offset of {leave:.3} mm folds onto itself - choose a smaller undersize or In computer"
            ))
        });
    }
    if leave <= 1e-9 {
        let mut wall = source.to_vec();
        if !tool_left {
            wall.reverse();
        }
        return Ok(wall);
    }
    let mut wall = offset_run_side(source, leave, tool_left)?.ok_or_else(|| {
        GenError::Invalid(format!(
            "the open contour's stock-to-leave offset of {leave:.3} mm folds onto itself - choose a smaller stock to leave or In computer"
        ))
    })?;
    wall.reverse();
    Ok(wall)
}

/// The parameter door for open-contour compensation: refuses invalid
/// leads, extensions, and incompatible links/entries by name before
/// geometry runs.
pub(super) fn door(p: &ContourParams) -> Result<(), GenError> {
    if !wanted(p) {
        return Ok(());
    }
    let r = p.tool_diameter * 0.5;
    let tol = p.tolerance.max(1e-6);
    let a = &p.links.approach;
    for (end, lead, ext) in [("in", p.lead, a.ext_in), ("out", p.lead_out_shape(), a.ext_out)] {
        check_end(p, end, lead, ext, r, tol)?;
    }
    if p.tab_count > 0 {
        return Err(refused_as(p, "does not ride tabs - a tab window has no lead to engage on"));
    }
    if p.blend_turns {
        return Err(refused_as(p, "does not ride corner blends - the control rounds the offset corners itself"));
    }
    if a.overlap > 0.0 {
        return Err(refused_as(p, "does not ride an overlap past the start - an open contour ends at its endpoint"));
    }
    if p.links.level == Link::KeepDown || p.links.pass == Link::KeepDown {
        return Err(refused_as(p, "needs Clearance or Retract links - a keep-down link engages the next cut without a lead"));
    }
    for (what, arm) in [("entry", Some(p.entry)), ("level transition", p.links.transition)] {
        if let Some(arm @ (Entry3D::Ramp | Entry3D::Helix)) = arm {
            let name = if arm == Entry3D::Ramp { "Ramp" } else { "Helix" };
            return Err(refused_as(
                p,
                format!(
                    "does not ride a {name} {what} - its descent runs before G41/G42 engages, \
                     so the register does not apply to it; pick the Plunge or Arc {what}, or Computer compensation"
                ),
            ));
        }
    }
    Ok(())
}

fn check_end(p: &ContourParams, end: &str, lead: Lead, ext: f64, r: f64, tol: f64) -> Result<(), GenError> {
    match lead {
        Lead::Perpendicular { length } | Lead::Linear { length } => {
            if !length.is_finite() || length + 1e-9 < r {
                return Err(refused_as(
                    p,
                    format!("needs a straight lead-{end} of at least the tool radius ({r:.3} mm) - the lead-{end} is {length:.3} mm"),
                ));
            }
        }
        Lead::Arc { radius } => {
            if !radius.is_finite() || radius <= tol {
                return Err(refused_as(p, format!("needs a positive arc lead-{end} radius")));
            }
            if !ext.is_finite() || ext <= 0.0 {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a straight lead-{end} or a straight lead-{end} extension of at least the tool radius ({r:.3} mm) - \
                         an arc lead-{end} alone cannot carry G41/G42"
                    ),
                ));
            }
            if ext + 1e-9 < r {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a straight lead-{end} extension of at least the tool radius ({r:.3} mm) - \
                         the lead-{end} extension is {ext:.3} mm"
                    ),
                ));
            }
        }
        Lead::Tangential { radius } => {
            if !radius.is_finite() || 2.0 * radius + 1e-9 < r {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a tangential lead-{end} diameter of at least the tool radius ({r:.3} mm) so the engage/cancel stands clear of the wall"
                    ),
                ));
            }
            if !ext.is_finite() || ext + 1e-9 < r {
                return Err(refused_as(
                    p,
                    format!(
                        "needs a straight lead-{end} extension of at least the tool radius ({r:.3} mm) - \
                         the lead-{end} extension is {ext:.3} mm"
                    ),
                ));
            }
        }
        Lead::None => {
            return Err(refused_as(
                p,
                format!(
                    "needs a straight lead-{end} of at least the tool radius ({r:.3} mm) - \
                     no lead-{end} cannot carry G41/G42"
                ),
            ));
        }
    }
    Ok(())
}

/// Record one open-contour [`CompSpan`] over the moves emitted at one
/// Z level (`lead_at..walk_at` lead-in, `walk_at..out_at` open cut,
/// `out_at..out_end` lead-out).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_span(
    b: &mut PathBuilder,
    p: &ContourParams,
    wall: Option<&[Point2]>,
    lead_at: usize,
    walk_at: usize,
    out_at: usize,
    out_end: usize,
) -> Result<(), GenError> {
    let r = p.tool_diameter * 0.5;
    let (first, last) = span_bounds(p, lead_at, walk_at, out_at, out_end)?;
    let moves = b.moves();
    let (Some(&m_in), Some(&m_out)) = (moves.get(first), moves.get(last)) else {
        return Err(refused_as(p, "found no lead-in or lead-out move to engage on"));
    };
    if first >= last || m_in.arc.is_some() || m_out.arc.is_some() {
        return Err(refused_as(p, "needs straight lead moves to engage and cancel on"));
    }
    let xy = |q: Point3| Point2::new(q.x, q.y);
    let s_c = xy(moves[walk_at].from);
    let e_c = xy(moves[out_at - 1].to);
    let z = m_in.to.z;
    for (end, m) in [("in", m_in), ("out", m_out)] {
        let len = dist(xy(m.from), xy(m.to));
        if len + 1e-9 < r {
            return Err(refused_as(
                p,
                format!(
                    "needs a straight lead-{end} of at least the tool radius ({r:.3} mm) at ({:.3}, {:.3}) - got {len:.3} mm",
                    s_c.x, s_c.y
                ),
            ));
        }
    }
    if moves[first..=last]
        .iter()
        .any(|m| (m.from.z - z).abs() > 1e-9 || (m.to.z - z).abs() > 1e-9 || m.kind != MoveKind::Feed)
    {
        return Err(refused_as(p, "needs one planar feed walk between its leads"));
    }
    if wear(p) {
        let programmed = moves[first..=last].to_vec();
        let span = CompSpan { side: side_of(p), radius: r, wear: true, first, last, programmed };
        if !span.is_sane(moves) {
            return Err(refused_as(p, format!("could not chain its centre walk at ({:.3}, {:.3})", s_c.x, s_c.y)));
        }
        b.push_comp(span);
        return Ok(());
    }
    let Some(wall_climb) = wall else {
        return Err(refused("needs a sided part contour for an open chain - choose Wear or In computer"));
    };
    let wall_poly: Vec<Point2> = if p.climb {
        wall_climb.to_vec()
    } else {
        wall_climb.iter().copied().rev().collect()
    };
    if wall_poly.len() < 2 {
        return Err(refused("needs an open wall contour of at least two points"));
    }
    open_corners(&wall_poly, p)?;
    let prog_walk = fit_arcs_sided(&wall_poly, p.tolerance, Some(p.climb));
    room::arcs(&prog_walk, wall_poly[0], p)?;

    let (s_p, e_p) = (wall_poly[0], wall_poly[wall_poly.len() - 1]);
    let (t0, t1) = (walk_tangent(&prog_walk, &wall_poly, true), walk_tangent(&prog_walk, &wall_poly, false));
    let (air0, air1) = (air_side(t0, p.climb), air_side(t1, p.climb));
    let tol = p.tolerance.max(1e-6);
    let ds = dist(s_c, Point2::new(s_p.x + air0.x * r, s_p.y + air0.y * r));
    if ds > tol + 0.02 {
        return Err(refused(format!(
            "found the open contour start {ds:.3} mm from the expected cutter offset at ({:.3}, {:.3}) - choose Wear or In computer",
            s_c.x, s_c.y
        )));
    }
    let de = dist(e_c, Point2::new(e_p.x + air1.x * r, e_p.y + air1.y * r));
    if de > tol + 0.02 {
        return Err(refused(format!(
            "found the open contour end {de:.3} mm from the expected cutter offset at ({:.3}, {:.3}) - choose Wear or In computer",
            e_c.x, e_c.y
        )));
    }

    let feed = moves.get(walk_at).and_then(|m| m.feed).unwrap_or(p.feed);
    let mut programmed = Vec::with_capacity(prog_walk.len() + 4);
    let (s3, e3) = (Point3::new(s_p.x, s_p.y, z), Point3::new(e_p.x, e_p.y, z));
    push_prog_lead_in(&mut programmed, p.lead, moves, first, walk_at, s3, r, tol)?;
    push_prog_walk(&mut programmed, &prog_walk, s3, e3, z, feed);
    push_prog_lead_out(&mut programmed, p.lead_out_shape(), moves, out_at, last, e3, r, tol)?;

    for (end, m) in [("in", programmed.first()), ("out", programmed.last())] {
        if let Some(m) = m {
            let len = dist(xy(m.from), xy(m.to));
            if len + 1e-9 < r {
                return Err(refused(format!(
                    "programmed lead-{end} is {len:.3} mm, shorter than the tool radius ({r:.3} mm)"
                )));
            }
        }
    }
    let span = CompSpan { side: side_of(p), radius: r, wear: false, first, last, programmed };
    if !span.is_sane(moves) {
        return Err(refused(format!("could not chain its programmed open contour at ({:.3}, {:.3})", s_c.x, s_c.y)));
    }
    b.push_comp(span);
    Ok(())
}

fn span_bounds(
    p: &ContourParams,
    lead_at: usize,
    walk_at: usize,
    out_at: usize,
    out_end: usize,
) -> Result<(usize, usize), GenError> {
    if walk_at <= lead_at || out_at <= walk_at || out_end <= out_at {
        return Err(refused_as(p, "needs a lead-in, cutting pass, and lead-out to engage and cancel on"));
    }
    let first = match p.lead {
        Lead::Perpendicular { .. } | Lead::Linear { .. } => walk_at - 1,
        Lead::Arc { .. } | Lead::Tangential { .. } => {
            if walk_at < lead_at + 2 {
                return Err(refused_as(p, "needs a straight lead-in extension before the arc to engage G41/G42"));
            }
            lead_at
        }
        _ => return Err(refused_as(p, "needs a straight lead-in or an Arc lead-in with a straight extension")),
    };
    let last = match p.lead_out_shape() {
        Lead::Perpendicular { .. } | Lead::Linear { .. } => out_at,
        Lead::Arc { .. } | Lead::Tangential { .. } => {
            if out_end < out_at + 2 {
                return Err(refused_as(p, "needs a straight lead-out extension after the arc to cancel G40"));
            }
            out_end - 1
        }
        _ => return Err(refused_as(p, "needs a straight lead-out or an Arc lead-out with a straight extension")),
    };
    Ok((first, last))
}

/// Refusal when a caller tries to run compensation on an un-sided
/// centerline open chain.
pub(super) fn refuse_centerline(p: &ContourParams) -> Result<(), GenError> {
    if contour_comp::wanted(p) {
        return Err(refused_as(
            p,
            "needs a sided open chain - a centerline run has no wall to offset against; choose In computer",
        ));
    }
    Ok(())
}
