//! The boundary pass of the Parallel 3D Finish (#5591): one pass around
//! the raster's own frame before the raster lines, so that the heavy
//! cut at the edge of the region is taken once, at its own feed, and
//! the lines after it engage only their stepover. Where the frame is
//! not the edge of the region, the pass is refused by name.
//!
//! - **Where.** The raster spans the shallow facets' padded bounds in
//!   its own `(u, v)` frame: lines along `u` from `umin` to `umax`,
//!   stepped along `v` from `vmin` to `vmax`. The boundary pass walks the
//!   four sides of that rectangle. Each side is marched by the raster's
//!   own laws (`march::march_curve` with the raster's ground, chord and
//!   step budgets), so each sample is a centre that the raster itself
//!   could have cut, and air stretches are dropped as the lines drop
//!   them. A side is marched on its own, so a corner is a sample and
//!   never a chord across it.
//! - **Order.** The pass starts at the frame corner nearest the first
//!   sample of the raster and comes back to it. `climb` runs it
//!   clockwise (material inside the frame on the tool's right with a
//!   clockwise spindle), else counterclockwise.
//! - **Feed.** The pass's cutting moves carry the boundary feed. Its
//!   own breaks and the link into the raster follow the raster's link
//!   laws (`march::emit_runs`).
//! - **Link.** The pass ends near the raster's first sample. The link is
//!   one feed move at the two points' own heights where the exact sweep
//!   clears it (`gaplink::straight_ok`), else the raster's clearance hop.
//! - **Cover.** The pass follows a rectangle, and the region that the
//!   lines cut need not be one (a turned direction, a round or an L
//!   shaped face). `boundary_cover` holds the pass to the lines: each end
//!   of each line, and each sample of the first and the last line, lies
//!   within one stepover of a cut of the pass. If one does not, or the
//!   pass found no ground at all, the operation is refused by name. The
//!   pass is never cut where it covers only a part of the edge.
//!
//! Without a boundary pass nothing here runs, and the raster is the
//! path of every earlier file, byte for byte.
//!
//! Provenance: first principles - a closed pass along the outline of a
//! raster region before its zigzag is the common finishing practice of
//! machining handbooks; the march, link and sweep laws are this crate's
//! own. No vendor material consulted.

use std::cell::RefCell;

use crate::cl::{PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

use super::boundary_cover::BoundaryPlan;
use super::finish_seam::parallel_direction;
use super::gaplink::straight_ok;
use super::grid::SupSet;
use super::march::{emit_runs, march_curve, push_run_pt};
use super::params::{validate, Finish3DParams, FinishPattern};
use super::raster::{parallel_angle_refusal, raster_pass_seamed, rings_and_tail};
use super::raster_bridge::bridge_line;
use super::raster_seam::RasterSeam;
use super::support::build_sups;

/// The Parallel 3D Finish ([`super::parallel_with_angle`]) with the
/// boundary pass first, its cutting moves at `boundary_feed` (mm/min).
/// Refused by name on any other pattern, for a feed that is not a
/// positive number, and where the pass would not cover the edge of the
/// region that the lines cut (`boundary_cover`). The waterline rings and
/// the clearance exit follow the raster as on the plain path.
pub fn parallel_with_boundary(
    facets: &[Triangle],
    p: &Finish3DParams,
    direction_angle: f64,
    boundary_feed: f64,
) -> Result<Toolpath, GenError> {
    parallel_with_boundary_plan(facets, p, direction_angle, boundary_feed).map(|(path, _)| path)
}

/// [`parallel_with_boundary`] with the plan of the pass and the lines: a
/// caller that clips the path to an area asks the cover law again of
/// what the clip leaves ([`BoundaryPlan::uncovered_within`]).
pub fn parallel_with_boundary_plan(
    facets: &[Triangle],
    p: &Finish3DParams,
    direction_angle: f64,
    boundary_feed: f64,
) -> Result<(Toolpath, BoundaryPlan), GenError> {
    if !matches!(p.pattern, FinishPattern::Parallel) {
        return Err(GenError::Invalid(format!(
            "the 3D Finish boundary pass runs on the one-direction Parallel raster only, not on {:?} - pick \
             the Parallel pattern, or turn the boundary pass off",
            p.pattern
        )));
    }
    if !(boundary_feed.is_finite() && boundary_feed > 0.0) {
        return Err(GenError::Invalid(format!(
            "the 3D Finish boundary feed must be a positive number of mm/min, not {boundary_feed}"
        )));
    }
    if let Some(why) = parallel_angle_refusal(direction_angle) {
        return Err(GenError::Invalid(why.into()));
    }
    validate(p, facets)?;
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(facets, r);
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, p.clearance_z));
    let dir = parallel_direction(direction_angle);
    let seam = RasterSeam::default();
    let ask = Ask { feed: boundary_feed, plan: RefCell::new(None) };
    let ends = raster_pass_seamed(&mut b, p, r, &sups, dir, false, p.tolerance, &seam, Some(&ask), None)?;
    // No raster line was cut (an all-steep model): the rings alone would
    // run, without the pass that the user asked for.
    let Some(plan) = ask.plan.into_inner().filter(|_| ends.is_some()) else {
        return Err(GenError::Invalid(
            "the 3D Finish boundary pass has no raster to run around: this model has no shallow ground for the \
             Parallel lines - turn the boundary pass off"
                .into(),
        ));
    };
    Ok((rings_and_tail(b, p, r, facets, true)?, plan))
}

/// What the raster is asked for with a boundary pass: the pass's feed,
/// and the slot where the raster leaves the plan that it cut.
pub(super) struct Ask {
    pub(super) feed: f64,
    plan: RefCell<Option<BoundaryPlan>>,
}

/// One marched piece: its XY samples, each with the ball centre's height.
pub(super) type Run = Vec<(Point2, f64)>;

/// The rectangle that a raster in the direction `(ux, uy)` spans: `u`
/// along the lines, `v` across them, and the flattest shallow normal's
/// `z` (the scallop law's spacing factor).
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) u: (f64, f64),
    pub(super) v: (f64, f64),
    pub(super) mz_min: f64,
    dir: (f64, f64),
}

impl Frame {
    /// The frame of the shallow supports, or `None` when no support is
    /// shallow (an all-steep model: the rings alone carry it).
    pub(super) fn of(sups: &SupSet, (ux, uy): (f64, f64)) -> Option<Self> {
        let (mut umin, mut umax, mut vmin, mut vmax) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        let mut mz_min = 1.0f64;
        let (vx, vy) = (-uy, ux);
        for s in sups.iter().filter(|s| s.shallow) {
            for (px, py) in [(s.xmin, s.ymin), (s.xmax, s.ymin), (s.xmax, s.ymax), (s.xmin, s.ymax)] {
                umin = umin.min(px * ux + py * uy);
                umax = umax.max(px * ux + py * uy);
                vmin = vmin.min(px * vx + py * vy);
                vmax = vmax.max(px * vx + py * vy);
            }
            mz_min = mz_min.min(s.m.z);
        }
        (umin <= umax).then_some(Self { u: (umin, umax), v: (vmin, vmax), mz_min, dir: (ux, uy) })
    }

    /// The XY point at `u = t`, `v = v`.
    pub(super) fn at(&self, t: f64, v: f64) -> Point2 {
        let (ux, uy) = self.dir;
        Point2::new(ux * t - uy * v, uy * t + ux * v)
    }

    /// The `(u, v)` coordinates of the XY point `q`.
    fn uv(&self, q: Point2) -> (f64, f64) {
        let (ux, uy) = self.dir;
        (q.x * ux + q.y * uy, q.y * ux - q.x * uy)
    }

    /// The `(u, v)` rectangle that the samples of `lines` span, as four
    /// corners counterclockwise from `(umin, vmin)`; `None` without a
    /// sample. The padded frame's own edge stands a ball radius off the
    /// ground, where a march finds nothing to stand on - the cut lines
    /// say where the ground is.
    fn corners_of(&self, lines: &[Vec<Run>]) -> Option<[Point2; 4]> {
        let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for &(q, _) in lines.iter().flatten().flatten() {
            let (u, v) = self.uv(q);
            (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v));
        }
        (u0 <= u1 && v0 <= v1).then(|| [self.at(u0, v0), self.at(u1, v0), self.at(u1, v1), self.at(u0, v1)])
    }
}

/// The march budgets and support-surface queries of the raster.
pub(super) struct MarchCtx<'a, F: Fn(Point2) -> Option<f64>> {
    pub(super) delta0: f64,
    pub(super) eps_chord: f64,
    pub(super) floor_mm: f64,
    pub(super) r: f64,
    pub(super) sups: &'a SupSet,
    pub(super) sup: &'a F,
}

/// The boundary pass's runs ([`frame_runs`]), held to the edge that the
/// raster's `lines` cut (`boundary_cover`): a pass that leaves a line end
/// uncovered is a refusal, not a note. The plan of the pass and the lines
/// is left in `ask`. No run when no line has a sample (the raster cuts
/// nothing, and its caller refuses the pass).
pub(super) fn held_runs<F: Fn(Point2) -> Option<f64>>(
    frame: &Frame,
    p: &Finish3DParams,
    ctx: &MarchCtx<'_, F>,
    lines: &[Vec<Run>],
    step: f64,
    ask: &Ask,
) -> Result<Vec<Run>, GenError> {
    if lines.iter().all(Vec::is_empty) {
        return Ok(Vec::new());
    }
    let pass = frame_runs(frame, p, ctx, lines);
    let plan = BoundaryPlan::of(frame.dir, &pass, lines, step, p.tolerance);
    if let Some(why) = plan.uncovered() {
        return Err(GenError::Invalid(why));
    }
    ask.plan.replace(Some(plan));
    Ok(pass)
}

/// The boundary pass's runs: the four sides of the rectangle that the
/// raster's `lines` (the pieces of each line, in cut order) span in
/// `frame`, marched from the corner nearest the raster's first sample,
/// in the direction that `climb` asks, with small holes bridged by the
/// raster's bridge law and pieces that meet at a corner joined into one
/// run.
fn frame_runs<F: Fn(Point2) -> Option<f64>>(
    frame: &Frame,
    p: &Finish3DParams,
    ctx: &MarchCtx<'_, F>,
    lines: &[Vec<Run>],
) -> Vec<Run> {
    let Some(mut cs) = frame.corners_of(lines) else { return Vec::new() };
    let first = lines.iter().flatten().next().and_then(|run| run.first()).map(|s| s.0);
    if p.climb {
        cs.reverse();
    }
    let start = first.map_or(0, |q| {
        (0..4)
            .min_by(|&a, &b| {
                let (da, db) = ((cs[a].x - q.x).hypot(cs[a].y - q.y), (cs[b].x - q.x).hypot(cs[b].y - q.y));
                da.total_cmp(&db)
            })
            .unwrap_or(0)
    });
    let mut runs: Vec<Run> = Vec::new();
    for k in 0..4 {
        let (a, c) = (cs[(start + k) % 4], cs[(start + k + 1) % 4]);
        let len = (c.x - a.x).hypot(c.y - a.y);
        if len.is_nan() || len <= 0.0 {
            continue;
        }
        let pos = |t: f64| Point2::new(a.x + (c.x - a.x) * t / len, a.y + (c.y - a.y) * t / len);
        let pieces = march_curve(
            0.0,
            len,
            &pos,
            &|s, e| (e - s).abs(),
            &|_| 1.0,
            ctx.sup,
            ctx.delta0,
            p.tolerance,
            ctx.eps_chord,
            ctx.floor_mm,
        );
        for piece in bridge_line(pieces, ctx.r, p.tolerance, ctx.eps_chord, ctx.sups) {
            join(&mut runs, piece);
        }
    }
    runs
}

/// Append `piece` to the last run when it starts where that run ends (a
/// corner both sides reached), else as a run of its own.
fn join(runs: &mut Vec<Run>, piece: Run) {
    let Some(&(q0, _)) = piece.first() else { return };
    match runs.last_mut() {
        Some(last) if last.last().is_some_and(|(q, _)| q.x == q0.x && q.y == q0.y) => {
            for (q, c) in piece {
                push_run_pt(last, q, c);
            }
        }
        _ => runs.push(piece),
    }
}

/// Emit the boundary pass at `feed`, then the raster `runs` at the
/// operation's feed, linked by one straight feed where the sweep clears
/// it, else by the raster's own hop. The caller has held `pass` to the
/// lines ([`held_runs`]): it is not empty, and the note says what that
/// check proved.
#[allow(clippy::too_many_arguments)] // the raster's emit inputs plus the pass
pub(super) fn emit(
    b: &mut PathBuilder,
    p: &Finish3DParams,
    r: f64,
    sups: &SupSet,
    pass: &[Run],
    runs: &[Run],
    feed: f64,
    continuing: bool,
) {
    let q = Finish3DParams { feed, ..*p };
    emit_runs(b, &q, r, sups, pass, continuing);
    let Some(&(s0, c0)) = runs.first().and_then(|run| run.first()) else { return };
    let (cur, next) = (b.at(), Point3::new(s0.x, s0.y, c0 - r));
    let d = (next.x - cur.x).hypot(next.y - cur.y);
    let dz = cur.z - next.z;
    let ramp_ok = dz <= p.tolerance || (d > p.tolerance && dz <= d * p.ramp_angle.to_radians().tan() + p.tolerance);
    let linked = ramp_ok && straight_ok(cur, next, r, sups);
    if linked {
        let link_feed = if dz > p.tolerance { p.plunge_feed.min(p.feed) } else { p.feed };
        b.push(crate::cl::MoveKind::Feed, next, Some(link_feed));
    }
    b.note(format!(
        "3D Finish boundary pass: one pass at {feed:.1} mm/min before the lines, within one stepover of each line end \
         and of the first and the last line{}",
        if linked { ", linked to the first line without a retract" } else { "; the link to the first line retracts (no clear straight route)" }
    ));
    emit_runs(b, p, r, sups, runs, !linked);
}

#[cfg(test)]
mod link_tests {
    use super::*;
    use crate::cl::MoveKind;
    use crate::finishing3d::GapLink;

    fn test_params(ramp_angle: f64) -> Finish3DParams {
        Finish3DParams {
            gap_link: GapLink::Jump,
            pattern: FinishPattern::Parallel,
            stepover: Some(2.0),
            tool_diameter: 6.0,
            tolerance: 0.05,
            chord_tolerance: None,
            clearance_z: 25.0,
            retract_z: None,
            top_z: 10.0,
            bottom_z: 0.0,
            feed: 800.0,
            plunge_feed: 120.0,
            climb: true,
            ramp: false,
            min_step: None,
            ramp_angle,
            entry_ramp: false,
            steep_stepover: None,
            pencil_reference: None,
            waterlines: false,
        }
    }

    #[test]
    fn downward_link_honors_ramp_angle_and_plunge_feed() {
        let sups = SupSet::new(Vec::new());
        let pass = vec![vec![(Point2::new(0.0, 0.0), 17.0), (Point2::new(4.0, 0.0), 17.0)]];
        let runs = vec![vec![(Point2::new(8.0, 0.0), 13.0), (Point2::new(12.0, 0.0), 13.0)]];

        let mut steep = PathBuilder::approached(Point3::new(0.0, 0.0, 25.0));
        emit(&mut steep, &test_params(15.0), 3.0, &sups, &pass, &runs, 250.0, false);
        let steep_path = steep.finish();
        assert!(steep_path.notes.iter().any(|n| n.contains("retracts")), "{:?}", steep_path.notes);
        assert!(steep_path.moves.iter().any(|m| m.kind == MoveKind::Rapid && m.from.x == 4.0 && m.to.z == 25.0));

        let mut gentle = PathBuilder::approached(Point3::new(0.0, 0.0, 25.0));
        emit(&mut gentle, &test_params(60.0), 3.0, &sups, &pass, &runs, 250.0, false);
        let gentle_path = gentle.finish();
        assert!(gentle_path.notes.iter().any(|n| n.contains("without a retract")), "{:?}", gentle_path.notes);
        let link = gentle_path
            .moves
            .iter()
            .find(|m| m.kind == MoveKind::Feed && m.from.x == 4.0 && m.to.x == 8.0)
            .expect("straight downward link");
        assert_eq!(link.feed, Some(120.0), "downward link uses plunge_feed, not op feed");
    }
}
