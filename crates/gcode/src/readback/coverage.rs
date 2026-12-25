//! Rule `coverage`: the program cuts everything that the plan does. The ordered walk of `plan-match` the other way, plan to program, and the depth of each planned hole.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); RS-274/NGC (NISTIR 6556) motion and canned-cycle semantics.

use super::check::Cancelled;
use super::compared::{Compared, Quantity};
use super::matcher::read_points;
use super::matcher_holes::Holes;
use super::report::{Finding, RuleId};
use super::space::{find_from, fmt_p, window_end, At, Ctx, Lazy, Space};

#[derive(Default)]
pub(crate) struct CoverOut {
    pub findings: Vec<Finding>,
    pub stopped: Option<usize>,
}

/// A run of planned moves that the program does not cut, all after the same read line.
struct Run {
    line: usize,
    after: bool,
    to: [f64; 3],
    op: String,
    count: usize,
}

/// The walk of `coverage`: every point of every planned cut (start, arc chord ends or straight midpoint,
/// end), in order, lies on a read cutting move at or after the read cursor, inside a window of read moves.
/// Hole motion is left out here; it is judged by cycle. Where the plan is continuous (inside one planned
/// move, or from one planned cut into the next with no planned travel between), the read path between two
/// matched points must be continuous too: no rapid or other move between two read cutting moves. After a
/// miss the walk is not anchored, and the next planned cut may start anywhere in the window.
/// Every planned cycle reaches its bottom.
pub(crate) fn coverage(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    holes: &Holes,
    hole_moves: &[bool],
    out: &mut CoverOut,
) -> Result<(), Cancelled> {
    let (prog, trace) = (ctx.prog, ctx.trace);
    let read: Vec<usize> = (0..trace.moves.len())
        .filter(|&i| !hole_moves.get(i).copied().unwrap_or(false))
        .filter(|&i| trace.moves.get(i).is_some_and(|r| trace.cuts(prog, r)))
        .collect();
    let make = |j: usize| {
        read.get(j)
            .and_then(|&ti| trace.moves.get(ti))
            .and_then(|r| trace.mv(prog, r).map(|m| read_points(m, r.start_unknown)))
            .unwrap_or_default()
    };
    // Read cutting move k+1 follows k with no other move between, and its start is known.
    let joined = |k: usize| match (read.get(k), read.get(k.saturating_add(1))) {
        (Some(&a), Some(&b)) => b == a.saturating_add(1) && trace.moves.get(b).is_some_and(|r| !r.start_unknown),
        _ => false,
    };
    let line_of = |j: usize| read.get(j).and_then(|&ti| trace.moves.get(ti)).map_or(1, |r| r.line);
    let mut cache = Lazy::default();
    let mut cursor: At = (0, 0);
    let mut anchored = false;
    let mut covered_before = false;
    let mut last_cut: Option<usize> = None;
    let mut run: Option<Run> = None;
    let total = space.cuts.len();
    for j in 0..total {
        if j % 4096 == 0 && (ctx.cancel)() {
            return Err(Cancelled { done: j, total });
        }
        if ctx.over_work() {
            flush(ctx, &mut run, out);
            out.stopped = Some(line_of(cursor.0));
            return Ok(());
        }
        let continues = anchored && j > 0 && last_cut == Some(j - 1) && space.joined(j - 1);
        let pts = space.cut_move(j).map_or_else(Vec::new, |m| read_points(&m, false));
        let walk = Walk { make: &make, joined: &joined, n: read.len() };
        if let Some(local) = cover_cut(ctx, &mut cache, &walk, &pts, cursor, continues) {
            flush(ctx, &mut run, out);
            cursor = local;
            anchored = true;
            covered_before = true;
            last_cut = Some(j);
            continue;
        }
        anchored = false;
        let Some(c) = space.cuts.get(j) else { continue };
        let op = space.op(c.op).map_or(String::new(), |o| o.name.clone());
        let to = space.op(c.op).and_then(|o| o.moves.get(c.mi)).map_or([0.0; 3], |m| m.to);
        let (line, after) = if covered_before { (line_of(cursor.0), true) } else { (line_of(0), false) };
        match &mut run {
            Some(r) if r.line == line && r.after == after => r.count = r.count.saturating_add(1),
            _ => {
                flush(ctx, &mut run, out);
                run = Some(Run { line, after, to, op, count: 1 });
            }
        }
    }
    flush(ctx, &mut run, out);
    cover_holes(ctx, space, holes, out);
    Ok(())
}

/// The read cutting moves as the walk of `coverage` sees them.
struct Walk<'w> {
    /// The points of read cutting move `k`.
    make: &'w dyn Fn(usize) -> Vec<[f64; 3]>,
    /// Read cutting move `k + 1` follows `k` with no other move between.
    joined: &'w dyn Fn(usize) -> bool,
    n: usize,
}

/// Where the read path cuts all `pts` of one planned cut in order from `cursor`, or `None`.
/// Every point after the first follows the one before it on a continuous read path; the first does too
/// when the plan `continues` from the cut before. A first point can lie on more than one read cut: a
/// stepped plunge retraces one XY column, so the start of a later step also lies on the feed of the step
/// before it (#6558). Each later place of the first point inside the window is tried, in order, until the
/// rest follows; the cursor never goes back, so the planned order is still kept.
fn cover_cut(
    ctx: &mut Ctx<'_>,
    cache: &mut Lazy,
    walk: &Walk<'_>,
    pts: &[[f64; 3]],
    cursor: At,
    continues: bool,
) -> Option<At> {
    let Some((first, rest)) = pts.split_first() else { return Some(cursor) };
    let last = window_end(cursor.0, walk.n);
    let mut from = cursor;
    loop {
        let start = find_from(ctx, cache, walk.make, walk.n, *first, from)?;
        // A later start only widens the gap from the cursor: when that gap is not continuous, no start is.
        if start.0 > last || (continues && !(cursor.0..start.0).all(walk.joined)) {
            return None;
        }
        if let Some(end) = follow(ctx, cache, walk, rest, start) {
            return Some(end);
        }
        if ctx.over_work() {
            return None;
        }
        from = (start.0, start.1.saturating_add(1));
    }
}

/// Every point of `pts` in order from `at`, each on a continuous read path from the one before.
fn follow(ctx: &mut Ctx<'_>, cache: &mut Lazy, walk: &Walk<'_>, pts: &[[f64; 3]], at: At) -> Option<At> {
    let mut local = at;
    for p in pts {
        let next = find_from(ctx, cache, walk.make, walk.n, *p, local)?;
        if !(local.0..next.0).all(walk.joined) {
            return None;
        }
        local = next;
    }
    Some(local)
}

/// One finding for a run of planned moves that the program does not cut.
fn flush(ctx: &Ctx<'_>, run: &mut Option<Run>, out: &mut CoverOut) {
    let Some(r) = run.take() else { return };
    let at = if r.after { "after" } else { "before" };
    let more = if r.count > 1 { format!(" and the {} planned moves after it", r.count - 1) } else { String::new() };
    let what = format!("{at} line {}: the program does not cut the planned move to {}{more} of {}", r.line, fmt_p(r.to), r.op);
    out.findings.push(ctx.finding(RuleId::Coverage, r.line, &what));
}

/// Each planned cycle has hole motion that reaches its bottom within the tolerance.
fn cover_holes(ctx: &Ctx<'_>, space: &Space<'_>, holes: &Holes, out: &mut CoverOut) {
    let mut last_line = ctx.trace.moves.iter().find(|r| ctx.trace.cuts(ctx.prog, r)).map_or(1, |r| r.line);
    for (k, h) in space.holes.iter().enumerate() {
        let Some(op) = space.op(h.op) else { continue };
        let Some(c) = op.cycles.get(h.ci) else { continue };
        let low = holes.low.get(k).copied().flatten();
        let line = holes.line.get(k).copied().flatten();
        let hole = format!("X{:.3} Y{:.3}", c.xy[0], c.xy[1]);
        match (low, line) {
            (Some(z), Some(l)) => {
                if z > c.bottom_z + ctx.tol {
                    let what = format!("drills the hole at {hole} to Z{z:.3}; the plan's bottom is Z{:.3} ({})", c.bottom_z, op.name);
                    let compared = Compared::mm(Quantity::HoleBottom, c.bottom_z, z);
                    out.findings.push(ctx.finding(RuleId::Coverage, l, &what).with(compared));
                }
                last_line = l;
            }
            _ => {
                let what = format!(
                    "after line {last_line}: the program does not drill the planned hole at {hole} to Z{:.3} ({})",
                    c.bottom_z, op.name
                );
                out.findings.push(ctx.finding(RuleId::Coverage, last_line, &what));
            }
        }
    }
}
