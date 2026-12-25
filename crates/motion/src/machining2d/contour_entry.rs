//! Contour level engagement: `Engage` context and the closed-ring
//! seam law that keeps a lead-in and its lead-out from crossing.
//! Vertical-plane arc entry planning lives in `contour_entry_arc`.
//!
//! Provenance: standard multi-depth profile transition and closed-ring
//! seam lead-in/lead-out geometry of published CAM practice; legality is
//! `lead_fit`'s sampled room law. No vendor material consulted.

use std::f64::consts::TAU;

use crate::geo2d::{Point2, Region};

use super::arcs::{Seg, walk_tangent};
use super::contour::{ContourParams, Lead, air_side};
use super::fillet::Legal;
use super::lead_fit::{plan_leads, segs_hold, slack};
use super::levels::{Cert, Motion};
use super::ring::dist;

pub(super) use super::contour_entry_arc::{OpenedArc, bore_arc_entry, seg_dist, wall_arc_to, wall_arc_top};

/// Everything a level's engagement reads, borrowed from `contour`.
pub(super) struct Engage<'a> {
    pub p: &'a ContourParams,
    pub center: &'a Region,
    pub cert: &'a Cert<'a>,
    pub plan: &'a [Vec<Point2>],
    pub m: &'a Motion,
    pub legal: &'a Legal<'a>,
    /// #7158: the moves of the radial bands cut before this one; a later
    /// band's helix keeps off their feeds (`contour_bore::helix_onto`).
    pub prior: &'a [crate::cl::Move],
}

/// One window's leads, `plan_leads`' answer - unless the window is a
/// whole closed ring whose tangential lead-in and lead-out cross each
/// other at the seam. A seam on a corner or a tessellation vertex has
/// two tangents (the walk's end and its start differ by the turn), so
/// the two half arcs - one tangent to each - meet a second time out in
/// the air: the verifier's crossing, and the "loop" a viewer sees. The
/// lead-out is then re-solved as the arc tangent to the walk's END
/// tangent at the seam (G1, as before) that ends exactly where the
/// lead-in starts: two circles through the same two points cross
/// nowhere else, so the pair closes into one clean figure and the next
/// level leaves from the point this one entered at. The room law
/// (`lead_fit`) must still hold it, or the planned pair stands and the
/// note says the crossing remains.
pub(super) fn seam_leads(
    walk: &[Seg],
    poly: &[Point2],
    p: &ContourParams,
    legal: &Legal,
    notes: &mut Vec<String>,
) -> (Point2, Vec<Seg>, Vec<Seg>) {
    let mut said = Vec::new();
    let planned = plan_leads(walk, poly, p, legal, &mut said);
    for n in said {
        say(notes, n);
    }
    let n = poly.len();
    let closed = n > 2 && dist(poly[0], poly[n - 1]) <= 1e-9;
    let tangential =
        matches!(p.lead, Lead::Tangential { .. }) && matches!(p.lead_out_shape(), Lead::Tangential { .. });
    if !(closed && tangential && crosses(planned.0, &planned.1, poly[0], &planned.2)) {
        return planned;
    }
    let s = poly[0];
    let e = planned.0;
    let t1 = walk_tangent(walk, poly, false);
    let n1 = air_side(t1, p.climb);
    let ccw = match planned.2.first() {
        Some(Seg::Arc { ccw, .. }) => Some(*ccw),
        _ => None,
    };
    // The circle through s with its center on s's air normal n1 that
    // also passes through e: |rho n1 - (e - s)| = rho.
    let (dx, dy) = (e.x - s.x, e.y - s.y);
    let along = dx * n1.x + dy * n1.y;
    let rho = (dx * dx + dy * dy) / (2.0 * along);
    let out = match ccw {
        Some(ccw) if along > 0.0 && rho.is_finite() && rho > 0.0 => {
            let c = Point2::new(s.x + n1.x * rho, s.y + n1.y * rho);
            vec![Seg::Arc { center: c, ccw, to: e }]
        }
        _ => Vec::new(),
    };
    if !out.is_empty() && segs_hold(legal, s, &out, slack(p)) && !crosses(e, &planned.1, s, &out) {
        say(
            notes,
            format!(
                "lead: the lead-in and lead-out crossed at the ring seam ({:.3}, {:.3}) - the \
                 lead-out now closes on the lead-in's start",
                s.x, s.y
            ),
        );
        return (planned.0, planned.1, out);
    }
    say(
        notes,
        format!(
            "lead: the lead-in and lead-out cross at the ring seam ({:.3}, {:.3}) and no \
             closing lead-out holds the room - kept as planned",
            s.x, s.y
        ),
    );
    planned
}

/// Push `n` unless it was already said.
pub(super) fn say(notes: &mut Vec<String>, n: String) {
    if !notes.contains(&n) {
        notes.push(n);
    }
}

/// Bound on samples per flattened piece.
const MAX_SAMPLES: usize = 4096;
/// Flattening step for the crossing test (mm).
const STEP: f64 = 0.05;

/// `segs` walked from `from`, flattened to a polyline.
pub(super) fn flatten(from: Point2, segs: &[Seg]) -> Vec<Point2> {
    let mut out = vec![from];
    let mut at = from;
    for seg in segs {
        match seg {
            Seg::Line(qs) => {
                out.extend(qs.iter().copied());
                if let Some(&q) = qs.last() {
                    at = q;
                }
            }
            Seg::Arc { center: c, ccw, to } => {
                let rad = dist(at, *c);
                let a0 = (at.y - c.y).atan2(at.x - c.x);
                let a1 = (to.y - c.y).atan2(to.x - c.x);
                let sweep = if *ccw { a1 - a0 } else { a0 - a1 }.rem_euclid(TAU);
                if rad.is_finite() && sweep.is_finite() {
                    let k = ((sweep * rad / STEP).ceil() as usize).clamp(8, MAX_SAMPLES);
                    let dir = if *ccw { 1.0 } else { -1.0 };
                    for i in 1..k {
                        let a = a0 + dir * sweep * i as f64 / k as f64;
                        out.push(Point2::new(c.x + rad * a.cos(), c.y + rad * a.sin()));
                    }
                }
                out.push(*to);
                at = *to;
            }
        }
    }
    out
}

fn orient(a: Point2, b: Point2, c: Point2) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

/// Do the lead-in (walked from `a0`) and the lead-out (from `b0`)
/// properly cross? Pieces touching at a shared point - the seam, or the
/// far end of one closed circle - are contact, not crossing.
pub(super) fn crosses(a0: Point2, a: &[Seg], b0: Point2, b: &[Seg]) -> bool {
    let (pa, pb) = (flatten(a0, a), flatten(b0, b));
    pa.windows(2).any(|s| pb.windows(2).any(|t| chords_cross(s[0], s[1], t[0], t[1])))
}

/// Do chords `s0-s1` and `t0-t1` properly cross? Chords touching at a
/// shared end (within 0.1 nm) are contact, not crossing.
pub(super) fn chords_cross(s0: Point2, s1: Point2, t0: Point2, t1: Point2) -> bool {
    let near = |u: Point2, v: Point2| dist(u, v) <= 1e-7;
    if near(s0, t0) || near(s0, t1) || near(s1, t0) || near(s1, t1) {
        return false;
    }
    let (d1, d2) = (orient(s0, s1, t0), orient(s0, s1, t1));
    let (d3, d4) = (orient(t0, t1, s0), orient(t0, t1, s1));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}
