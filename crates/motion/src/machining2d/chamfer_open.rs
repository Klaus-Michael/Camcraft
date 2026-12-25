//! Open-chain 2D Chamfer rides, including the end transition for a
//! positive cone-band tip offset.
//!
//! Provenance: this endpoint join applies `chamfer`'s conical machine-tool
//! geometry from public handbook geometry, with no vendor source.

use crate::cl::{EdgeBreak, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::chamfer::{ChamferParams, ride_motion};
use super::chamfer_body::{BodyLevels, ChamferBody};
use super::chamfer_side::boundary_inside;
use super::chamfer_wall;
use super::contour::air_side;
use super::contour_run_offset::offset_run_side;
use super::contour_run_side::{SectionAt, simple};
use super::face::GenError;
use super::levels::run_levels;

/// The picked edges under the runs (#5621): each run's own edge Z, and the
/// model the tool stands over when Top of Part Z is above that edge.
struct Edges<'a> {
    z: &'a [Option<f64>],
    facets: &'a [Triangle],
}

/// Chamfer joined open edge chains, one safe approach and exit per
/// chain. At zero radius the pass stands on the selected wall. A positive
/// radius offsets the selected run toward Side's air side. The entry and
/// exit caps feed the zero-radius cone on the original run, from each
/// selected endpoint through the blend distance. The exit cap feeds back
/// from the exit endpoint. Rapid moves in air join the cap feeds and the
/// offset band; no lateral Feed changes Z between the two cone planes.
/// This door states the law on the face alone: it knows no tool body.
pub fn chamfer_open_runs(
    runs: &[Vec<Point2>],
    p: &ChamferParams,
    section: &SectionAt<'_>,
) -> Result<Toolpath, GenError> {
    open_runs(runs, p, section, None, None)
}

/// [`chamfer_open_runs`] with the tool's body known (#4735): a ride whose
/// tool overlaps the model above the chamfer's top plane - a run that
/// ends at a wall - is refused by name.
pub fn chamfer_open_runs_with_body(
    runs: &[Vec<Point2>],
    p: &ChamferParams,
    section: &SectionAt<'_>,
    body: &ChamferBody,
) -> Result<Toolpath, GenError> {
    open_runs(runs, p, section, Some(body), None)
}

/// [`chamfer_open_runs_with_body`] for picked model edges (#5621).
/// `edge_z[i]` is the Z of the picked edge under `runs[i]`, or `None` when
/// the run has no single level. A run whose Top of Part Z stands above
/// its edge reads its wall just under the edge, and the tool of `radius`
/// is held clear of `facets` from that edge up. A run with no wall under
/// its edge is still refused by name.
pub fn chamfer_open_runs_on_edges(
    runs: &[Vec<Point2>],
    edge_z: &[Option<f64>],
    p: &ChamferParams,
    section: &SectionAt<'_>,
    facets: &[Triangle],
    radius: f64,
) -> Result<Toolpath, GenError> {
    let body = ChamferBody::over(facets, p.top_z, radius);
    open_runs(runs, p, section, Some(&body), Some(Edges { z: edge_z, facets }))
}

fn open_runs(
    runs: &[Vec<Point2>],
    p: &ChamferParams,
    section: &SectionAt<'_>,
    body: Option<&ChamferBody>,
    edges: Option<Edges<'_>>,
) -> Result<Toolpath, GenError> {
    p.validate()?;
    if runs.is_empty() {
        return Err(GenError::Empty(
            "a 2D Chamfer needs a selected edge chain".into(),
        ));
    }
    let z = p.tip_z();
    if !z.is_finite() {
        return Err(GenError::Invalid(
            "virtual cone tip left the finite horizon".into(),
        ));
    }
    let radius = body.map(|b| b.radius);
    let over_top = body.map(|b| BodyLevels::read(b, p, section)).transpose()?;
    let mut passes: Vec<Vec<Point2>> = Vec::with_capacity(runs.len());
    let mut offset_rides: Vec<Vec<Point3>> = Vec::with_capacity(runs.len());
    let mut breaks: Vec<EdgeBreak> = Vec::with_capacity(runs.len());
    for (index, pts) in runs.iter().enumerate() {
        let tangent = |a: Point2, b: Point2| -> Result<Point2, GenError> {
            let len = (b.x - a.x).hypot(b.y - a.y);
            if !len.is_finite() || len <= 1e-9 {
                return Err(GenError::Empty(
                    "a chamfer edge holds a collapsed segment - re-pick the edge".into(),
                ));
            }
            Ok(Point2::new((b.x - a.x) / len, (b.y - a.y) / len))
        };
        for pair in pts.windows(2) {
            tangent(pair[0], pair[1])?;
        }
        let run = simple(pts).map_err(|e| match e {
            GenError::Empty(_) => {
                GenError::Empty("a chamfer edge collapses to one point - re-pick the edge".into())
            }
            other => other,
        })?;
        let edge_z = edges.as_ref().and_then(|e| e.z.get(index).copied().flatten());
        let chamfer_wall::Wall { material_left, levels, under_edge } = chamfer_wall::read(&run, p, section, edge_z)?;
        // #5621: a wall read under the picked edge leaves the whole tool
        // over the model from that edge up, so its body is read from there.
        let lifted = match (under_edge, &edges, radius) {
            (Some(floor), Some(e), Some(radius)) => Some((ChamferBody::over(e.facets, floor, radius), floor)),
            _ => None,
        };
        let over_edge = lifted
            .as_ref()
            .map(|(b, floor)| BodyLevels::read_above(b, p, section, *floor))
            .transpose()?;
        let body = over_edge.as_ref().or(over_top.as_ref());
        let mut original = run.clone();
        let pass = if p.minimum_cone_radius == 0.0 {
            let mut pass = run.clone();
            if p.climb == material_left {
                pass.reverse();
                original.reverse();
            }
            pass
        } else {
            let air_left = !material_left;
            let Some(inside) = boundary_inside(&run, &levels, air_left)? else {
                return Err(GenError::Invalid(
                    "the selected open model wall cannot classify Side for the tip offset; re-pick a boundary edge".into(),
                ));
            };
            if inside != p.inside {
                let side = if p.inside { "Inside" } else { "Outside" };
                return Err(GenError::Invalid(format!(
                    "Side {side} names the wrong class of selected model wall for the tip offset; use Side Auto or the other side"
                )));
            }
            let offset_left = air_left;
            let offset = offset_run_side(&run, p.minimum_cone_radius, offset_left)?
                .ok_or_else(|| {
                    GenError::Invalid(format!(
                        "the tip offset of {} mm folds onto itself or disappears; pick a gentler run or a smaller offset",
                        p.minimum_cone_radius
                    ))
                })?;
            let offset_forward = !offset_left;
            let desired_forward = p.climb != material_left;
            let mut pass = offset;
            if offset_forward != desired_forward {
                pass.reverse();
                original.reverse();
            }
            pass
        };
        let (Some(&first), Some(&second), Some(&last), Some(&before_last)) = (
            pass.first(),
            pass.get(1),
            pass.last(),
            pass.get(pass.len().saturating_sub(2)),
        ) else {
            return Err(GenError::Empty(
                "a chamfer edge needs at least two points".into(),
            ));
        };
        let entry_air = air_side(tangent(first, second)?, p.climb);
        let exit_air = air_side(tangent(before_last, last)?, p.climb);
        let mut ride = Vec::with_capacity(pass.len() + 2);
        ride.push(Point2::new(
            first.x + entry_air.x * p.width,
            first.y + entry_air.y * p.width,
        ));
        ride.extend(pass.iter().copied());
        ride.push(Point2::new(
            last.x + exit_air.x * p.width,
            last.y + exit_air.y * p.width,
        ));
        if p.minimum_cone_radius > 0.0 {
            let swept = Region::sweep(&[ride.clone()], 1e-3).map_err(GenError::Geo)?;
            for (z, region) in &levels {
                let hit = swept.intersect(region).map_err(GenError::Geo)?;
                if !hit.is_empty()
                    && let Some(q) = hit.loops().first().and_then(|l| l.points().first())
                {
                    return Err(GenError::invalid_at(
                        format!(
                            "the tip offset reaches selected-model material on the air side at Z {z:.3} near ({:.3}, {:.3}); pick a smaller offset or a different Side",
                            q.x, q.y
                        ),
                        Point3::new(q.x, q.y, *z),
                    ));
                }
            }
            let rides = offset_rides_for(&original, &pass, p)?;
            if let Some(body) = body {
                for ride in &rides {
                    body.clear_ride(ride)?;
                }
            }
            offset_rides.extend(rides);
        } else {
            if let Some(body) = body {
                body.clear(&ride, z)?;
            }
            passes.push(ride);
        }
        breaks.push(EdgeBreak {
            edge: run.iter().map(|q| Point3::new(q.x, q.y, p.top_z)).collect(),
            depth: p.break_depth(),
            slope: p.angle_deg.to_radians().tan(),
            volume: None,
        });
    }

    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    if p.minimum_cone_radius == 0.0 {
        let motion = ride_motion(p);
        run_levels(&mut b, &passes, &[z], &motion, None, None, None);
    } else {
        emit_offset_rides(&mut b, &offset_rides, p);
    }
    let cur = b.at();
    if cur.z < p.clearance_z {
        b.push(
            MoveKind::Rapid,
            Point3::new(cur.x, cur.y, p.clearance_z),
            None,
        );
    }
    let mut path = b.finish();
    if !path.all_finite() {
        return Err(GenError::Invalid(
            "open chamfer path left the finite horizon".into(),
        ));
    }
    path.breaks = breaks.into_iter().filter(EdgeBreak::is_sane).collect();
    Ok(path)
}

/// Keep the zero-radius cone on the selected run from each endpoint through
/// the blend distance. The translated cone cuts only the remaining interior.
/// A vertical plunge starts each cap at its original endpoint, and a retract
/// separates each constant-Z Feed from the different tip plane.
fn offset_rides_for(
    original: &[Point2],
    offset: &[Point2],
    p: &ChamferParams,
) -> Result<Vec<Vec<Point3>>, GenError> {
    let blend = (p.width * (p.width + 2.0 * p.minimum_cone_radius)).sqrt() - p.width;
    let original_length = length(original);
    let offset_length = length(offset);
    if !blend.is_finite() || original_length <= 2.0 * blend || offset_length <= 2.0 * blend {
        return Err(GenError::Invalid(format!(
            "the tip offset of {} mm has no room to join the end caps of this chamfer run; pick a longer edge or a smaller offset",
            p.minimum_cone_radius
        )));
    }
    let middle = section(offset, blend, offset_length - blend)?;
    let entry = section(original, 0.0, blend)?;
    let mut exit = section(original, original_length - blend, original_length)?;
    exit.reverse();
    let band: Vec<_> = middle
        .into_iter()
        .map(|q| Point3::new(q.x, q.y, p.tip_z()))
        .collect();
    Ok(vec![
        entry
            .into_iter()
            .map(|q| Point3::new(q.x, q.y, p.corner_z()))
            .collect(),
        band,
        exit.into_iter()
            .map(|q| Point3::new(q.x, q.y, p.corner_z()))
            .collect(),
    ])
}

fn emit_offset_rides(b: &mut PathBuilder, rides: &[Vec<Point3>], p: &ChamferParams) {
    let hop = p.retract_z.unwrap_or(p.clearance_z).min(p.clearance_z);
    for (index, ride) in rides.iter().enumerate() {
        let Some(first) = ride.first() else {
            continue;
        };
        let above = if index == 0 { p.clearance_z } else { hop };
        b.push(MoveKind::Rapid, Point3::new(first.x, first.y, above), None);
        if hop < above {
            // #7442: the first entry feeds only from the retract plane.
            b.push(MoveKind::Rapid, Point3::new(first.x, first.y, hop), None);
        }
        b.push(MoveKind::Plunge, *first, Some(p.plunge_feed));
        for q in &ride[1..] {
            b.push(MoveKind::Feed, *q, Some(p.feed));
        }
        let Some(last) = ride.last() else {
            continue;
        };
        let above = if index + 1 == rides.len() {
            p.clearance_z
        } else {
            hop
        };
        b.push(MoveKind::Rapid, Point3::new(last.x, last.y, above), None);
    }
}

fn point_at(points: &[Point2], distance: f64) -> Result<Point2, GenError> {
    let Some(&first) = points.first() else {
        return Err(GenError::Empty("chamfer run has no points".into()));
    };
    let Some(&last) = points.last() else {
        return Err(GenError::Empty("chamfer run has no points".into()));
    };
    let total = length(points);
    if distance <= 0.0 {
        return Ok(first);
    }
    if distance >= total {
        return Ok(last);
    }
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let len = (b.x - a.x).hypot(b.y - a.y);
        if distance <= walked + len {
            let t = if len > 0.0 {
                (distance - walked) / len
            } else {
                0.0
            };
            return Ok(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
        }
        walked += len;
    }
    Ok(last)
}

fn section(points: &[Point2], start: f64, end: f64) -> Result<Vec<Point2>, GenError> {
    let a = point_at(points, start)?;
    let b = point_at(points, end)?;
    let mut section = vec![a];
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let next = walked + (pair[1].x - pair[0].x).hypot(pair[1].y - pair[0].y);
        if next > start && next < end && section.last().is_none_or(|q| !same_point(*q, pair[1])) {
            section.push(pair[1]);
        }
        walked = next;
    }
    if section.last().is_none_or(|q| !same_point(*q, b)) {
        section.push(b);
    }
    Ok(section)
}

fn same_point(a: Point2, b: Point2) -> bool {
    (a.x - b.x).powi(2) + (a.y - b.y).powi(2) <= 1e-20
}

fn length(points: &[Point2]) -> f64 {
    points
        .windows(2)
        .map(|p| (p[1].x - p[0].x).hypot(p[1].y - p[0].y))
        .sum()
}
