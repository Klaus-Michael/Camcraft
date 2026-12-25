//! Rule `plan-match`: the program cuts nothing that the plan does not. An ordered walk with a forward-only cursor over the plan's cutting moves, a window counted in plan moves, and lazy arc flattening.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); RS-274/NGC (NISTIR 6556) motion semantics; ordered polyline matching from computational geometry.

use camcraft_cl::cl::Move;

use super::compared::{Compared, Quantity};
use super::flatten::{flatten, seg_dist_xy, to_arr};
use super::matcher_holes::{HoleWalk, Holes};
use super::report::{Finding, RuleId};
use super::space::{find_from, fmt_p, window_end, At, Ctx, Lazy, Space};
use super::check::Cancelled;

/// What the `plan-match` walk found.
#[derive(Default)]
pub(crate) struct MatchOut {
    pub findings: Vec<Finding>,
    /// A part that was not judged (a section with no tool number, no unit word).
    pub unjudged: Option<String>,
    /// The line where the walk stopped at its work limit.
    pub stopped: Option<usize>,
    pub holes: Holes,
    /// For each read move (in trace order): it is hole motion of a planned cycle.
    pub hole_moves: Vec<bool>,
    /// For each read move (in trace order): the planned operation of a matched cutting move.
    pub labels: Vec<Option<Label>>,
}

/// The planned move that a read cutting move was matched to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Label {
    pub op: usize,
    /// The index in `OpPlan::moves` of the matched cut; `None` for hole motion.
    pub mi: Option<usize>,
}

/// The points of a read cutting move in travel order: its start, the chord ends of an arc
/// in sweep order or the midpoint of a straight move, and its end. An unknown start gives the end only.
pub(crate) fn read_points(m: &Move, start_unknown: bool) -> Vec<[f64; 3]> {
    let end = to_arr(m.to);
    if start_unknown {
        return vec![end];
    }
    if m.arc.is_some() {
        return flatten(m);
    }
    let a = to_arr(m.from);
    vec![a, [(a[0] + end[0]) / 2.0, (a[1] + end[1]) / 2.0, (a[2] + end[2]) / 2.0], end]
}

/// The walk of `plan-match` over every read cutting move.
pub(crate) fn plan_match(ctx: &mut Ctx<'_>, space: &Space<'_>, out: &mut MatchOut) -> Result<(), Cancelled> {
    let mut cursor: At = (0, 0);
    let mut cache = Lazy::default();
    let mut holes = HoleWalk::new(space);
    let make = |j: usize| space.cut_points(j);
    let total = ctx.trace.moves.len();
    out.hole_moves = vec![false; total];
    out.labels = vec![None; total];
    for (ti, r) in ctx.trace.moves.iter().enumerate() {
        if ti % 4096 == 0 && (ctx.cancel)() {
            return Err(Cancelled { done: ti, total });
        }
        if !ctx.trace.cuts(ctx.prog, r) {
            continue;
        }
        let Some(m) = ctx.trace.mv(ctx.prog, r) else { continue };
        if ctx.over_work() {
            out.stopped = Some(r.line);
            break;
        }
        if r.start_unknown {
            // A cut whose start the read-back cannot place (the program's first move, or the move
            // after a G28/G30/G53 rapid) could cross anything on the way: it is a finding.
            let what = "cuts from a position the read-back cannot place (after a machine-frame move or at the program start)";
            out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, what));
            continue;
        }
        let pts = read_points(m, false);
        let mut local = cursor;
        let mut miss = None;
        for p in &pts {
            match match_point(ctx, space, &mut cache, &make, *p, local) {
                Some(j) => local = j,
                None => {
                    miss = Some(*p);
                    break;
                }
            }
        }
        let section = ctx.prog.sections.get(r.sec);
        match miss {
            None => {
                cursor = local;
                let op = space.cuts.get(cursor.0).map_or(0, |c| c.op);
                if let (Some(slot), Some(c)) = (out.labels.get_mut(ti), space.cuts.get(cursor.0)) {
                    *slot = Some(Label { op: c.op, mi: Some(c.mi) });
                }
                holes.enter_op(space, op);
                holes.compare_unit(ctx, space, section, r, op, out);
            }
            Some(p) => {
                if let Some(op) = holes.hole_motion(ctx, space, m, r, out) {
                    if let Some(flag) = out.hole_moves.get_mut(ti) {
                        *flag = true;
                    }
                    if let Some(slot) = out.labels.get_mut(ti) {
                        *slot = Some(Label { op, mi: None });
                    }
                    if let Some(&first) = space.first_cut.get(op)
                        && first > cursor.0
                    {
                        cursor = (first, 0);
                    }
                    holes.compare_unit(ctx, space, section, r, op, out);
                } else {
                    let low = pts.iter().map(|q| q[2]).fold(p[2], f64::min);
                    let (what, compared) = miss_message(ctx, space, &mut cache, &make, p, low, cursor.0);
                    out.findings.push(ctx.finding(RuleId::PlanMatch, r.line, &what).with(compared));
                }
            }
        }
    }
    out.holes = holes.done();
    Ok(())
}

/// The first plan cut segment at or after `at`, inside the window, that `p` lies on within the tolerance.
fn match_point(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    cache: &mut Lazy,
    make: &dyn Fn(usize) -> Vec<[f64; 3]>,
    p: [f64; 3],
    at: At,
) -> Option<At> {
    let n = space.cuts.len();
    if at.0 >= n || !inside_envelopes(ctx, space, p, at.0, window_end(at.0, n)) {
        return None;
    }
    find_from(ctx, cache, make, n, p, at)
}

/// Fast path: `p` lies inside the envelope (widened by the tolerance) of an op of the window.
fn inside_envelopes(ctx: &mut Ctx<'_>, space: &Space<'_>, p: [f64; 3], cursor: usize, end: usize) -> bool {
    ctx.work = ctx.work.saturating_add(1);
    let lo = space.cuts.get(cursor).map_or(0, |c| c.op);
    let hi = space.cuts.get(end).map_or(lo, |c| c.op);
    (lo..=hi).filter_map(|k| space.op(k)).any(|op| {
        let e = &op.envelope;
        (0..3).all(|a| p[a] >= e.min[a] - ctx.tol && p[a] <= e.max[a] + ctx.tol)
    })
}

/// The message of a read point that matches no plan cut. When it matches in XY only, name both depths
/// and give them as data.
fn miss_message(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    cache: &mut Lazy,
    make: &dyn Fn(usize) -> Vec<[f64; 3]>,
    p: [f64; 3],
    low: f64,
    cursor: usize,
) -> (String, Option<Compared>) {
    let n = space.cuts.len();
    if cursor >= n {
        return (format!("cuts at {}; the plan has no cut left here", fmt_p(p)), None);
    }
    cache.trim(cursor);
    let end = window_end(cursor, n);
    for j in cursor..=end {
        let pts = cache.get(j, make);
        let xy = if let [only] = pts {
            seg_dist_xy(p, *only, *only) <= ctx.tol
        } else {
            pts.windows(2).any(|w| seg_dist_xy(p, w[0], w[1]) <= ctx.tol)
        };
        ctx.work = ctx.work.saturating_add(pts.len() as u64);
        if xy {
            let op = space.cuts.get(j).and_then(|c| space.op(c.op));
            let name = op.map_or("", |o| o.name.as_str());
            let pass = op
                .and_then(|o| o.pass_depths.iter().copied().min_by(|a, b| (a - low).abs().total_cmp(&(b - low).abs())));
            let planned = pass
                .map_or_else(|| "no planned pass".to_string(), |z| format!("the plan's pass is at Z{z:.3}"));
            let compared = pass.and_then(|z| Compared::mm(Quantity::PassDepth, z, low));
            return (format!("cuts at Z{low:.3}; {planned} ({name})"), compared);
        }
    }
    let name = space.cuts.get(cursor).and_then(|c| space.op(c.op)).map_or("", |o| o.name.as_str());
    (format!("cuts off the plan at {} ({name})", fmt_p(p)), None)
}
