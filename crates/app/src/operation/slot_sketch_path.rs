//! #2912: the Slot and the Trochoidal Slot on a curved DXF centerline -
//! one open line-arc chain, placed in world XY, is the walk the slot
//! follows at the typed width. Its machine area is the sweep of that
//! walk; the options that only a straight slot reads are refused by name.
//!
//! Provenance: our own law over `geometry::sketch_chains`, placed by
//! `sketch::world_pose`; a rigid placement keeps an arc an arc, so its
//! centre and three of its points fix it. No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::cl::Toolpath;
use crate::geo2d::{Point2, Region};
use crate::geometry::drawing::Entity2D as Primitive;
use crate::geometry::sketch_chains::SketchChainRef;
use crate::geometry::{Point3, transform_point};
use crate::machining2d::{CenterPath, CenterPiece, GenError, SLOT_PATH_JOIN_TOL as JOIN_TOL, SLOT_PATH_SAG, SlotParams};
use crate::schema::Location;

use super::{OpParams, SrcRef};

/// How far a placed arc point may stand off its placed radius, mm, and
/// how far a sketch arc's own end may stand off its sweep.
const ARC_TOL: f64 = 1e-6;

fn place(pose: Location, p: crate::geo2d::Point2) -> Result<Point2, GenError> {
    let w = transform_point(Point3::new(p.x, p.y, 0.0), pose.pos, pose.rot);
    if w.x.is_finite() && w.y.is_finite() {
        Ok(Point2::new(w.x, w.y))
    } else {
        Err(GenError::Invalid("the DXF profile transforms to non-finite coordinates".into()))
    }
}

fn dist(p: Point2, q: Point2) -> f64 {
    (q.x - p.x).hypot(q.y - p.y)
}

/// The pieces of an open chain in world XY, in walk order.
///
/// # Errors
/// A circle, an arc whose ends do not lie on its sweep, or a placement
/// that does not keep an arc round in XY (a profile not flat in XY).
pub(super) fn pieces_of(pose: Location, chain: SketchChainRef<'_>) -> Result<Vec<CenterPiece>, GenError> {
    let mut out = Vec::with_capacity(chain.segments().len());
    for seg in chain.segments() {
        match seg.curve {
            Primitive::Line { .. } => out.push(CenterPiece::Line { a: place(pose, seg.start)?, b: place(pose, seg.end)? }),
            Primitive::Arc { center, radius, sweep_angle, .. } => {
                let a0 = (seg.start.y - center.y).atan2(seg.start.x - center.x);
                let on = |t: f64| Point2::new(center.x + radius * t.cos(), center.y + radius * t.sin());
                // The walk-turned arc says its sense by its sweep sign; the
                // end it reaches proves which sense that is.
                let sweep = [sweep_angle, -sweep_angle]
                    .into_iter()
                    .find(|&s| dist(on(a0 + s), seg.end) <= JOIN_TOL)
                    .ok_or_else(|| GenError::Invalid("an arc of the picked centerline does not end where its sweep ends - re-import the DXF".into()))?;
                // The arc's own points (a joint may sit a join gap off them).
                let c = place(pose, center)?;
                let [s, q, m, e] = [0.0, 0.25, 0.5, 1.0].map(|f| place(pose, on(a0 + f * sweep)));
                let (s, q, m, e) = (s?, q?, m?, e?);
                let r = dist(c, s);
                let round = |p: Point2| {
                    let off = (dist(c, p) - r).abs();
                    off.is_finite() && off <= ARC_TOL * r.max(1.0)
                };
                if !(r.is_finite() && r > 0.0) || ![q, m, e].into_iter().all(round) {
                    return Err(GenError::Invalid("the picked centerline is not flat in XY - its arcs are not round seen from above".into()));
                }
                // A quarter of the sweep turns under half a circle: its sense
                // about the centre is the arc's sense, also under a mirror.
                let ccw = (s.x - c.x) * (q.y - c.y) - (s.y - c.y) * (q.x - c.x) > 0.0;
                let start = (s.y - c.y).atan2(s.x - c.x);
                out.push(CenterPiece::Arc { c, r, start, sweep: if ccw { sweep.abs() } else { -sweep.abs() } });
            }
            Primitive::Circle { .. } => {
                return Err(GenError::Invalid("a full circle is no open centerline - pick an open chain".into()));
            }
        }
    }
    Ok(out)
}

/// The machine area of a slot of `width` along `path`: the sweep of its
/// walk, the channel the cut may take.
///
/// # Errors
/// A width that sweeps no area.
pub(super) fn area(path: &CenterPath, width: f64) -> Result<Region, GenError> {
    Ok(Region::sweep(&[path.sample(SLOT_PATH_SAG)], 0.5 * width)?)
}

/// The preview's machine area of a Slot or Trochoidal Slot on a curved
/// DXF centerline; `None` for every other operation and pick.
pub(super) fn preview_area(world: &World, setup: Option<&str>, src: Option<&SrcRef>, params: &OpParams) -> Option<Result<Region, GenError>> {
    let (Some(src @ SrcRef::Selection(items)), OpParams::Slot { width, .. } | OpParams::TrochoidalSlot { width, .. }) = (src, params) else {
        return None;
    };
    if !super::slot_sketch::is_sketch_slot(world, src, params) {
        return None;
    }
    let bound = super::slot_pick::slot_bound_of(world, setup, items).ok()?;
    bound.center_path().map(|p| area(p, *width))
}

/// Refuse by name each option that only a straight slot reads, on a
/// slot that follows a curved centerline.
///
/// # Errors
/// An end extension, a round floor, a start or exit pick, or a
/// pre-drilled entry.
pub(super) fn refuse_straight_only(params: &OpParams, predrilled: bool) -> Result<(), GenError> {
    let no = |what: &str| Err(GenError::Invalid(format!("{what} is not offered on a curved centerline yet - set it off, or pick a straight centerline")));
    match params {
        OpParams::Slot { extend_start, extend_end, floor_radius, picks, .. } => {
            if *extend_start != 0.0 || *extend_end != 0.0 {
                return no("an end extension");
            }
            if *floor_radius != 0.0 {
                return no("a round floor");
            }
            if !picks.is_empty() {
                return no("a start or exit pick");
            }
            if predrilled {
                return no("a pre-drilled entry");
            }
            Ok(())
        }
        OpParams::TrochoidalSlot { picks, .. } if !picks.is_empty() => no("a start or exit pick"),
        _ => Ok(()),
    }
}

/// `path` walked from the end at `a` (the end nearer to it).
#[must_use]
pub(super) fn from_end(path: &CenterPath, a: Point2) -> CenterPath {
    let (p, q) = path.ends();
    if dist(a, p) <= dist(a, q) { path.clone() } else { path.reversed() }
}

/// The plain Slot of `sp` along `path`, cut from the end at `a`.
///
/// # Errors
/// The refusals of `machining2d::slot_along`.
pub(super) fn cut(path: &CenterPath, a: Point2, sp: &SlotParams) -> Result<Toolpath, GenError> {
    crate::machining2d::slot_along(&from_end(path, a), sp)
}
