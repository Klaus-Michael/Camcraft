//! The reach law of the trochoidal slot's forward step (#8137): how high a
//! cusp the loops leave on the channel's walls, and the step past which
//! that cusp is refused by name.
//!
//! Derivation. Each front arc meets a wall of the loop band at one point.
//! Between two of those points `S` apart the wall is cut only by the
//! round of the tool, so a cusp stands there. Its height at a wall point
//! is the first cut along the wall's inward normal - square to the wall,
//! not the slant to the nearest tool centre: two tool rounds `S` apart,
//! each tangent to the wall, leave `r - sqrt(r^2 - (S/2)^2)` of material
//! standing between them. Every gap between two neighbours that touch the
//! wall is read: the bore to the first loop, each loop to the next, the
//! last loop to the cap (the bore's to the cap when there are no loops).
//! A wall point no tool centre's round reaches reads as the full channel
//! width: full-height material between the bands the tool cuts.
//!
//! The permitted cusp is `(1 - sqrt(3)/2) r`, 6.7 % of the tool diameter:
//! what a forward step of one tool radius leaves square to the wall. One
//! tool radius of radial bite is a quarter turn of contact; in the issue's
//! 16 mm channel the default 90 degree engagement limit cuts the step well
//! under it (12 mm to 1.77 mm). On a wide channel the bore's gap to the
//! first loop spans `spacing + back`, wider than one radius, and the law
//! names a step shorter than one radius there. A cusp of the permitted
//! height is a normal allowance for one finishing contour. A cusp over
//! [`NOTED_PER_D`] of the tool diameter is named in a note.
//!
//! Provenance: our own; plain geometry of circles on our own loop layout
//! (`trochoid_loops`). No vendor material consulted.

use crate::geo2d::Point2;

use super::face::GenError;
use super::trochoid_loops::{END_DEG, El, Layout, Piece, dist};

/// A cusp over this share of the tool diameter is worth a note.
const NOTED_PER_D: f64 = 0.02;

/// Wall points read between two neighbours.
const SAMPLES: usize = 32;

/// The highest cusp (mm) the loops may leave on a wall.
///
/// What a forward step of one tool radius leaves square to the wall: two
/// tool rounds `r` apart, each tangent to the wall, stand `r -
/// sqrt(r^2 - (r/2)^2)` = `(1 - sqrt(3)/2) r` of material between them.
pub(super) fn permitted_cusp(tool_diameter: f64) -> f64 {
    0.5 * tool_diameter * (1.0 - 0.5 * 3.0f64.sqrt())
}

/// The height (mm) of the highest cusp `lay` leaves on a wall.
pub(super) fn wall_cusp(lay: &Layout, r: f64) -> f64 {
    let n = lay.loops.min(lay.pieces.len());
    let loops = &lay.pieces[..n];
    let cap = &lay.pieces[n..];
    let full = 2.0 * (lay.b + r);
    // The bore as a virtual piece: the full circle the tool walks at the
    // chain's start. The circle meets the walls tangentially, so its wall
    // normals are the radials at its two wall points, not `normal()`'s
    // END_DEG turn.
    let bore = Piece {
        start: lay.entry,
        cut: vec![
            El::Arc { center: lay.c0, to: lay.opposite, ccw: lay.ccw },
            El::Arc { center: lay.c0, to: lay.entry, ccw: lay.ccw },
        ],
    };
    let n_opposite = radial(lay.c0, lay.opposite);
    let mut worst = 0.0f64;
    // The bore's gap to the first loop, on both walls. The lead's wall is
    // cut by the lead along it; the far wall is not.
    if let Some(first) = loops.first()
        && let Some(nf) = normal(first, lay.ccw)
    {
        let near: Vec<&Piece> = std::iter::once(&bore).chain(loops.iter().take(4)).collect();
        worst = worst.max(read_gap(lay.opposite, first.end(), n_opposite, nf, 1.0, &near, None, r, full));
        worst = worst.max(read_gap(lay.entry, first.start, n_opposite, nf, -1.0, &near, Some((lay.entry, first.start)), r, full));
    }
    // Each loop to the next, on both walls.
    for k in 1..n {
        let (a, b) = (&loops[k - 1], &loops[k]);
        let (Some(na), Some(nb)) = (normal(a, lay.ccw), normal(b, lay.ccw)) else { continue };
        let near: Vec<&Piece> = loops[k.saturating_sub(3)..(k + 3).min(n)].iter().collect();
        // The far wall, where the arcs end.
        worst = worst.max(read_gap(a.end(), b.end(), na, nb, 1.0, &near, None, r, full));
        // The lead's wall, cut by the lead along it.
        worst = worst.max(read_gap(a.start, b.start, na, nb, -1.0, &near, Some((a.start, b.start)), r, full));
    }
    // The last loop's gap to the cap, or the bore's to the cap when the
    // spine has no loops. The lead's wall is cut by the lead along it.
    if let Some(c) = cap.first()
        && let Some(nc) = normal(c, lay.ccw)
    {
        let near: Vec<&Piece> = if n > 0 {
            loops[n.saturating_sub(3)..n].iter().chain(cap.iter()).collect()
        } else {
            std::iter::once(&bore).chain(cap.iter()).collect()
        };
        let (hp, hn, hs) = match loops.last() {
            Some(last) => (last.end(), normal(last, lay.ccw), last.start),
            None => (lay.opposite, Some(n_opposite), lay.entry),
        };
        if let Some(hn) = hn {
            worst = worst.max(read_gap(hp, c.end(), hn, nc, 1.0, &near, None, r, full));
            worst = worst.max(read_gap(hs, c.start, hn, nc, -1.0, &near, Some((hs, c.start)), r, full));
        }
    }
    worst
}

/// Refuses by name the forward step `asked` whose layout `lay` leaves more
/// than the permitted cusp on a wall. `cusp_at` reads the cusp of the same
/// channel at a shorter step (`None`: no layout), to name the largest one.
pub(super) fn clears(lay: &Layout, asked: f64, tool_diameter: f64, cusp_at: impl Fn(f64) -> Option<f64>) -> Result<f64, GenError> {
    let r = 0.5 * tool_diameter;
    let cusp = wall_cusp(lay, r);
    let most = permitted_cusp(tool_diameter);
    if cusp <= most + 1e-9 {
        return Ok(cusp);
    }
    let holds = |s: f64| cusp_at(s).is_some_and(|c| c <= most + 1e-9);
    let (mut lo, mut hi) = (0.5 * lay.spacing, lay.spacing);
    for _ in 0..12 {
        if holds(lo) {
            break;
        }
        (lo, hi) = (0.5 * lo, lo);
    }
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        if holds(mid) { lo = mid } else { hi = mid }
    }
    // Rounded down, so the value in the text is always accepted by the
    // cusp law. Another law (the crossing check) may still refuse it, so
    // the text names the cusp law as the one the value belongs to.
    let named = (lo * 1e3).floor() * 1e-3;
    let limit = if holds(named) {
        format!("the cusp law holds at steps of at most {named:.3} mm for this tool and channel")
    } else {
        // The bore's gap to the first loop has a part that does not depend
        // on the step, so on a very wide channel no forward step holds
        // (#8158 review): say so, and name what cuts the channel.
        "no forward step holds in a channel of this width with this tool - a larger tool, or a Pocket or an Adaptive, cuts it".into()
    };
    let why = if cusp >= 2.0 * (lay.b + r) - 1e-9 {
        "full-height material would stand between the bands the tool reaches".to_string()
    } else {
        format!("cusps {cusp:.3} mm high would stand on the walls, over the {most:.3} mm permitted")
    };
    Err(GenError::Invalid(format!(
        "trochoidal slot: forward step {asked:.3} mm leaves bands the tool cannot reach ({limit}): {why}"
    )))
}

/// The note of a cusp worth a finishing pass; `None` for a small one.
pub(super) fn cusp_note(cusp: f64, tool_diameter: f64) -> Option<String> {
    (cusp > NOTED_PER_D * tool_diameter).then(|| {
        format!("trochoidal slot: the loops leave cusps up to {cusp:.3} mm high on the walls - finish the walls with a contour, or use a shorter forward step")
    })
}

/// The worst cusp on the wall between two neighbours' wall points.
///
/// `p`, `q`: the two path points on the wall; `na`, `nb`: the outward
/// normal of the wall each path point touches (the arc-end wall's normal,
/// scaled by `side`: +1 the far wall the arcs end on, -1 the lead's wall);
/// `near`: the tool centres read, the pieces around the gap; `lead`: the
/// lead segment along the wall, cut at depth (`None`: the far wall, which
/// no lead cuts).
#[allow(clippy::too_many_arguments)] // one wall reading: two path points, two wall normals with the side, the pieces near the gap, the lead, and the tool's two heights
fn read_gap(p: Point2, q: Point2, na: Point2, nb: Point2, side: f64, near: &[&Piece], lead: Option<(Point2, Point2)>, r: f64, full: f64) -> f64 {
    let (na, nb) = (scaled(na, side), scaled(nb, side));
    let (wa, wb) = (along(p, na, r), along(q, nb, r));
    // The wall's inward normal at a sample: the bisector of the two
    // outward normals, away from the material.
    let (mx, my) = (na.x + nb.x, na.y + nb.y);
    let l = mx.hypot(my).max(1e-12);
    let m = Point2::new(-mx / l, -my / l);
    let mut worst = 0.0f64;
    for i in 1..SAMPLES {
        let w = wall_point(wa, wb, na, nb, i as f64 / SAMPLES as f64);
        worst = worst.max(square_cusp(w, m, near, lead, r, full));
    }
    worst
}

/// The cusp at a wall point, square to the wall: the first cut along the
/// wall's inward normal `m`. 0 where a tool round covers the point; the
/// depth of the first round's edge along the normal where one cuts;
/// `full` where no round reaches the cross-section at all (full-height
/// material). The reading is the first cut of the rounds it is given, so
/// a round left out can only make it read higher, never lower. The wall
/// is read at SAMPLES - 1 points between two neighbours, which can miss
/// the tip of a cusp: a reading can then sit a little under the emitted
/// path (under 0.04 mm in the probes of the #8158 review), and a cusp of
/// the permitted height stays the normal allowance for one finishing
/// contour.
fn square_cusp(w: Point2, m: Point2, near: &[&Piece], lead: Option<(Point2, Point2)>, r: f64, full: f64) -> f64 {
    let mut best = full;
    let mut any = false;
    for pc in near {
        if let Some(t) = ray_cusp(w, nearest_point(w, pc), m, r) {
            any = true;
            best = best.min(t);
        }
    }
    if let Some((a, b)) = lead
        && let Some(t) = ray_cusp(w, nearest_on_seg(w, a, b), m, r)
    {
        any = true;
        best = best.min(t);
    }
    if any { best } else { full }
}

/// Where the ray from `w` along `m` first meets the round of radius `r`
/// about `c`: 0 when the round covers `w`; `None` when the ray misses the
/// round entirely.
fn ray_cusp(w: Point2, c: Point2, m: Point2, r: f64) -> Option<f64> {
    let dd = d2(w, c);
    if dd <= r * r {
        return Some(0.0);
    }
    let (dx, dy) = (w.x - c.x, w.y - c.y);
    let bq = dx * m.x + dy * m.y;
    let disc = bq * bq - (dd - r * r);
    if disc < 0.0 {
        return None;
    }
    Some((-bq - disc.sqrt()).max(0.0))
}

/// The point of `pc`'s cut closest to `w`: the radial of an arc where it
/// sweeps through, else the nearer end.
fn nearest_point(w: Point2, pc: &Piece) -> Point2 {
    let mut best = pc.start;
    let mut bd = d2(w, best);
    let mut from = pc.start;
    for el in &pc.cut {
        let El::Arc { center, to, ccw } = *el;
        let rho = dist(center, to);
        if rho > 1e-12 {
            let (wx, wy) = (w.x - center.x, w.y - center.y);
            let l = wx.hypot(wy);
            if l > 1e-12 {
                let cand = Point2::new(center.x + wx / l * rho, center.y + wy / l * rho);
                if in_sweep(from, cand, to, center, ccw) {
                    let cd = d2(w, cand);
                    if cd < bd {
                        best = cand;
                        bd = cd;
                    }
                }
            }
        }
        let td = d2(w, to);
        if td < bd {
            best = to;
            bd = td;
        }
        from = to;
    }
    best
}

/// Whether `p` lies on the arc's sweep from `from` to `to` about `center`.
fn in_sweep(from: Point2, p: Point2, to: Point2, center: Point2, ccw: bool) -> bool {
    let ang = |q: Point2| (q.y - center.y).atan2(q.x - center.x);
    let tau = std::f64::consts::TAU;
    let (a, b) = if ccw { (ang(from), ang(to)) } else { (ang(to), ang(from)) };
    (ang(p) - a).rem_euclid(tau) <= (b - a).rem_euclid(tau)
}

/// The point of the segment `a`-`b` closest to `w`.
fn nearest_on_seg(w: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((w.x - a.x) * dx + (w.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    along(a, Point2::new(dx, dy), t)
}

/// The unit radial from `c` to `p`.
fn radial(c: Point2, p: Point2) -> Point2 {
    let l = dist(c, p);
    if l <= 1e-12 {
        Point2::new(1.0, 0.0)
    } else {
        Point2::new((p.x - c.x) / l, (p.y - c.y) / l)
    }
}

fn d2(a: Point2, b: Point2) -> f64 {
    (b.x - a.x) * (b.x - a.x) + (b.y - a.y) * (b.y - a.y)
}

fn scaled(n: Point2, k: f64) -> Point2 {
    Point2::new(n.x * k, n.y * k)
}

fn along(p: Point2, n: Point2, d: f64) -> Point2 {
    Point2::new(p.x + n.x * d, p.y + n.y * d)
}

/// The unit normal of the wall a loop ends on, outward: its front arc
/// meets that wall [`END_DEG`] short of the arc's own radius.
fn normal(pc: &Piece, ccw: bool) -> Option<Point2> {
    let El::Arc { center, to, .. } = *pc.cut.last()?;
    let rho = dist(center, to);
    if rho <= 1e-12 {
        return None;
    }
    let (x, y) = ((to.x - center.x) / rho, (to.y - center.y) / rho);
    let turn = if ccw { END_DEG } else { -END_DEG }.to_radians();
    Some(Point2::new(x * turn.cos() - y * turn.sin(), x * turn.sin() + y * turn.cos()))
}

/// The wall between two points with their outward normals, at `t`: the
/// chord, bulged as the circle through both is.
fn wall_point(a: Point2, b: Point2, na: Point2, nb: Point2, t: f64) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let turn = (na.x * nb.y - na.y * nb.x).atan2(na.x * nb.x + na.y * nb.y).abs();
    let convex = if dx * (nb.x - na.x) + dy * (nb.y - na.y) >= 0.0 { 1.0 } else { -1.0 };
    let sag = convex * 0.5 * dx.hypot(dy) * (0.25 * turn).tan() * 4.0 * t * (1.0 - t);
    let (mx, my) = (na.x + nb.x, na.y + nb.y);
    let m = mx.hypot(my).max(1e-12);
    Point2::new(a.x + dx * t + mx / m * sag, a.y + dy * t + my / m * sag)
}

#[cfg(test)]
#[path = "trochoid_reach_tests.rs"]
mod tests;