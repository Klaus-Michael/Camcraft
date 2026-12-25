//! Pass starts at on the 3-D rough's levels (#3361): which start side a
//! level's rings take, the notes for a value a level cannot use, and the
//! rings themselves through the 2D ring law (`level_ring_plan`, #3316).
//! Provenance: the 2D law's own (contour-parallel rings as level curves
//! of the distance from one side, Held 1991); no vendor material
//! consulted.

use super::hsm::LevelPlan;
use super::params::Pocket3DParams;

use crate::cl::{MoveKind, PathBuilder};
use crate::entry::chord_hits_plan;
use crate::geo2d::{Point2, Region};
use crate::geometry::Point3;
use crate::machining2d::{
    ARC_FIT_TOL, GenError, PASS_START_NOTE, PASS_START_REST_NOTE, PASS_START_ZIGZAG_NOTE, PassStart, PocketStrategy,
    ProofTally, RINGS_FALLBACK, Seg, StartSide, area_left, chord_clears, crossing_free, fit_arcs_sided, in_air,
    push_segs, uncounted_fallback,
};

/// Said once per path where Adaptive plans its HSM levels with Inside or
/// Outside: the HSM spiral grows out of its entry bore and has no ring
/// order, so the choice is not used there.
pub const PASS_START_ADAPTIVE_NOTE: &str =
    "Pass starts at: the Adaptive (HSM) plan spirals out of its entry bore and has no inside or outside order; the choice is used only by the ring strategies (Waterline, Offset rings)";

/// The level's start side. Rows have no inside or outside, the rest
/// pass walks its own crumbs, and the wrap's developed area ends at the
/// seam, not at a wall: each keeps the Auto order, and a forced value
/// there is said by name, once.
pub(super) fn start_side(
    b: &mut PathBuilder,
    p: &Pocket3DParams,
    (rest, shell, on_wrap): (bool, bool, bool),
    stock: Option<&Region>,
    band: Option<&Region>,
) -> StartSide {
    let forced = p.pass_start != PassStart::Auto;
    if forced && matches!(p.strategy, PocketStrategy::Zigzag | PocketStrategy::Auto) {
        b.note_once(PASS_START_ZIGZAG_NOTE);
    } else if forced && rest {
        b.note_once(PASS_START_REST_NOTE);
    } else if forced && p.strategy == PocketStrategy::Adaptive && !shell {
        b.note_once(PASS_START_ADAPTIVE_NOTE);
    }
    let start = if rest || on_wrap { PassStart::Auto } else { p.pass_start };
    StartSide {
        start,
        stock: if forced { stock.cloned() } else { None },
        around_part: !rest && !shell && !on_wrap && band.is_some() && start != PassStart::Auto,
    }
}

/// The level's rings of `strategy` from `side`. Auto is `plan_passes`
/// byte for byte. The planner's warnings go on the builder once each; a
/// fallback of the completeness guard is said for its level, by Z.
pub(super) fn side_rings(
    b: &mut PathBuilder,
    center: &Region,
    p: &Pocket3DParams,
    strategy: PocketStrategy,
    side: &StartSide,
    z: f64,
) -> Result<Vec<Vec<Point2>>, GenError> {
    let r = p.tool_diameter * 0.5;
    let (passes, notes) = super::super::machining2d::level_ring_plan_links(center, r, p.tiling_step(), p.climb, strategy, side, &p.links)?;
    for n in notes {
        if n.contains(RINGS_FALLBACK) {
            b.note(format!("Z {z:.3}: {n}"));
        } else {
            b.note_once(&n);
        }
    }
    Ok(passes)
}

/// The rings of a level that the HSM plan handed to the Offset rings
/// (#3616). `auto` is the planner's own fallback, the Auto order. Auto
/// returns it byte for byte. Inside and Outside order the Offset rings
/// from `side` at the same step, as the Offset rings strategy does, and
/// say so for the level. #3622: the Adaptive note counts the level, so a
/// fallback of the completeness guard is said without the counted words.
pub(super) fn fallback_rings(
    b: &mut PathBuilder,
    center: &Region,
    p: &Pocket3DParams,
    side: &StartSide,
    z: f64,
    auto: Vec<Vec<Point2>>,
) -> Result<Vec<Vec<Point2>>, GenError> {
    if side.start == PassStart::Auto {
        return Ok(auto);
    }
    let r = p.tool_diameter * 0.5;
    let (passes, notes) = super::super::machining2d::level_ring_plan_links(center, r, p.tiling_step(), p.climb, PocketStrategy::OffsetRings, side, &p.links)?;
    for n in notes {
        if n.contains(RINGS_FALLBACK) {
            b.note(format!("Z {z:.3}: {}", uncounted_fallback(n)));
        } else {
            b.note_once(&n);
        }
    }
    if passes != auto {
        let start = side.start.label();
        b.note(format!("Z {z:.3}: {PASS_START_NOTE} {start}: the Offset rings that cut this level in place of the HSM plan start on that side"));
    }
    Ok(passes)
}

/// The plan of a ring level from `side`. On a plain level (no wrap, not a
/// rest pass) with the stock known, the level is entered by a plunge in
/// the air when its first ring starts there (#1950). The ladder fits its
/// arcs once the passes are seated ([`ring_arcs`]).
pub(super) fn ring_level(
    b: &mut PathBuilder,
    center: &Region,
    p: &Pocket3DParams,
    side: &StartSide,
    z: f64,
    stock: Option<&Region>,
    (off_wrap, rest): (bool, bool),
) -> Result<LevelPlan, GenError> {
    let passes = side_rings(b, center, p, p.strategy, side, z)?;
    let r = p.tool_diameter * 0.5;
    let stock = stock.filter(|_| off_wrap && !rest);
    let air_entry = stock.is_some_and(|s| passes.first().and_then(|w| w.first()).is_some_and(|&e| in_air(s, e, r)));
    Ok(LevelPlan { air_entry, ..LevelPlan::rings(passes, p.helix_radius) })
}

/// #5440: a ring level's passes as arcs, the 2D rings' law (`pocket_emit`:
/// Offset rings and Waterline fit at [`ARC_FIT_TOL`], then the crossing
/// law). A ring on the edge of the cutter-centre area fits on the area's
/// side only (`fit_arcs_sided`, #1579), so no arc cuts past a point the
/// plan proved. The crossing law reads the level as it is posted at `z`:
/// each pass entered from `hop_z` at its start, or fed in from its lead
/// in the air where it has one (`lead`). With the proof's note, when an
/// arc stayed chords.
pub(super) fn ring_arcs(
    center: &Region,
    passes: &[Vec<Point2>],
    (z, hop_z, feed): (f64, f64, f64),
    lead: impl Fn(&[Point2]) -> Option<Point2>,
) -> (Vec<Vec<Seg>>, Option<String>) {
    let mut proof = ProofTally::default();
    let runs: Vec<Vec<Seg>> = passes.iter().map(|w| fit_arcs_sided(w, ARC_FIT_TOL, area_left(center, w))).collect();
    proof.arcs += runs.iter().flatten().filter(|s| matches!(s, Seg::Arc { .. })).count();
    let start = passes.first().and_then(|w| w.first()).map_or(Point3::new(0.0, 0.0, hop_z), |e| Point3::new(e.x, e.y, hop_z));
    let (_, runs) = crossing_free(start, passes, runs, &mut proof, |bb, runs| {
        for (w, segs) in passes.iter().zip(runs) {
            let Some(&s) = w.first() else { continue };
            let a = lead(w).unwrap_or(s);
            let at = bb.at();
            bb.push(MoveKind::Rapid, Point3::new(at.x, at.y, hop_z), None);
            bb.push(MoveKind::Rapid, Point3::new(a.x, a.y, hop_z), None);
            bb.push(MoveKind::Plunge, Point3::new(a.x, a.y, z), Some(feed));
            if a != s {
                bb.push(MoveKind::Feed, Point3::new(s.x, s.y, z), Some(feed));
            }
            push_segs(bb, segs, z, feed);
        }
    });
    (runs, proof.note())
}

/// #5445: where a ring that starts at `s` goes down: in the air beside the
/// stock, then fed in to `s` (a face mill starts clear of the part and
/// feeds in sideways). `s` itself when its tool disc clears the
/// stock ([`in_air`]); else straight out from the stock's nearest edge
/// point to the first point whose disc does - only inside `open`, the
/// level's tool-centre area before earlier operations' cuts trim it, and
/// joined to `s` inside it, so every wall, island and keep-out stands off
/// the lead as it stands off any pass the plan could make there. Only on
/// one convex stock outline with `s` outside it: going straight out, the
/// lead stands farther from every point of the stock than `s` does.
pub(super) fn lead_in(stock: &Region, open: &Region, s: Point2, r: f64) -> Option<Point2> {
    if in_air(stock, s, r) {
        return Some(s);
    }
    let [l] = stock.loops() else { return None };
    let pts = l.points();
    if stock.contains(s) || !convex(pts) {
        return None;
    }
    let q = nearest(pts, s)?;
    let d = (s.x - q.x).hypot(s.y - q.y);
    if d.is_nan() || d <= 1e-9 {
        return None;
    }
    let need = r + AIR_GAP;
    let a = Point2::new(q.x + (s.x - q.x) / d * need, q.y + (s.y - q.y) / d * need);
    (in_air(stock, a, r) && open.contains(a) && chord_clears(open, s, a)).then_some(a)
}

/// [`lead_in`] for the vertex `k` of `pass`, unless the lead crosses a
/// path of the level's `plan` or runs back along the pass's own leg into
/// or out of that vertex: the cut would cross itself there (the
/// verifier's Crossing law).
pub(super) fn ring_lead(stock: &Region, open: &Region, pass: &[Point2], k: usize, r: f64, plan: &[Vec<Point2>]) -> Option<Point2> {
    let s = *pass.get(k)?;
    let a = lead_in(stock, open, s, r).filter(|&a| !chord_hits_plan(a, s, plan))?;
    let l = (a.x - s.x).hypot(a.y - s.y);
    if l.is_nan() || l <= 1e-9 {
        return Some(a);
    }
    let n = pass.len();
    let closed = n > 3 && (pass[0].x - pass[n - 1].x).hypot(pass[0].y - pass[n - 1].y) < 1e-9;
    let next = pass.get(k + 1).copied().or_else(|| closed.then(|| pass[1]));
    let prev = if k > 0 { Some(pass[k - 1]) } else { closed.then(|| pass[n - 2]) };
    let back = |q: Point2| {
        let d = (q.x - s.x).hypot(q.y - s.y);
        d > 1e-9 && ((q.x - s.x) * (a.x - s.x) + (q.y - s.y) * (a.y - s.y)) / (d * l) > 0.999
    };
    (!next.is_some_and(back) && !prev.is_some_and(back)).then_some(a)
}

/// The lead's spare past the tool radius, so the plunge stands off the
/// stock as every check of it reads the disc: the carried-stock law reads
/// it as a 32-chord polygon drawn round it (`top_stock::disc`),
/// r/cos(pi/32) - r past it, 0.12 on a D50 and under this up to a D200.
/// The area law's open reach (`OPEN_AIR`, app) is twice this.
const AIR_GAP: f64 = 0.5;

/// #5445: turn each closed ring that will be entered from above - the
/// level's first, and any whose link from the ring before is not proved
/// at depth (the ladder's own test) - and has no lead at its own start
/// (`lead`: the lead's length at vertex `k` of the pass) to start at the
/// vertex with a lead nearest that start, lead and all: the plan chose
/// its start for the links, so it moves as little as it can. Rings keep
/// their direction; open passes keep their start.
pub(super) fn seat_in_air(center: &Region, passes: &mut [Vec<Point2>], lead: impl Fn(&[Point2], usize) -> Option<f64>) {
    for i in 0..passes.len() {
        let entered = i == 0 || {
            let (e, s) = (passes[i - 1].last().copied(), passes[i].first().copied());
            e.zip(s).is_none_or(|(e, s)| !(chord_clears(center, e, s) && !chord_hits_plan(e, s, passes)))
        };
        let w = &passes[i];
        let closed = w.len() > 3 && w.first().zip(w.last()).is_some_and(|(a, b)| (a.x - b.x).hypot(a.y - b.y) < 1e-9);
        if !entered || !closed {
            continue;
        }
        if lead(w, 0).is_some() {
            continue;
        }
        let s = w[0];
        let cost = |k: usize| lead(w, k).map(|d| d + (w[k].x - s.x).hypot(w[k].y - s.y));
        let best = (1..w.len() - 1).filter_map(|k| cost(k).map(|c| (k, c))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((k, _)) = best {
            let mut t: Vec<Point2> = w[k..w.len() - 1].iter().chain(&w[..k]).copied().collect();
            t.push(t[0]);
            passes[i] = t;
        }
    }
}

/// Whether the loop `pts` turns one way only (collinear runs allowed).
fn convex(pts: &[Point2]) -> bool {
    let n = pts.len();
    let mut sign = 0.0f64;
    for i in 0..n {
        let (a, b, c) = (pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        let cr = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
        if cr.abs() > 1e-9 {
            if sign != 0.0 && cr.signum() != sign {
                return false;
            }
            sign = cr.signum();
        }
    }
    n >= 3 && sign != 0.0
}

/// The nearest point to `s` on the closed loop `pts`.
fn nearest(pts: &[Point2], s: Point2) -> Option<Point2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { (((s.x - a.x) * dx + (s.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            Point2::new(a.x + dx * t, a.y + dy * t)
        })
        .min_by(|p, q| (p.x - s.x).hypot(p.y - s.y).total_cmp(&(q.x - s.x).hypot(q.y - s.y)))
}

#[cfg(test)]
#[path = "level_side_tests.rs"]
mod tests;
