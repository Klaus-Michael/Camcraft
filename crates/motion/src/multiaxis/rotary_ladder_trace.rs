//! The level above's own cuts under a lead or a lag (#7574).
//!
//! With no lead and no lag a pose is the station radial of its own
//! centre, so a move whose two centres stand outside the level above's
//! floor is that level's own move (`rotary_ladder`'s retrace). A lean
//! breaks that: the pose reads the travel, and a move's start pose is
//! the one the move before it left (or, at a span's start, the pose the
//! plunge took in the air), so the same two centres can sweep another
//! tool. So under a lean the ladder reads the moves themselves: a level
//! is planned once with no such skip, each of its cut chords is matched
//! against the moves the levels above EMITTED - start tip, start pose,
//! end tip, end pose, bit for bit, the very motion the controller ran
//! there, so the very volume it swept - and the level is planned again
//! with the matched chords skipped. The stock a level meets lies inside
//! what every level above left, so a matched chord meets none of it.
//!
//! A chord is matched by its window (its two held ball centres, bit for
//! bit); a window that occurs more than once is matched only when every
//! occurrence is, and a span whose moves the builder did not write one
//! for one (a dropped no-motion move) matches none of its windows. The
//! plan is deterministic, so the second plan holds the same windows.
//!
//! Provenance: our own composition over the kernel's own emission. No
//! vendor material consulted.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::cl::{MoveKind, Toolpath};
use crate::geometry::Point3;

/// A chord's two held ball centres, bit for bit.
pub(super) type Window = [u64; 6];
/// A move's motion: start tip, start pose, end tip, end pose, bit for bit.
pub(super) type Motion = [u64; 12];

/// The cut chords of one plan of a level: each window with the index of
/// the move it wrote (`None`: not one for one).
pub(super) type Trace = RefCell<Vec<(Window, Option<usize>)>>;
/// The windows a plan matched against the levels above (`true` where
/// every occurrence matched).
pub(super) type Retraced = HashMap<Window, bool>;

fn bits(p: Point3) -> [u64; 3] {
    [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]
}

fn window(a: Point3, b: Point3) -> Window {
    let (x, y) = (bits(a), bits(b));
    [x[0], x[1], x[2], y[0], y[1], y[2]]
}

/// Whether the chord `a -> b` is one every occurrence of which a level
/// above cut.
pub(super) fn retraced(m: &Retraced, a: Point3, b: Point3) -> bool {
    m.get(&window(a, b)).copied().unwrap_or(false)
}

/// Writes the windows of `span` with the moves `n0..n1` the emitter
/// wrote for them.
pub(super) fn record(t: &Trace, span: &[Point3], n0: usize, n1: usize) {
    let whole = n1.checked_sub(n0) == Some(span.len().saturating_sub(1));
    let mut t = t.borrow_mut();
    for (i, w) in span.windows(2).enumerate() {
        // Whole: `n0 + i < n1`, so the sum is only taken where it fits.
        t.push((window(w[0], w[1]), whole.then(|| n0 + i)));
    }
}

/// The motion of every cutting move of `path`, by index (`None`: a
/// rapid, an arc, or a move with no pose to read).
pub(super) fn motions(path: &Toolpath) -> Vec<Option<Motion>> {
    let mut held: Option<[f64; 3]> = None;
    path.moves
        .iter()
        .map(|m| {
            let from = held;
            let to = m.axis.or(held);
            held = to;
            let (Some(p0), Some(p1)) = (from, to) else { return None };
            if m.kind == MoveKind::Rapid || m.arc.is_some() {
                return None;
            }
            let (a, b) = (bits(m.from), bits(m.to));
            let (u, v) = (p0.map(f64::to_bits), p1.map(f64::to_bits));
            Some([a[0], a[1], a[2], u[0], u[1], u[2], b[0], b[1], b[2], v[0], v[1], v[2]])
        })
        .collect()
}

/// The windows of `trace` whose moves in `path` (the plan that wrote
/// the trace) the levels above swept exactly; empty when none did.
pub(super) fn matched(trace: &Trace, path: &Toolpath, swept: &HashSet<Motion>) -> Retraced {
    let all = motions(path);
    let mut out: Retraced = HashMap::new();
    for (w, at) in trace.borrow().iter() {
        let hit = at.and_then(|i| all.get(i).copied().flatten()).is_some_and(|k| swept.contains(&k));
        out.entry(*w).and_modify(|v| *v &= hit).or_insert(hit);
    }
    out.retain(|_, v| *v);
    out
}

#[cfg(test)]
#[path = "rotary_ladder_trace_tests.rs"]
mod tests;
