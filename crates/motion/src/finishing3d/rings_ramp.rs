//! Certified ramp entries for waterline rings (`finishing3d::rings`).
//!
//! M8.2 B: on tilted steep walls (`n.z > 0.25`), the ball enters one radius
//! out along the contact normal, down a certified vertical column, and in along
//! a certified diagonal.
//! #8417: on vertical or near-vertical walls (`-0.05 <= n.z <= 0.25`), the
//! contact normal is horizontal so no outward normal lift exists; instead the
//! ball ramps continuously along the ring polyline from the approach plane down
//! to `z_tip` at `min(ramp_angle, 45°)`, with every 3D ramp segment certified
//! clear of every model facet by exact swept-ball distance (`dist_seg_tri`).
//! Downward-facing contacts (`n.z < -0.05`) and obstructed ramps still refuse
//! by name.
//!
//! Provenance: standard helical/zig-zag contour ramp entry of published CAM
//! practice and exact segment-triangle swept-sphere clearance; no vendor
//! material consulted.

use crate::cl::{MoveKind, PathBuilder};
use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::dist_seg_tri;

use super::super::params::{Finish3DParams, SPLIT_MZ};
use super::super::support::closest_pt_tri;

/// Maximum helical laps or zig-zag legs permitted for a ring ramp entry.
const MAX_RAMP_LAPS: f64 = 64.0;

/// Contact normals below this Z face downward (overhang/undercut) and cannot
/// accept a vertical-wall ring ramp.
const DOWNWARD_NZ: f64 = -0.05;

/// Contact normals above this Z lift an outward normal ramp (M8.2 B).
const NORMAL_RAMP_NZ: f64 = 0.25;

/// Planned certified ramp entry for one ring.
pub(super) enum RampEntry {
    /// Gentle tangent (`tilt < SPLIT_MZ`): vertical plunge is the ramp.
    Gentle,
    /// Outward normal diagonal from `cs` down to `entry` (M8.2 B).
    Normal { cs: Point3, approach_z: f64 },
    /// Helical or zig-zag ramp along the ring polyline from `approach_z` to `z_tip`.
    AlongRing { approach_z: f64, points: Vec<Point3> },
}

/// Minimum `|n · facet_normal|` for a vertical-wall contact (`0.25` covers flat
/// walls `1.0` and convex corners down to ~30°, while excluding open-sheet
/// knife-edge rims where the contact normal is orthogonal to the sheet).
const WALL_ALONG_MIN: f64 = 0.25;

/// The contact normal at a tangent center and the maximum `|n · facet_normal|`
/// across all facets tying for the closest distance (`d <= best_d + 1e-6`):
/// `Some((n, max_along))`, or `None` when degenerate. Checking every tied facet
/// handles edges shared by a horizontal shelf and a vertical wall.
fn contact_normal(facets: &[Triangle], c: Point3) -> Option<(Point3, f64)> {
    let mut best_q: Option<Point3> = None;
    let mut best_d2 = f64::INFINITY;
    for f in facets {
        let q = closest_pt_tri(c, &[f.a, f.b, f.c]);
        let dx = c.x - q.x;
        let dy = c.y - q.y;
        let dz = c.z - q.z;
        let d2 = dx * dx + dy * dy + dz * dz;
        if d2 < best_d2 {
            best_d2 = d2;
            best_q = Some(q);
        }
    }
    let q = best_q?;
    let (dx, dy, dz) = (c.x - q.x, c.y - q.y, c.z - q.z);
    let len = (dx * dx + dy * dy + dz * dz).sqrt();
    if !(len.is_finite() && len > 1e-12) {
        return None;
    }
    let n = Point3::new(dx / len, dy / len, dz / len);
    let tie_d2 = (len + 1e-6) * (len + 1e-6);
    let mut max_along = 0.0_f64;
    for f in facets {
        let fq = closest_pt_tri(c, &[f.a, f.b, f.c]);
        let (fx, fy, fz) = (c.x - fq.x, c.y - fq.y, c.z - fq.z);
        if fx * fx + fy * fy + fz * fz <= tie_d2 {
            let m = f.normal();
            let mlen = (m.x * m.x + m.y * m.y + m.z * m.z).sqrt();
            if mlen.is_finite() && mlen > 1e-12 {
                max_along = max_along.max((n.x * m.x + n.y * m.y + n.z * m.z).abs() / mlen);
            }
        }
    }
    Some((n, max_along))
}

fn facet_aabb_overlaps(f: &Triangle, bounds: [f64; 6]) -> bool {
    let [xlo, xhi, ylo, yhi, zlo, zhi] = bounds;
    f.a.x.min(f.b.x.min(f.c.x)) <= xhi
        && f.a.x.max(f.b.x.max(f.c.x)) >= xlo
        && f.a.y.min(f.b.y.min(f.c.y)) <= yhi
        && f.a.y.max(f.b.y.max(f.c.y)) >= ylo
        && f.a.z.min(f.b.z.min(f.c.z)) <= zhi
        && f.a.z.max(f.b.z.max(f.c.z)) >= zlo
}

/// Does a straight center move from `a` to `b` keep the ball clear of
/// every facet to within `tol` of its radius?
pub(in super::super) fn leg_clears(facets: &[Triangle], a: Point3, b: Point3, r: f64, tol: f64) -> bool {
    let limit = r - tol;
    let bounds = [
        a.x.min(b.x) - r,
        a.x.max(b.x) + r,
        a.y.min(b.y) - r,
        a.y.max(b.y) + r,
        a.z.min(b.z) - r,
        a.z.max(b.z) + r,
    ];
    let near: Vec<[Point3; 3]> = facets
        .iter()
        .filter(|f| facet_aabb_overlaps(f, bounds))
        .map(|f| [f.a, f.b, f.c])
        .collect();
    let steps = 8;
    for k in 0..=steps {
        let t = k as f64 / steps as f64;
        let p = Point3::new(
            a.x + (b.x - a.x) * t,
            a.y + (b.y - a.y) * t,
            a.z + (b.z - a.z) * t,
        );
        for tri in &near {
            let q = closest_pt_tri(p, tri);
            let (dx, dy, dz) = (p.x - q.x, p.y - q.y, p.z - q.z);
            if (dx * dx + dy * dy + dz * dz).sqrt() < limit {
                return false;
            }
        }
    }
    true
}

/// Exact swept-ball clearance along the 3D ball-center segment `a -> b`:
/// returns `true` iff every facet stays at least `r - tol` from the segment.
fn seg_clears_exact(facets: &[Triangle], a: Point3, b: Point3, r: f64, tol: f64) -> bool {
    let limit = r - tol;
    let bounds = [
        a.x.min(b.x) - r,
        a.x.max(b.x) + r,
        a.y.min(b.y) - r,
        a.y.max(b.y) + r,
        a.z.min(b.z) - r,
        a.z.max(b.z) + r,
    ];
    facets
        .iter()
        .filter(|f| facet_aabb_overlaps(f, bounds))
        .all(|f| dist_seg_tri(a, b, f) >= limit)
}

/// Build the XY polyline of length `need` ending at `poly[0]`.
/// Closed rings wrap backwards around `poly[0..n]` (then reverse for forward
/// helical descent); open runs zig-zag along `poly` and end at `poly[0]`.
fn ring_ramp_xy(poly: &[Point2], closed: bool, need: f64) -> Result<Vec<Point2>, String> {
    let seg_count = poly.len().saturating_sub(1);
    if seg_count == 0 {
        return Err("the ring is too short for a ramp entry".into());
    }
    let mut lengths = Vec::with_capacity(seg_count);
    let mut total = 0.0;
    for i in 0..seg_count {
        let d = (poly[i + 1].x - poly[i].x).hypot(poly[i + 1].y - poly[i].y);
        lengths.push(d);
        total += d;
    }
    if !(total.is_finite() && total > 1e-6) {
        return Err("the ring is too short for a ramp entry".into());
    }
    if need / total > MAX_RAMP_LAPS {
        return Err("the ring ramp exceeds the lap cap".into());
    }
    let mut rev = vec![poly[0]];
    let mut rem = need;
    if closed {
        // Walk backwards around the closed cycle from `poly[seg_count] == poly[0]`.
        let mut idx = seg_count;
        while rem > 1e-9 {
            let prev = if idx == 0 { seg_count - 1 } else { idx - 1 };
            let seg_len = lengths[prev];
            if seg_len <= 1e-12 {
                idx = prev;
                continue;
            }
            if seg_len <= rem + 1e-9 {
                rev.push(poly[prev]);
                rem = (rem - seg_len).max(0.0);
                idx = prev;
            } else {
                let t = (rem / seg_len).clamp(0.0, 1.0);
                let a = poly[prev + 1];
                let b = poly[prev];
                rev.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                rem = 0.0;
            }
        }
    } else {
        // Zig-zag backwards from `poly[0]`, starting forward along `0 -> seg_count`.
        let mut idx = 0usize;
        let mut forward = true;
        while rem > 1e-9 {
            let (seg_idx, next_idx) = if forward { (idx, idx + 1) } else { (idx - 1, idx - 1) };
            let seg_len = lengths[seg_idx];
            if seg_len > 1e-12 {
                if seg_len <= rem + 1e-9 {
                    rev.push(poly[next_idx]);
                    rem = (rem - seg_len).max(0.0);
                } else {
                    let t = (rem / seg_len).clamp(0.0, 1.0);
                    let a = poly[idx];
                    let b = poly[next_idx];
                    rev.push(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
                    break;
                }
            }
            idx = next_idx;
            if idx == seg_count {
                forward = false;
            } else if idx == 0 {
                forward = true;
            }
        }
    }
    rev.reverse();
    Ok(rev)
}

/// Build and certify a helical/zig-zag ramp along `poly` from `approach_z` to `z_tip`.
fn build_along_ring(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    z_tip: f64,
    approach_z: f64,
    r: f64,
    p: &Finish3DParams,
) -> Result<Vec<Point3>, String> {
    let dz = approach_z - z_tip;
    if dz <= 1e-9 {
        let p0 = Point3::new(poly[0].x, poly[0].y, approach_z);
        return Ok(vec![p0]);
    }
    if !(p.ramp_angle.is_finite() && p.ramp_angle > 0.0) {
        return Err("ramp angle must be positive for a ring ramp entry".into());
    }
    // Cap at 45° so every ramp move stays well outside `plunge_law`'s 30° axial cone.
    let theta = p.ramp_angle.min(45.0).to_radians();
    let need = dz / theta.tan();
    let xy = ring_ramp_xy(poly, closed, need)?;
    let mut total_xy = 0.0;
    for w in xy.windows(2) {
        total_xy += (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
    }
    if !(total_xy.is_finite() && total_xy > 1e-9) {
        return Err("the ring is too short for a ramp entry".into());
    }
    let mut pts = Vec::with_capacity(xy.len());
    let mut acc = 0.0;
    pts.push(Point3::new(xy[0].x, xy[0].y, approach_z));
    for i in 1..xy.len() {
        acc += (xy[i].x - xy[i - 1].x).hypot(xy[i].y - xy[i - 1].y);
        let z = if i + 1 == xy.len() {
            z_tip
        } else {
            approach_z - dz * (acc / total_xy).clamp(0.0, 1.0)
        };
        pts.push(Point3::new(xy[i].x, xy[i].y, z));
    }
    for w in pts.windows(2) {
        let ca = Point3::new(w[0].x, w[0].y, w[0].z + r);
        let cb = Point3::new(w[1].x, w[1].y, w[1].z + r);
        if !seg_clears_exact(facets, ca, cb, r, p.tolerance) {
            return Err("the ring ramp bites the wall".into());
        }
    }
    Ok(pts)
}

/// Plan a certified ramp entry for `poly` at `z_tip`.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_entry(
    facets: &[Triangle],
    poly: &[Point2],
    closed: bool,
    z_tip: f64,
    r: f64,
    p: &Finish3DParams,
    approach_z_at: &impl Fn(f64, f64) -> f64,
) -> Result<RampEntry, String> {
    let entry = poly[0];
    let c = Point3::new(entry.x, entry.y, z_tip + r);
    let Some((n, along)) = contact_normal(facets, c) else {
        return Err("no contact direction at the ring entry".into());
    };
    let tilt = (n.x * n.x + n.y * n.y).sqrt();
    if n.z < DOWNWARD_NZ {
        return Err(
            "the contact faces down; no ramp entry can lift clear of an overhang".into(),
        );
    }
    if n.z <= NORMAL_RAMP_NZ {
        if along < WALL_ALONG_MIN {
            return Err(
                "the contact sits on an open edge rather than a wall; no ramp entry can lift off it".into(),
            );
        }
        let mut approach_z = approach_z_at(entry.x, entry.y);
        let mut points = build_along_ring(facets, poly, closed, z_tip, approach_z, r, p)?;
        let start = points[0];
        let lifted = approach_z_at(start.x, start.y);
        if lifted > approach_z + 1e-9 {
            approach_z = lifted;
            points = build_along_ring(facets, poly, closed, z_tip, approach_z, r, p)?;
        }
        return Ok(RampEntry::AlongRing { approach_z, points });
    }
    if tilt < SPLIT_MZ {
        return Ok(RampEntry::Gentle);
    }
    let cs = Point3::new(c.x + r * n.x, c.y + r * n.y, c.z + r * n.z);
    let approach_z = approach_z_at(cs.x, cs.y);
    if cs.z > approach_z + r {
        return Err("the ramp start sits above the approach plane".into());
    }
    if !leg_clears(facets, Point3::new(cs.x, cs.y, approach_z + r), cs, r, p.tolerance) {
        return Err("the vertical approach bites the wall".into());
    }
    if !leg_clears(facets, cs, c, r, p.tolerance) {
        return Err("the diagonal bites the wall".into());
    }
    Ok(RampEntry::Normal { cs, approach_z })
}

/// Emit the air approach and ramp descent moves for a certified `RampEntry`.
/// Returns `true` when the entry was emitted; `false` for `RampEntry::Gentle`
/// (caller emits the standard plunge).
pub(super) fn emit_entry(
    b: &mut PathBuilder,
    plan: RampEntry,
    entry: Point2,
    z_tip: f64,
    p: &Finish3DParams,
    last: Option<f64>,
) -> bool {
    let cur = b.at();
    let r = p.tool_diameter * 0.5;
    let push_air = |b: &mut PathBuilder, x: f64, y: f64, approach_z: f64| match last {
        None => b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None),
        Some(lz) if lz != z_tip => {
            b.push(MoveKind::Rapid, Point3::new(cur.x, cur.y, approach_z), None);
            b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None);
        }
        Some(_) => {
            b.push(MoveKind::Feed, Point3::new(cur.x, cur.y, approach_z), Some(p.feed));
            b.push(MoveKind::Rapid, Point3::new(x, y, approach_z), None);
        }
    };
    match plan {
        RampEntry::Gentle => false,
        RampEntry::Normal { cs, approach_z } => {
            push_air(b, cs.x, cs.y, approach_z);
            if b.at().z > cs.z - r + 1e-9 {
                b.push(
                    MoveKind::Plunge,
                    Point3::new(cs.x, cs.y, cs.z - r),
                    Some(p.plunge_feed),
                );
            }
            b.push(
                MoveKind::Feed,
                Point3::new(entry.x, entry.y, z_tip),
                Some(p.plunge_feed),
            );
            true
        }
        RampEntry::AlongRing { approach_z, points } => {
            let start = points[0];
            push_air(b, start.x, start.y, approach_z);
            for &pt in points.iter().skip(1) {
                b.push(MoveKind::Feed, pt, Some(p.plunge_feed));
            }
            true
        }
    }
}
