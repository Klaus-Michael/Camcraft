//! Certified links and feed-height plunges for 3D finishing (#5837).
//!
//! When caller supplies the model facets and the remaining-stock
//! ceiling (from simulated prior operations or raw stock), internal
//! hops between cut spans keep down along the surface where both model
//! and prior stock certify clearance, or otherwise traverse at a low
//! stock-clear plane instead of climbing to `clearance_z`. Vertical
//! plunges from any hop rapid down to `plunge_height` above local stock
//! before feeding at `plunge_feed`. A link's steep descent feeds at
//! `plunge_feed` too (#8068).
//!
//! Provenance: first principles - ball-radius distance certification
//! against the model triangles (`gaplink::straight_ok`) combined with
//! conservative stock column clearance over the swept footprint
//! (`StockCeiling`). No vendor
//! material consulted.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::gaplink::straight_ok;
use super::grid::SupSet;
use super::params::{chord_budget, Finish3DParams};
use super::support::{ball_clear, build_sups};

/// Remaining-stock queries along a 3D finish path.
pub struct StockCeiling<'a> {
    /// Conservative cylinder ceiling under a circle of tool radius `r`
    /// centred at `q`, used for horizontal `Rapid` traverses and
    /// vertical `Rapid` plunges. `None` falls back to `raw_top_z`.
    pub cylinder_at: &'a dyn Fn(Point2) -> Option<f64>,
    /// Conservative ceiling over the WHOLE footprint that a tool of
    /// radius `r` sweeps along the plan segment `a`-`b` (every stock cell
    /// within the swept capsule, not samples of it), used for the level
    /// rapid of a lowered hop. `None` is no proof: the hop keeps the
    /// clearance plane.
    pub swept_at: &'a dyn Fn(Point2, Point2) -> Option<f64>,
    /// Minimum ball-tip height over remaining stock under a ball of
    /// radius `r` centred laterally at `q`, used for surface-following
    /// `Feed` links. `None` falls back to `raw_top_z`.
    pub ball_at: &'a dyn Fn(Point2) -> Option<f64>,
    /// Raw stock top Z when no prior simulated grid covers `q`.
    pub raw_top_z: f64,
}

impl StockCeiling<'_> {
    fn rapid_z(&self, q: Point2) -> f64 {
        (self.cylinder_at)(q).unwrap_or(self.raw_top_z)
    }
}

struct LinkEnv<'a> {
    r: f64,
    chord: f64,
    p: &'a Finish3DParams,
    sups: &'a SupSet,
    stock: &'a StockCeiling<'a>,
    clip: Option<&'a Region>,
    plunge_height: f64,
}

/// Rewrites internal hops and hop plunges in `path` using `facets`,
/// `stock`, and optional allowed region `clip`. Notes, cycles, and
/// non-hop moves pass through untouched.
pub fn certify_links(
    path: Toolpath,
    facets: &[Triangle],
    p: &Finish3DParams,
    stock: &StockCeiling<'_>,
    clip: Option<&Region>,
    plunge_height: f64,
) -> Toolpath {
    let moves = &path.moves;
    if moves.is_empty()
        || facets.is_empty()
        || !p.tool_diameter.is_finite()
        || p.tool_diameter <= 0.0
        || !plunge_height.is_finite()
    {
        return path;
    }
    let r = p.tool_diameter * 0.5;
    let sups = build_sups(facets, r);
    let env = LinkEnv { r, chord: chord_budget(p), p, sups: &sups, stock, clip, plunge_height };
    let mut out = Vec::with_capacity(moves.len());
    let mut in_cut = false;
    let mut i = 0usize;

    while i < moves.len() {
        if let Some((j, has_plunge)) = parse_hop_block(moves, i) {
            if !has_plunge || (j == moves.len() && !in_cut) {
                out.extend_from_slice(&moves[i..j]);
                i = j;
                continue;
            }
            if !in_cut {
                // Keep initial rapid traverse at clearance (#2901); only
                // lower the plunge start down to feed height over stock.
                out.extend_from_slice(&moves[i..j - 1]);
                emit_plunge(&mut out, moves[j - 1].from, moves[j - 1].to, &env);
                i = j;
                continue;
            }
            let a = moves[i].from;
            let b = moves[j - 1].to;
            if let Some(surf_moves) = try_surface_link(a, b, &env) {
                out.extend(surf_moves);
            } else if env.p.retract_z.is_some() {
                // Explicit retract_z already incorporates finishing3d's
                // model-wall margin; keep its horizontal traverse Z intact
                // so safe walls stay clear and standing stock is still caught.
                out.extend_from_slice(&moves[i..j - 1]);
                emit_plunge(&mut out, moves[j - 1].from, moves[j - 1].to, &env);
            } else {
                emit_certified_hop(&mut out, a, b, &env);
            }
            i = j;
            continue;
        }
        out.push(moves[i]);
        if moves[i].kind != MoveKind::Rapid {
            in_cut = true;
        }
        i += 1;
    }

    Toolpath { moves: out, ..path }
}

fn plain_move(kind: MoveKind, from: Point3, to: Point3, feed: Option<f64>) -> Move {
    Move { rotary: None, kind, from, to, feed, arc: None, axis: None }
}

fn is_plain(m: &Move) -> bool {
    m.arc.is_none()
        && m.rotary.is_none()
        && m.axis.is_none()
        && m.from.is_finite()
        && m.to.is_finite()
}

fn is_vertical_up(m: &Move) -> bool {
    (m.to.x - m.from.x).abs() <= 1e-9
        && (m.to.y - m.from.y).abs() <= 1e-9
        && m.to.z >= m.from.z - 1e-9
}

fn is_vertical_down(m: &Move) -> bool {
    (m.to.x - m.from.x).abs() <= 1e-9
        && (m.to.y - m.from.y).abs() <= 1e-9
        && m.to.z <= m.from.z + 1e-9
}

/// Identifies `(optional vertical Feed up) + Rapids + (optional vertical Plunge)`
/// starting at `i`. Returns `(end_idx, has_plunge)`.
fn parse_hop_block(moves: &[Move], i: usize) -> Option<(usize, bool)> {
    let mut j = i;
    if is_plain(&moves[j])
        && moves[j].kind == MoveKind::Feed
        && is_vertical_up(&moves[j])
        && moves.get(j + 1).is_some_and(|n| is_plain(n) && n.kind == MoveKind::Rapid)
    {
        j += 1;
    }
    let mut rapids = 0usize;
    while j < moves.len() && is_plain(&moves[j]) && moves[j].kind == MoveKind::Rapid {
        rapids += 1;
        j += 1;
    }
    let mut has_plunge = false;
    if j < moves.len()
        && is_plain(&moves[j])
        && moves[j].kind == MoveKind::Plunge
        && is_vertical_down(&moves[j])
    {
        has_plunge = true;
        j += 1;
    }
    (j > i && (rapids > 0 || has_plunge)).then_some((j, has_plunge))
}

fn emit_plunge(out: &mut Vec<Move>, from: Point3, to: Point3, env: &LinkEnv<'_>) {
    let stk = env.stock.rapid_z(Point2::new(to.x, to.y));
    let mod_z = ball_drop_tip_z(to.x, to.y, env.r, to.z, from.z, env.sups).unwrap_or(to.z);
    let mat_top = stk.max(mod_z).max(to.z);
    let feed_z = (mat_top + env.plunge_height.max(0.0)).min(from.z).max(to.z);
    let mid = Point3::new(to.x, to.y, feed_z);
    if from.z - feed_z > 1e-9 {
        out.push(plain_move(MoveKind::Rapid, from, mid, None));
    }
    if feed_z - to.z > 1e-9 {
        out.push(plain_move(MoveKind::Plunge, mid, to, Some(env.p.plunge_feed)));
    }
}

fn emit_certified_hop(out: &mut Vec<Move>, a: Point3, b: Point3, env: &LinkEnv<'_>) {
    let dist = (b.x - a.x).hypot(b.y - a.y);
    let floor_z = a.z.max(b.z);
    // Review 6289838464: never lower a rapid on a sampled bound - a rib
    // narrower than the sample spacing stands between two samples. The
    // ceiling covers the whole swept footprint, or the hop stays high.
    let swept = (env.stock.swept_at)(Point2::new(a.x, a.y), Point2::new(b.x, b.y));
    let low = match swept {
        Some(z) if !z.is_nan() => (z + 1.0).max(floor_z).min(env.p.clearance_z),
        _ => env.p.clearance_z,
    };
    let trav_z = lift_for_model(a, b, low, env.p.clearance_z.max(floor_z), env.r, env.sups);
    let up = Point3::new(a.x, a.y, trav_z);
    if trav_z - a.z > 1e-9 {
        out.push(plain_move(MoveKind::Rapid, a, up, None));
    }
    let over = Point3::new(b.x, b.y, trav_z);
    if dist > 1e-9 {
        out.push(plain_move(MoveKind::Rapid, up, over, None));
    }
    emit_plunge(out, over, b, env);
}

fn traverse_clear_model(a: Point3, b: Point3, z: f64, r: f64, sups: &SupSet) -> bool {
    let p = Point3::new(a.x, a.y, z);
    let q = Point3::new(b.x, b.y, z);
    straight_ok(p, q, r, sups)
}

fn lift_for_model(a: Point3, b: Point3, low: f64, high: f64, r: f64, sups: &SupSet) -> f64 {
    if low >= high || traverse_clear_model(a, b, low, r, sups) {
        return low.min(high);
    }
    if !traverse_clear_model(a, b, high, r, sups) {
        return high;
    }
    let (mut lo, mut hi) = (low, high);
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if traverse_clear_model(a, b, mid, r, sups) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    (hi + 0.05).min(high)
}

fn segment_inside_clip(clip: &Region, a: Point3, b: Point3) -> bool {
    let p = Point2::new(a.x, a.y);
    let q = Point2::new(b.x, b.y);
    let Ok(outside) = clip.clip_polyline(&[p, q], false) else {
        return false;
    };
    outside.into_iter().all(|s| {
        s.windows(2)
            .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
            .sum::<f64>()
            <= 1e-4
    })
}

fn try_surface_link(a: Point3, b: Point3, env: &LinkEnv<'_>) -> Option<Vec<Move>> {
    let p = env.p;
    let dist = (b.x - a.x).hypot(b.y - a.y);
    if dist <= 1e-9 || dist > 2.0 * p.tool_diameter {
        return None;
    }
    if let Some(clip) = env.clip
        && !segment_inside_clip(clip, a, b)
    {
        return None;
    }
    let max_rest = (0.5 * p.tool_diameter).max(1.5);
    let max_z = (a.z.max(b.z) + p.tool_diameter).min(p.top_z.max(a.z.max(b.z)) + 1e-6);
    let max_z = p.retract_z.map_or(max_z, |rz| max_z.min(rz + 1e-9));
    let lo_z = p.bottom_z.min(a.z.min(b.z)) - 1.0;
    let sample_z = |q: Point2| -> Option<f64> {
        let z_mod = ball_drop_tip_z(q.x, q.y, env.r, lo_z, max_z, env.sups)?;
        // Only link along the surface when simulated prior stock certifies q.
        let z_stk = (env.stock.ball_at)(q)?;
        if !z_stk.is_finite() || z_stk - z_mod > max_rest {
            return None;
        }
        let z = if z_stk <= z_mod { z_mod } else { z_stk + 0.05 };
        (z <= max_z).then_some(z)
    };

    let step = env.chord.min(env.r * 0.25).max(0.25);
    let n = ((dist / step).ceil() as usize).clamp(4, 48);
    let mut pts = Vec::with_capacity(n + 1);
    pts.push(a);
    for k in 1..n {
        let t = k as f64 / n as f64;
        let q = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        pts.push(Point3::new(q.x, q.y, sample_z(q)?));
    }
    pts.push(b);

    let refined = refine_surface_polyline(pts, env.r, max_z, env.sups, &sample_z)?;
    let mut out = Vec::with_capacity(refined.len().saturating_sub(1));
    for w in refined.windows(2) {
        if (w[1] - w[0]).dot(w[1] - w[0]) > 1e-18 {
            out.push(plain_move(MoveKind::Feed, w[0], w[1], Some(segment_feed(w[0], w[1], p))));
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The feed of one link segment (#8068). A drop steeper than 45 degrees (the
/// raster's split, and the ramp law's default angle) is a plunge: the link
/// rode over standing stock and goes down into it. It never speeds the link up.
fn segment_feed(from: Point3, to: Point3, p: &Finish3DParams) -> f64 {
    let run = (to.x - from.x).hypot(to.y - from.y);
    if from.z - to.z > run + 1e-9 { p.feed.min(p.plunge_feed) } else { p.feed }
}

fn refine_surface_polyline(
    pts: Vec<Point3>,
    r: f64,
    max_z: f64,
    sups: &SupSet,
    sample_z: &dyn Fn(Point2) -> Option<f64>,
) -> Option<Vec<Point3>> {
    let mut out = Vec::with_capacity(pts.len());
    out.push(pts[0]);
    let mut stack: Vec<(Point3, Point3, u8)> =
        pts.windows(2).rev().map(|w| (w[0], w[1], 0)).collect();
    while let Some((u, v, depth)) = stack.pop() {
        if straight_ok(u, v, r, sups) {
            out.push(v);
            continue;
        }
        if depth >= 4 {
            // Try a slight clearance lift above the chord when facets
            // bow slightly inside the segment at depth limit.
            let mut lifted = None;
            for delta in [0.05, 0.15, 0.35] {
                let mid_xy = Point2::new(0.5 * (u.x + v.x), 0.5 * (u.y + v.y));
                let z = (0.5 * (u.z + v.z) + delta).min(max_z);
                let m = Point3::new(mid_xy.x, mid_xy.y, z);
                if straight_ok(u, m, r, sups) && straight_ok(m, v, r, sups) {
                    lifted = Some(m);
                    break;
                }
            }
            let m = lifted?;
            out.push(m);
            out.push(v);
            continue;
        }
        let mid_xy = Point2::new(0.5 * (u.x + v.x), 0.5 * (u.y + v.y));
        let mz = sample_z(mid_xy)?;
        let m = Point3::new(mid_xy.x, mid_xy.y, mz);
        stack.push((m, v, depth + 1));
        stack.push((u, m, depth + 1));
    }
    Some(out)
}

/// Exact vertical drop tip height at `(x, y)` clearing all facets
/// in `sups` (both shallow and steep) within `[lo_tip, hi_tip]`.
fn ball_drop_tip_z(
    x: f64,
    y: f64,
    r: f64,
    lo_tip: f64,
    hi_tip: f64,
    sups: &SupSet,
) -> Option<f64> {
    if !lo_tip.is_finite() || !hi_tip.is_finite() || lo_tip > hi_tip {
        return None;
    }
    if !ball_clear(Point3::new(x, y, hi_tip + r), sups, r) {
        return None;
    }
    if ball_clear(Point3::new(x, y, lo_tip + r), sups, r) {
        return Some(lo_tip);
    }
    let (mut lo, mut hi) = (lo_tip, hi_tip);
    for _ in 0..18 {
        let mid = 0.5 * (lo + hi);
        if ball_clear(Point3::new(x, y, mid + r), sups, r) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some((hi + 1e-4).min(hi_tip))
}

#[cfg(test)]
#[path = "certified_links_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "link_descent_tests.rs"]
mod descent_tests;
