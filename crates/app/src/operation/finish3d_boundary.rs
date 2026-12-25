//! The 3D Finish raster dispatch for the boundary pass (#5591) and the
//! picked start and exit corners (#3329), with the cover law asked again
//! after the area clip.
//!
//! Provenance: our own wiring of the operation's params to the motion
//! crate's planners; a finishing pass along the machining boundary is the
//! textbook vocabulary of any CAM manual's 3D finishing chapter. No vendor
//! material consulted.

use std::cell::Cell;

use super::finish_clip::Edges;
use super::finish_links::LinkCeiling;
use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Triangle;

/// What `certify` needs to check whether the post-clip / certified link
/// between the boundary pass and the first raster line retracted.
#[derive(Clone, Copy, Debug)]
pub(super) struct LinkInfo {
    pass_len: f64,
    last_pass: Point2,
    first_raster: Point2,
}

/// The boundary pass is on for these params.
pub(super) fn on(params: &OpParams) -> bool {
    matches!(params, OpParams::Finish3D { boundary_pass: true, .. })
}

/// The Parallel raster with the boundary pass, or with the picked corners
/// of `seam` (their ends go to `seamed_ends`). The boundary pass rides the
/// plain Parallel raster: a start or exit pick would move the corner it
/// starts at, so the two together are refused by name. `clip` is the
/// centre area that the path is clipped to below, when one exists.
#[allow(clippy::too_many_arguments)] // raster dispatch plus the two result cells
pub(super) fn raster(
    params: &OpParams,
    drive: &[Triangle],
    fp: &Finish3DParams,
    direction_angle: f64,
    seam: &finishing3d::RasterSeam,
    seamed_ends: &Cell<Option<finishing3d::RasterEnds>>,
    link_info: &Cell<Option<LinkInfo>>,
    clip: Option<&Region>,
) -> Result<Toolpath, GenError> {
    let OpParams::Finish3D { feed, boundary_pass, boundary_feed, .. } = params else {
        return Err(GenError::Invalid("3D Finish params expected".into()));
    };
    if *boundary_pass && !seam.is_empty() {
        return Err(GenError::Invalid(
            "the 3D Finish boundary pass starts at the raster's own first corner - clear the start and exit points, or turn the boundary pass off".into(),
        ));
    }
    if *boundary_pass {
        let feed = boundary_feed.unwrap_or(*feed);
        let (t, plan) = finishing3d::parallel_with_boundary_plan(drive, fp, direction_angle, feed)?;
        // The clip below may cut the pass and the lines: the cover law is asked again of what it leaves.
        let info = match clip {
            Some(c) => cover(&plan, c)?,
            None => plan.link_info(None).map(|(pass_len, last_pass, first_raster)| LinkInfo {
                pass_len,
                last_pass,
                first_raster,
            }),
        };
        link_info.set(info);
        return Ok(t);
    }
    link_info.set(None);
    let (t, ends) = finishing3d::finish_seamed(drive, fp, direction_angle, seam)?;
    seamed_ends.set(ends);
    Ok(t)
}

/// Certify internal hops against simulated prior stock, then keep the
/// boundary-pass link note truthful to what `clip_path` and `certify`
/// left between the pass and the first raster line.
pub(super) fn certify(
    ceil: &LinkCeiling<'_>,
    path: Toolpath,
    drive: &[Triangle],
    fp: &Finish3DParams,
    clip: Option<&Region>,
    info: Option<LinkInfo>,
) -> Toolpath {
    let mut path = ceil.certify(path, drive, fp, clip);
    if let Some(info) = info {
        reconcile_link_note(&mut path, info);
    }
    path
}

fn reconcile_link_note(path: &mut Toolpath, info: LinkInfo) {
    let mut acc = 0.0;
    let mut last_pass_idx: Option<usize> = None;
    for (idx, m) in path.moves.iter().enumerate() {
        if m.kind == MoveKind::Feed {
            acc += (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
            if acc >= info.pass_len - 1e-4
                && (m.to.x - info.last_pass.x).hypot(m.to.y - info.last_pass.y) < 1e-4
            {
                last_pass_idx = Some(idx);
                break;
            }
        }
    }
    let Some(start) = last_pass_idx else { return };
    let mut retracted = None;
    for m in &path.moves[start + 1..] {
        if m.kind == MoveKind::Rapid || m.kind == MoveKind::Plunge {
            retracted = Some(true);
            break;
        }
        if m.kind == MoveKind::Feed
            && (m.from.x - info.first_raster.x).hypot(m.from.y - info.first_raster.y) < 1e-4
            && (m.to.x - m.from.x).hypot(m.to.y - m.from.y) > 1e-6
        {
            retracted = Some(false);
            break;
        }
    }
    let Some(retracted) = retracted else { return };
    const STRAIGHT: &str = ", linked to the first line without a retract";
    const RETRACT: &str = "; the link to the first line retracts (no clear straight route)";
    for note in &mut path.notes {
        if note.starts_with("3D Finish boundary pass:") {
            let base = note.strip_suffix(STRAIGHT).or_else(|| note.strip_suffix(RETRACT)).unwrap_or(note);
            *note = format!("{base}{}", if retracted { RETRACT } else { STRAIGHT });
        }
    }
}

/// The boundary pass held to its lines again after the clip to `allow`.
/// The plan's pass and lines are cut by the clip's own segment law
/// ([`Edges::clip`]), so they are the cuts that `finish_clip::clip_path`
/// keeps. What is left of the pass must cover what is left of the lines,
/// the ends that the clip makes included, or the operation is refused by
/// name.
pub(super) fn cover(plan: &finishing3d::BoundaryPlan, allow: &Region) -> Result<Option<LinkInfo>, GenError> {
    let edges = Edges::of(allow);
    let keep = |a: Point2, b: Point2| -> Vec<(Point2, Point2)> {
        let pieces = edges.clip(allow, Point3::new(a.x, a.y, 0.0), Point3::new(b.x, b.y, 0.0));
        pieces.into_iter().map(|(p, q)| (Point2::new(p.x, p.y), Point2::new(q.x, q.y))).collect()
    };
    if let Some(why) = plan.uncovered_within(&keep) {
        return Err(GenError::Invalid(why));
    }
    Ok(plan.link_info(Some(&keep)).map(|(pass_len, last_pass, first_raster)| LinkInfo {
        pass_len,
        last_pass,
        first_raster,
    }))
}

#[cfg(test)]
#[path = "finish_window_tests.rs"]
mod window_tests;
