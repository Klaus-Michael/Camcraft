//! Rules `rapid-in-stock` and `clearance`: no rapid runs into the stock off the plan (drilled hole columns excepted, down to the depth cut so far), and travel that the post wrote itself stays above the clearance or retract floor.
//! Provenance: clean-room, from machine-tool handbook practice for rapid traverse, clearance and retract planes and canned-cycle R planes (RS-274/NGC, NISTIR 6556, G81-G89 with G98/G99); CamCraft's own read-back contract (plan of #5761).

use std::collections::HashMap;

use camcraft_cl::cl::{Move, MoveKind};

use super::check::{Cancelled, OpContext, StockBox};
use super::compared::{Compared, Quantity};
use super::flatten::{to_arr, Z_EPS};
use super::matcher::MatchOut;
use super::rapid_path::{seg_rect_dist_xy, RapidAt, RapidPath};
use super::report::{Finding, RuleId};
use super::known::{src_line, Known};
use super::space::{Ctx, Space};

/// What the walk of the two motion rules found.
#[derive(Default)]
pub(crate) struct MotionOut {
    pub findings: Vec<Finding>,
    /// `rapid-in-stock` did not judge every rapid; the first reason.
    pub rapid_unjudged: Option<String>,
    /// `clearance` did not judge every travel; the first reason.
    pub clearance_unjudged: Option<String>,
    /// The line where the walk stopped at its work limit.
    pub stopped: Option<usize>,
}

/// One read rapid, as the two rules see it.
struct Rapid {
    line: usize,
    from: [f64; 3],
    to: [f64; 3],
    start_unknown: bool,
    /// The X and Y of the end are program values (not an assumed reference after an unknown start).
    xy_known: bool,
    /// The op of the next matched cutting move (the last op when none follows).
    op: usize,
    /// The op of the matched cutting move before it.
    prev: Option<usize>,
    on_plan: bool,
}

impl Rapid {
    fn low(&self) -> f64 {
        if self.start_unknown { self.to[2] } else { self.from[2].min(self.to[2]) }
    }

    fn xy_travel(&self) -> f64 {
        (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1])
    }
}

/// The walk of `rapid-in-stock` and `clearance` over every read rapid that is not a machine-frame rapid.
pub(crate) fn rules_motion(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    ops: &[OpContext],
    mo: &MatchOut,
    slack: f64,
    out: &mut MotionOut,
) -> Result<(), Cancelled> {
    let next_op = next_ops(mo);
    let last_op = space.plan.ops.len().checked_sub(1);
    let rapids = RapidPath::new(space.plan);
    let mut at: RapidAt = (0, 0.0);
    let mut prev = None;
    let mut known = Known::new(ctx.trace.klartext);
    let mut lows: HashMap<(usize, usize), f64> = HashMap::new();
    let total = ctx.trace.moves.len();
    for (ti, r) in ctx.trace.moves.iter().enumerate() {
        if ti % 4096 == 0 && (ctx.cancel)() {
            return Err(Cancelled { done: ti, total });
        }
        let st = known.step(r, ctx.lines);
        if let Some(line) = st.z_lost {
            // A G53 move to a Z below 0: the dive and the height after it cannot be judged.
            let why = format!("line {}: the Z after {} is not known", line.max(1), src_line(ctx.lines, line).trim());
            out.rapid_unjudged.get_or_insert_with(|| why.clone());
            out.clearance_unjudged.get_or_insert(why);
        }
        let Some(m) = ctx.trace.mv(ctx.prog, r) else { continue };
        if ctx.trace.cuts(ctx.prog, r) {
            if let Some(l) = mo.labels.get(ti).copied().flatten() {
                prev = Some(l.op);
                let hole = cut_in_holes(ctx, space, l.op, m, !all(st.before), &mut lows);
                match (l.mi, hole) {
                    (Some(mi), _) => at = rapids.after_cut(l.op, mi, at),
                    (None, Some(ci)) => at = rapids.after_hole(l.op, ci, at),
                    (None, None) => {}
                }
            }
            continue;
        }
        if m.kind != MoveKind::Rapid {
            continue;
        }
        if ctx.over_work() {
            out.stopped = Some(r.line);
            break;
        }
        let mut to = to_arr(m.to);
        let (from, start_unknown, xy_known) = if r.machine_frame {
            // A machine-frame rapid that moves X or Y from a known Z is judged at its start Z, with its
            // XY path unknown: a move to the reference goes up, so the start is its lowest point. A
            // `G53` move to a Z below 0 can go lower, which read-back cannot know.
            let any = st.written.iter().any(|w| *w);
            if !(st.written[0] || st.written[1] || !any) {
                continue;
            }
            if !st.before[2] {
                if !st.z_stated {
                    let why = format!("line {}: travel before the program states a Z", r.line.max(1));
                    out.rapid_unjudged.get_or_insert_with(|| why.clone());
                    out.clearance_unjudged.get_or_insert(why);
                }
                continue;
            }
            let f = to_arr(m.from);
            to = [to[0], to[1], f[2]];
            (f, false, false)
        } else if !st.after[2] {
            // Z unknown: at the machine's reference height after a reference return; travel before the
            // program states any Z starts from a height set by hand; else the Z is not known.
            let why = if !st.z_stated && (st.written[0] || st.written[1]) {
                Some(format!("line {}: travel before the program states a Z", r.line.max(1)))
            } else if !st.z_reference {
                Some(format!("line {}: the tool is at a Z read-back cannot know (after a G53 move below Z0)", r.line.max(1)))
            } else {
                None
            };
            if let Some(why) = why {
                out.rapid_unjudged.get_or_insert_with(|| why.clone());
                out.clearance_unjudged.get_or_insert(why);
            }
            continue;
        } else if all(st.before) {
            (to_arr(m.from), false, st.after[0] && st.after[1])
        } else {
            (to, true, st.after[0] && st.after[1])
        };
        let Some(op) = next_op.get(ti).copied().flatten().or(last_op) else {
            let why = "the plan has no operation".to_string();
            out.rapid_unjudged.get_or_insert_with(|| why.clone());
            out.clearance_unjudged.get_or_insert(why);
            continue;
        };
        // Start and end; the planned corners between them must lie on the move (`RapidPath::on_plan`),
        // which also holds every point in between, so no midpoint is tested.
        let pts: Vec<[f64; 3]> = if start_unknown { vec![to] } else { vec![from, to] };
        // A rapid from an unknown place that moves X or Y is not the planned travel, whatever its end.
        let travels_from_unknown = start_unknown && (st.written[0] || st.written[1]);
        let on_plan = !r.machine_frame && !travels_from_unknown && rapids.on_plan(ctx, &mut at, &pts, from, to);
        let rapid = Rapid { line: r.line, from, to, start_unknown, xy_known, op, prev, on_plan };
        rapid_in_stock(ctx, space, ops, &rapid, &lows, slack, out);
        clearance(ctx, space, &rapid, out);
    }
    Ok(())
}

fn all(k: [bool; 3]) -> bool {
    k.iter().all(|v| *v)
}

/// Push a finding unless one of the same rule is already on its line (a line read as several moves).
fn push_once(out: &mut MotionOut, f: Finding) {
    let dup = out.findings.iter().rev().take_while(|l| l.line == f.line).any(|l| l.rule == f.rule);
    if !dup {
        out.findings.push(f);
    }
}

/// For each read move: the op of the next matched cutting move at or after it.
fn next_ops(mo: &MatchOut) -> Vec<Option<usize>> {
    let mut out = vec![None; mo.labels.len()];
    let mut next = None;
    for (i, l) in mo.labels.iter().enumerate().rev() {
        if let Some(l) = l {
            next = Some(l.op);
        }
        if let Some(slot) = out.get_mut(i) {
            *slot = next;
        }
    }
    out
}

/// A matched vertical cutting move at the XY of a planned cycle of its op deepens that hole.
/// Returns the first such cycle.
fn cut_in_holes(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    op: usize,
    m: &Move,
    start_unknown: bool,
    lows: &mut HashMap<(usize, usize), f64>,
) -> Option<usize> {
    let (a, b) = (to_arr(m.from), to_arr(m.to));
    if m.arc.is_some() || (!start_unknown && (b[0] - a[0]).hypot(b[1] - a[1]) > ctx.tol) {
        return None;
    }
    let low = if start_unknown { b[2] } else { a[2].min(b[2]) };
    let plan = space.op(op)?;
    let mut first = None;
    for (ci, c) in plan.cycles.iter().enumerate() {
        ctx.work = ctx.work.saturating_add(1);
        if (b[0] - c.xy[0]).hypot(b[1] - c.xy[1]) <= ctx.tol {
            let slot = lows.entry((op, ci)).or_insert(low);
            *slot = slot.min(low);
            first.get_or_insert(ci);
        }
    }
    first
}

fn stock_ok(s: &StockBox) -> bool {
    (0..3).all(|a| s.min[a].is_finite() && s.max[a].is_finite() && s.min[a] <= s.max[a])
}

fn rapid_in_stock(
    ctx: &mut Ctx<'_>,
    space: &Space<'_>,
    ops: &[OpContext],
    r: &Rapid,
    lows: &HashMap<(usize, usize), f64>,
    slack: f64,
    out: &mut MotionOut,
) {
    let Some(oc) = ops.get(r.op) else { return };
    let Some(stock) = oc.stock.filter(stock_ok) else {
        out.rapid_unjudged.get_or_insert_with(|| "the setup states no stock".to_string());
        return;
    };
    if !(oc.tool_radius.is_finite() && oc.tool_radius >= 0.0) {
        out.rapid_unjudged.get_or_insert_with(|| "the tool radius is not a length".to_string());
        return;
    }
    let low = r.low();
    if low >= stock.max[2] - slack - Z_EPS {
        return;
    }
    let (a, b) = if r.start_unknown { (r.to, r.to) } else { (r.from, r.to) };
    if r.xy_known && seg_rect_dist_xy(a, b, stock.min, stock.max) > oc.tool_radius + ctx.tol {
        return;
    }
    if r.on_plan {
        return;
    }
    let name = space.op(r.op).map_or("", |o| o.name.as_str());
    let what = match hole_column(ctx, space, r, lows) {
        Some(Ok(())) => return,
        Some(Err(what)) => what,
        None => format!("rapids to Z{low:.3} inside the stock (top Z{:.3}) off the plan ({name})", stock.max[2]),
    };
    push_once(out, ctx.finding(RuleId::RapidInStock, r.line, &what));
}

/// A vertical rapid at the XY of a planned cycle of its op: upward is allowed, downward only to the
/// lowest Z cut so far in that hole. At a hole of the op before it (another tool, maybe a smaller one)
/// only upward is allowed: the retract out of the last hole. `None`: the rapid is in no hole column.
fn hole_column(ctx: &mut Ctx<'_>, space: &Space<'_>, r: &Rapid, lows: &HashMap<(usize, usize), f64>) -> Option<Result<(), String>> {
    if !r.xy_known || (!r.start_unknown && r.xy_travel() > ctx.tol) {
        return None;
    }
    let up = !r.start_unknown && r.to[2] >= r.from[2] - Z_EPS;
    let mut seen = None;
    for k in [r.prev, Some(r.op)].into_iter().flatten() {
        let Some(plan) = space.op(k) else { continue };
        for (ci, c) in plan.cycles.iter().enumerate() {
            ctx.work = ctx.work.saturating_add(1);
            if (r.to[0] - c.xy[0]).hypot(r.to[1] - c.xy[1]) > ctx.tol {
                continue;
            }
            let cut = lows.get(&(k, ci)).copied();
            let down_ok = k == r.op && cut.is_some_and(|z| r.to[2] >= z - ctx.tol);
            if up || down_ok {
                return Some(Ok(()));
            }
            seen.get_or_insert_with(|| {
                let depth = cut.map_or_else(|| "is not cut yet".to_string(), |z| format!("is cut to Z{z:.3} so far"));
                format!(
                    "rapids down to Z{:.3} in the hole at X{:.3} Y{:.3}; the hole {depth} ({})",
                    r.to[2], c.xy[0], c.xy[1], plan.name
                )
            });
        }
    }
    seen.map(Err)
}

fn clearance(ctx: &Ctx<'_>, space: &Space<'_>, r: &Rapid, out: &mut MotionOut) {
    if r.on_plan || (r.xy_known && !r.start_unknown && r.xy_travel() <= ctx.tol) {
        return;
    }
    let Some(plan) = space.op(r.op) else { return };
    let (floor, which, quantity) = match r.prev {
        Some(p) if p == r.op => (plan.retract_z, "retract", Quantity::RetractHeight),
        _ => (plan.clearance_z, "clearance", Quantity::ClearanceHeight),
    };
    let low = r.low();
    if low.is_nan() || low < floor - ctx.tol {
        let what = format!("travels at Z{low:.3}, below the {which} height Z{floor:.3} ({})", plan.name);
        push_once(out, ctx.finding(RuleId::Clearance, r.line, &what).with(Compared::mm(quantity, floor, low)));
    }
}
