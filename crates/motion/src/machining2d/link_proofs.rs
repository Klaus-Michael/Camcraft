//! The predicates that prove a planar link feed: the keep-down link law
//! (stay-down limit, certified area, planned cuts), the cut-column check
//! (#3316) and the ring law of #7576 (the ring circles of a ring plan).
//! Each answers one question for the link's chord `a -> s`: does it cross
//! something it must not? Split out of `ladder_links.rs` along that seam
//! (the 400-line file law); the bodies moved unchanged. Provenance: the
//! plan law M8.1 wrote for dive links and our own segment-circle geometry;
//! no vendor material consulted.

use crate::cl::PathBuilder;
use crate::entry::chord_hits_plan;
use crate::geo2d::Point2;
use crate::links::{Links, NOT_PROVED, TOO_LONG};
use crate::plunge_law;

use super::circular::circular_flat::CircularDisk;
use super::levels::Cert;

/// #3316: does the chord `a -> s` at `z` run through material this path
/// already cut - the column under every sample (a quarter radius apart)
/// cleared by the centre-cutting law ([`plunge_law::column_cleared`])?
pub(super) fn through_cut(b: &PathBuilder, a: Point2, s: Point2, z: f64, tool_r: f64) -> bool {
    let len = (s.x - a.x).hypot(s.y - a.y);
    let n = (len / (0.25 * tool_r).max(1e-3)).ceil().clamp(1.0, 1e5) as usize;
    (0..=n).all(|k| {
        let t = k as f64 / n as f64;
        plunge_law::column_cleared(b.moves(), Point2::new(a.x + t * (s.x - a.x), a.y + t * (s.y - a.y)), z, tool_r)
    })
}

/// The keep-down link law: `a -> s` within the stay-down limit, inside
/// the certified area, crossing none of `cut` (the level's planned
/// passes and dive links - the verifier's Crossing law). `Err` is the
/// reason the tally names.
pub(super) fn link_proof(cen: &Cert<'_>, cut: &[&[Vec<Point2>]], a: Point2, s: Point2, links: &Links) -> Result<(), &'static str> {
    if !links.within_stay_down((s.x - a.x).hypot(s.y - a.y)) {
        return Err(TOO_LONG);
    }
    if a.x == s.x && a.y == s.y {
        return Ok(());
    }
    if cen.chord_ok(a, s) && !cut.iter().any(|c| chord_hits_plan(a, s, c)) {
        Ok(())
    } else {
        Err(NOT_PROVED)
    }
}

/// #7576 (review): the ring law's reason when a stay-down link at depth
/// of a ring plan would cross a ring of its level.
pub(super) const RING_CROSSING: &str = "a stay-down feed would have crossed the rings of the hole";

/// The band of a ring-law comparison, mm: rounding at any turn of the
/// work frame moves a coordinate by less than a nanometre, so a contact
/// within this band reads as a contact and a clean chord stays clean.
const RING_PROOF_TOL: f64 = 1e-9;

/// #7576 (review): the ring law for a stay-down link at depth of a ring
/// plan (a Bore's ladder, a flat Circular's): the feed `a -> s` is
/// proved only when it meets no ring circle of the level except at its
/// own endpoints. The rings are the circles the cut rides (#1558), read
/// from the plan's own disk - never from the polygon the links are
/// placed on, whose vertices the strict chord test read as no crossing
/// where the arc it stands for is crossed. Every comparison is banded
/// by [`RING_PROOF_TOL`], so the verdict is the same at each turn of
/// the work frame: the review's red was a feed the strict test passed
/// on exact-degenerate contacts that a turned frame turned into
/// crossings the verifier reported. Provenance: our own segment-circle
/// geometry; no vendor material consulted.
pub(super) fn feed_meets_a_ring(a: Point2, s: Point2, disk: &CircularDisk) -> bool {
    let c = disk.center;
    // The level's rings: the disk's arithmetic progression from its
    // radius inwards by its stepover (a Bore's stepover is `rc / rings`,
    // so this is the same set the rings are cut at, to the last ulp).
    for j in 0..disk.rings {
        let rho = disk.radius - disk.stepover * j as f64;
        if rho <= 0.0 {
            continue;
        }
        if chord_meets_circle(a, s, c, rho) {
            return true;
        }
    }
    false
}

/// Does the chord `a -> s` meet the circle of radius `rho` about `c`
/// anywhere but at its own endpoints? `a` and `s` may stand on the
/// circle - a link leaves from and arrives at its own rings - but a
/// contact between them refuses it: a proper crossing, a hit on a
/// vertex, a run along an edge, a tangent. `f0` and `f1` are the
/// endpoints' squared distances past `rho^2`; the band exempts an
/// endpoint that stands on the circle, and the quadratic's other root
/// (measured from each end) finds the second contact when one end is
/// on it.
fn chord_meets_circle(a: Point2, s: Point2, c: Point2, rho: f64) -> bool {
    let band = 4.0 * rho * RING_PROOF_TOL;
    let (dx, dy) = (s.x - a.x, s.y - a.y);
    let l2 = dx * dx + dy * dy;
    if l2 <= 0.0 {
        return false; // the link stands still: its one point is its endpoint
    }
    let f0 = (a.x - c.x) * (a.x - c.x) + (a.y - c.y) * (a.y - c.y) - rho * rho;
    let f1 = (s.x - c.x) * (s.x - c.x) + (s.y - c.y) * (s.y - c.y) - rho * rho;
    // An end on the circle: only a second contact strictly between the
    // ends refuses. The chord's quadratic in t has its roots at the
    // ends' contacts; the other root, from `a`: `-2 (a-c).d / |d|^2`.
    // The window is banded: a chord whose ends both stand on the circle
    // has its second root at t = 1, and rounding must not move the
    // verdict across the window's edge.
    if f0.abs() <= band {
        let t = -2.0 * ((a.x - c.x) * dx + (a.y - c.y) * dy) / l2;
        if t > RING_PROOF_TOL && t < 1.0 - RING_PROOF_TOL {
            return true;
        }
    }
    if f1.abs() <= band {
        let u = 2.0 * ((s.x - c.x) * dx + (s.y - c.y) * dy) / l2;
        if u > RING_PROOF_TOL && u < 1.0 - RING_PROOF_TOL {
            return true;
        }
    }
    // One end outside and the other inside, beyond the band: the chord
    // crosses the circle between them.
    if (f0 > band && f1 < -band) || (f0 < -band && f1 > band) {
        return true;
    }
    // Both ends outside: only a dip to the circle between them meets
    // it - a proper crossing or a tangent, the band reading the tangent
    // as a contact. The closest point of the chord to `c`:
    if f0 > band && f1 > band {
        let t = (((c.x - a.x) * dx + (c.y - a.y) * dy) / l2).clamp(0.0, 1.0);
        let qx = a.x + t * dx - c.x;
        let qy = a.y + t * dy - c.y;
        if qx * qx + qy * qy < rho * rho + band {
            return true;
        }
    }
    false
}