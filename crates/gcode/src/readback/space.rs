//! The shared state of one read-back walk: the plan's cutting moves and cycles in order, the lazy flatten window, the work counter and the program lines.
//! Provenance: clean-room, CamCraft's own read-back contract (plan of #5761); RS-274/NGC (NISTIR 6556) arc semantics through `crates/cl`.

use std::collections::VecDeque;

use camcraft_cl::cl::{Move, MoveKind};
use camcraft_cl::geometry::Point3;

use super::check::OpContext;
use super::flatten::{flatten, seg_dist, WINDOW};
use super::plan::{ExpectedPlan, OpPlan, PlanKind};
use super::report::{Finding, RuleId};
use super::trace::Trace;
use crate::types::ParsedProgram;

/// One planned cutting move (not hole motion) in the search space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub op: usize,
    pub mi: usize,
    pub from: [f64; 3],
}

/// One planned cycle in the search space.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hole {
    pub op: usize,
    pub ci: usize,
}

/// A bounded window of flattened moves, keyed by their index in a list.
/// It holds the moves from `base` on; the caller trims it to its cursor.
#[derive(Default)]
pub(crate) struct Lazy {
    base: usize,
    items: VecDeque<Vec<[f64; 3]>>,
}

impl Lazy {
    pub fn trim(&mut self, cursor: usize) {
        if cursor < self.base {
            self.items.clear();
            self.base = cursor;
        }
        while self.base < cursor && !self.items.is_empty() {
            self.items.pop_front();
            self.base = self.base.saturating_add(1);
        }
        if self.items.is_empty() {
            self.base = cursor;
        }
    }

    /// The points of move `j` (at or after the trimmed cursor), made by `make` when not held yet.
    pub fn get(&mut self, j: usize, make: &dyn Fn(usize) -> Vec<[f64; 3]>) -> &[[f64; 3]] {
        if j < self.base {
            self.items.clear();
            self.base = j;
        }
        while self.base.saturating_add(self.items.len()) <= j {
            let next = self.base.saturating_add(self.items.len());
            self.items.push_back(make(next));
        }
        self.items.get(j - self.base).map_or(&[], Vec::as_slice)
    }
}

/// The plan, split into the two ordered search spaces.
pub(crate) struct Space<'a> {
    pub plan: &'a ExpectedPlan,
    /// The caller's data for each op, same order.
    pub ops: &'a [OpContext],
    pub cuts: Vec<Cut>,
    /// For op `k`: the index of the first cut of op `k` or later.
    pub first_cut: Vec<usize>,
    pub holes: Vec<Hole>,
    /// For op `k`: the index of the first hole of op `k` or later.
    pub first_hole: Vec<usize>,
}

impl<'a> Space<'a> {
    pub fn new(plan: &'a ExpectedPlan, ops: &'a [OpContext]) -> Self {
        let mut cuts = Vec::new();
        let mut holes = Vec::new();
        let mut first_cut = Vec::with_capacity(plan.ops.len());
        let mut first_hole = Vec::with_capacity(plan.ops.len());
        for (op, p) in plan.ops.iter().enumerate() {
            first_cut.push(cuts.len());
            first_hole.push(holes.len());
            let mut from = p.start;
            for (mi, m) in p.moves.iter().enumerate() {
                if m.kind == PlanKind::Cut {
                    cuts.push(Cut { op, mi, from });
                }
                from = m.to;
            }
            holes.extend((0..p.cycles.len()).map(|ci| Hole { op, ci }));
        }
        Space { plan, ops, cuts, first_cut, holes, first_hole }
    }

    pub fn op(&self, k: usize) -> Option<&'a OpPlan> {
        self.plan.ops.get(k)
    }

    /// The planned move of cut `j` as a CL move in the work frame.
    pub fn cut_move(&self, j: usize) -> Option<Move> {
        let c = self.cuts.get(j)?;
        let pm = self.op(c.op)?.moves.get(c.mi)?;
        let mut m = Move::new(MoveKind::Feed, pt(c.from), pt(pm.to), None);
        m.arc = pm.arc;
        Some(m)
    }

    /// Cut `j` runs on into cut `j + 1`: the same op, with no planned travel between them.
    pub fn joined(&self, j: usize) -> bool {
        match (self.cuts.get(j), self.cuts.get(j.saturating_add(1))) {
            (Some(a), Some(b)) => a.op == b.op && b.mi == a.mi.saturating_add(1),
            _ => false,
        }
    }

    /// The points of cut `j` in travel order (start, chord ends, end).
    pub fn cut_points(&self, j: usize) -> Vec<[f64; 3]> {
        self.cut_move(j).map_or_else(Vec::new, |m| flatten(&m))
    }
}

pub(crate) fn pt(a: [f64; 3]) -> Point3 {
    Point3::new(a[0], a[1], a[2])
}

/// The shared state of the walks over one program.
pub(crate) struct Ctx<'a> {
    pub prog: &'a ParsedProgram,
    pub trace: &'a Trace,
    pub lines: &'a [&'a str],
    pub tol: f64,
    pub work: u64,
    pub max_work: u64,
    pub cancel: &'a dyn Fn() -> bool,
}

impl Ctx<'_> {
    pub fn over_work(&self) -> bool {
        self.work > self.max_work
    }

    /// The first segment of the polyline `pts` (one point = that point), from segment `s0` on,
    /// that `p` lies on within the tolerance. Each distance test counts as work.
    pub fn near_from(&mut self, p: [f64; 3], pts: &[[f64; 3]], s0: usize) -> Option<usize> {
        if let [only] = pts {
            self.work = self.work.saturating_add(1);
            return (s0 == 0 && seg_dist(p, *only, *only) <= self.tol).then_some(0);
        }
        let segs = pts.len().saturating_sub(1);
        (s0..segs).find(|&s| {
            self.work = self.work.saturating_add(1);
            matches!((pts.get(s), pts.get(s + 1)), (Some(a), Some(b)) if seg_dist(p, *a, *b) <= self.tol)
        })
    }

    /// A finding whose message starts with the quoted source line, cut to 80 characters.
    pub fn finding(&self, rule: RuleId, line: usize, what: &str) -> Finding {
        Finding { rule, line: line.max(1), message: quote(self.lines, line, what), compared: None }
    }

    pub fn stop_reason(&self, line: usize) -> String {
        format!("read-back stopped at its work limit (line {} of {})", line.max(1), self.lines.len())
    }
}

/// `"<source line, cut to 80 characters>": <what>`; `line` is 1-based in `lines`.
pub(crate) fn quote(lines: &[&str], line: usize, what: &str) -> String {
    let src = line.checked_sub(1).and_then(|i| lines.get(i)).map_or("", |s| s.trim());
    let quoted: String = src.chars().take(80).collect();
    format!("\"{quoted}\": {what}")
}

/// A cursor in an ordered list of polylines: the move, then the segment inside it.
pub(crate) type At = (usize, usize);

/// The first segment at or after `at`, inside the window of moves that starts at `at.0`, that `p`
/// lies on within the tolerance. The search never goes back, so a point of a long arc moves the
/// cursor a little and the end point is never far ahead.
pub(crate) fn find_from(
    ctx: &mut Ctx<'_>,
    cache: &mut Lazy,
    make: &dyn Fn(usize) -> Vec<[f64; 3]>,
    n: usize,
    p: [f64; 3],
    at: At,
) -> Option<At> {
    if at.0 >= n {
        return None;
    }
    cache.trim(at.0);
    (at.0..=window_end(at.0, n)).find_map(|j| {
        let s0 = if j == at.0 { at.1 } else { 0 };
        let pts = cache.get(j, make);
        ctx.near_from(p, pts, s0).map(|s| (j, s))
    })
}

/// The last index of a window that starts at `cursor` in a list of `n`.
pub(crate) fn window_end(cursor: usize, n: usize) -> usize {
    cursor.saturating_add(WINDOW).min(n.saturating_sub(1))
}

pub(crate) fn fmt_p(p: [f64; 3]) -> String {
    format!("X{:.3} Y{:.3} Z{:.3}", p[0], p[1], p[2])
}
