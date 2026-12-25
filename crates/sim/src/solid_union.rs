//! The union of overlapping closed bodies along one vertical column (#8129).
//!
//! Provenance: our own design; the inside test is the winding number of a
//! ray through oriented closed shells, with a facet met on its edge or
//! vertex weighted by the angle it covers around the ray (the generalized
//! winding number of Jacobson, Kavan and Sorkine-Hornung, "Robust
//! Inside-Outside Segmentation using Generalized Winding Numbers", 2013).
//! Nothing derived from vendor binaries or output.
//!
//! Why. `solid_rest` pairs a column's crossings odd/even. That is the
//! truth for one closed shell, or for shells that do not overlap. Where
//! two bodies overlap (a solid inside a solid, two coincident solids) the
//! pairs bound gaps that are solid part, and the hidden-rest scan named
//! those gaps stock that another setup must cut. The winding count reads
//! the union: material wherever any body is.
//!
//! Laws:
//! - (a) Each claim adds `+w` when its facet faces down (the ray enters
//!   going up) and `-w` when it faces up; `w` is 1 for an interior claim
//!   and `span / 2 pi` for a boundary claim, so the facets around an edge
//!   or vertex of one sheet add up to one crossing, and a grazing fold to
//!   none.
//! - (b) The column is material where the running count is non-zero.
//!   Every facet turned inward gives the same union (the count is
//!   negated).
//! - (c) The count is read only on a mesh whose facets agree on one
//!   orientation: every edge is used once in each direction
//!   (`oriented_closed`). One column cannot tell a body inside a body
//!   from a bore whose facets face the wrong way; the edges can. A
//!   column whose count is positive in one place and negative in
//!   another, or does not return to zero, gives no union either. Each
//!   of these keeps the parity reading of `solid_rest`, never a guess.
//!   The limit, in the unsafe direction: the edges tell a cavity from an
//!   inner body only where the cavity shares edges with the outer shell
//!   (a bore, a pocket). A fully enclosed void whose own shell is wound
//!   outward passes the edge check and reads as solid, so the floor of
//!   that void is not reported. It needs a broken export, and an enclosed
//!   void cannot be milled from outside; `solid_union_tests` pins this
//!   reading so that a change to it is seen.
//! - (d) Cost: `oriented_closed` is one pass over the facets with a hash
//!   map of their edges (about 0.6 us a facet in release: 77 ms for 160k
//!   facets, 1.17 s for 1.96M, 5.3 s for 7.84M). It runs once per scan,
//!   outside `ScanBudget`.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};
use crate::solid_rest::{Claim, Crossings, crossings_from_claims};

#[cfg(test)]
#[path = "solid_union_tests.rs"]
mod tests;

/// Claims within this height are one level (as in `solid_rest`).
const EPS_Z: f64 = 1e-9;
/// Below this the count is zero: f32 sector spans round by ~1e-7.
const EPS_W: f64 = 1e-4;

/// The column's material intervals: the union of its bodies on an
/// `oriented` mesh, else (or where its facets disagree) parity (law c).
pub(crate) fn union_crossings(claims: &[Claim], oriented: bool) -> Crossings {
    match oriented.then(|| winding_union(claims)).flatten() {
        Some(z) => Crossings::Paired(z),
        None => crossings_from_claims(claims),
    }
}

/// True when every edge of `facets` (exact vertices) is used as often in
/// one direction as in the other: closed shells that agree on one
/// orientation, overlapping or not. A non-finite vertex, an open edge or
/// a shell turned against its neighbour at a shared edge answers false.
pub(crate) fn oriented_closed(facets: &[Triangle]) -> bool {
    type Key = [u64; 3];
    let key = |p: &Point3| -> Option<Key> {
        let k = |v: f64| if v == 0.0 { 0 } else { v.to_bits() }; // -0.0 is 0.0
        (p.x.is_finite() && p.y.is_finite() && p.z.is_finite()).then(|| [k(p.x), k(p.y), k(p.z)])
    };
    // A closed mesh has 1.5 edges a facet.
    let mut edges: HashMap<(Key, Key), i64> = HashMap::with_capacity(facets.len().saturating_mul(3) / 2);
    for t in facets {
        let (Some(a), Some(b), Some(c)) = (key(&t.a), key(&t.b), key(&t.c)) else {
            return false;
        };
        for (u, v) in [(a, b), (b, c), (c, a)] {
            if u == v {
                continue;
            }
            let (e, d) = if u < v { ((u, v), 1) } else { ((v, u), -1) };
            *edges.entry(e).or_insert(0) += d;
        }
    }
    !facets.is_empty() && edges.values().all(|&n| n == 0)
}

/// The z where the union starts and ends, ascending; None under law (c).
fn winding_union(claims: &[Claim]) -> Option<Vec<f64>> {
    let mut sorted: Vec<&Claim> = claims.iter().collect();
    sorted.sort_by(|p, q| p.z.total_cmp(&q.z));
    // Each level: its mean z and the running count above it.
    let mut levels: Vec<(f64, f64)> = Vec::with_capacity(sorted.len());
    let (mut count, mut lo, mut hi) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut i = 0;
    while i < sorted.len() {
        let z0 = sorted[i].z;
        let (mut sum, mut n) = (0.0, 0usize);
        while i < sorted.len() && (sorted[i].z - z0).abs() <= EPS_Z {
            let c = sorted[i];
            let w = if c.sector[0].is_nan() { 1.0 } else { f64::from(c.sector[1]) / std::f64::consts::TAU };
            if !w.is_finite() || !c.n.z.is_finite() || c.n.z == 0.0 {
                return None;
            }
            count -= w * c.n.z.signum();
            sum += c.z;
            n += 1;
            i += 1;
        }
        lo = lo.min(count);
        hi = hi.max(count);
        levels.push((sum / n as f64, count));
    }
    if count.abs() > EPS_W || (lo < -EPS_W && hi > EPS_W) {
        return None;
    }
    let sign = if hi > EPS_W { 1.0 } else { -1.0 };
    let mut z = Vec::new();
    let mut inside = false;
    for (at, c) in levels {
        let now = sign * c > EPS_W;
        if now != inside {
            z.push(at);
            inside = now;
        }
    }
    Some(z)
}
