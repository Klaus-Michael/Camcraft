//! Law (d4), #5681: an axial descent into stock that the stock's sliced
//! prism footprint misses (a thin flange or skirt between two slices) -
//! the real stock read along vertical lines through the tool disc (the
//! winding rule of a closed solid's faces, computational geometry
//! textbook material) on our own rest model; no vendor source.
//!
//! The rapid law (d) reads the stock as the prism of [`VerifyContext::stock`]:
//! a sample outside that footprint is air to it. Where the context names
//! the thin stock it misses ([`ThinStock`]), this law reads that zone
//! against the real stock: a rapid that goes down into metal there, or a
//! feed plunge of a tool that is not centre-cutting, is convicted - metal
//! the cuts before it left standing ([`Rest::surface_before`]) between the
//! move's start and its tip. Elsewhere it stands down, so every verdict of
//! a prism stock is byte-identical.

use super::laws::xy;
use super::probe::Cutter;
use super::rapids::footprint;
use super::rest::Rest;
use super::types::{Mode, VerifyContext, Warning};

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;

/// The real stock where its sliced footprint misses it (#5681).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinStock<'a> {
    /// The stock solid, in the path's frame (a closed mesh).
    pub facets: &'a [Triangle],
    /// The stock's silhouette less its sliced footprint: the only zone
    /// this law reads.
    pub missed: &'a Region,
    /// Whether the tool cuts at its centre: one that does may plunge into
    /// stock, one that does not (a face mill) may not.
    pub center_cutting: bool,
}

/// The stock depth (mm) a descent may graze before it is convicted.
const GRAZE: f64 = 0.01;
/// A tiny fixed offset of each vertical line, off the mesh's edges and
/// vertices, so the crossing count is read off faces only.
const JITTER: (f64, f64) = (1.3e-7, 2.9e-7);

/// Law (d4), the module law: [`Warning::RapidInStock`] for a rapid and
/// [`Warning::CenterCutPlunge`] for a feed plunge of a tool that is not
/// centre-cutting, at most one per move.
pub(super) fn thin_stock(path: &Toolpath, cx: &VerifyContext, rest: &Rest, cutter: &Cutter, warns: &mut Vec<Warning>) {
    let Some(ts) = cx.thin_stock else { return };
    if cx.mode != Mode::Area || ts.missed.is_empty() {
        return;
    }
    let d = cx.tool.radius - cx.tightened(cx.gouge_tol);
    for (i, m) in path.moves.iter().enumerate() {
        let rapid = m.kind == MoveKind::Rapid;
        if !rapid && ts.center_cutting {
            continue;
        }
        let (a, b) = (xy(&m.from), xy(&m.to));
        let axial = m.arc.is_none() && (b.x - a.x).hypot(b.y - a.y) <= cx.z_tol;
        if !axial || m.to.z >= m.from.z - cx.z_tol {
            continue;
        }
        let hit = footprint(b, d).any(|(q, rho)| {
            if !ts.missed.contains(q) {
                return false;
            }
            let tip = m.to.z + cutter.lift_at(rho);
            let top = m.from.z.min(rest.surface_before(q, i));
            metal_between(ts.facets, q, tip, top)
        });
        if hit {
            warns.push(if rapid { Warning::RapidInStock { at: i } } else { Warning::CenterCutPlunge { at: i } });
        }
        if rest.law_failed() {
            return;
        }
    }
}

/// Whether the solid `facets` holds more than [`GRAZE`] of metal on the
/// vertical line through `q` between `lo` and `hi`. Metal is where the
/// winding count of the faces crossed below is not zero (a down-facing
/// face enters metal going up, an up-facing one leaves it): shells that
/// overlap (a flange modelled through a column) read as their union, and
/// a mesh turned inside out (every facet reversed, count 0, -1, 0) reads
/// its metal all the same. A line whose count does not close (an open
/// mesh) reads metal over its whole crossed span - it fails closed.
fn metal_between(facets: &[Triangle], q: Point2, lo: f64, hi: f64) -> bool {
    if !(lo.is_finite() && hi.is_finite()) || hi - lo <= GRAZE {
        return false;
    }
    let (x, y) = (q.x + JITTER.0, q.y + JITTER.1);
    let mut zs: Vec<(f64, i32)> = facets.iter().filter_map(|t| crossing(t, x, y)).collect();
    zs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (mut count, mut from, mut spans) = (0i32, f64::NAN, Vec::new());
    for &(z, s) in &zs {
        let was = count;
        count += s;
        if was == 0 && count != 0 {
            from = z;
        } else if was != 0 && count == 0 {
            spans.push((from, z));
        }
    }
    if count != 0 {
        spans = zs.first().zip(zs.last()).map(|(s, e)| vec![(s.0, e.0)]).unwrap_or_default();
    }
    spans.iter().any(|&(s, e)| e.min(hi) - s.max(lo) > GRAZE)
}

/// The Z where the vertical line through `(x, y)` crosses `t`, and +1
/// for a down-facing face (going up, the line enters metal there) or -1
/// for an up-facing one (barycentric test in XY; a vertical facet is
/// never crossed).
fn crossing(t: &Triangle, x: f64, y: f64) -> Option<(f64, i32)> {
    let (a, b, c) = (t.a, t.b, t.c);
    let den = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
    if !den.is_finite() || den.abs() < 1e-18 {
        return None;
    }
    let u = ((b.y - c.y) * (x - c.x) + (c.x - b.x) * (y - c.y)) / den;
    let v = ((c.y - a.y) * (x - c.x) + (a.x - c.x) * (y - c.y)) / den;
    let w = 1.0 - u - v;
    if !(u >= 0.0 && v >= 0.0 && w >= 0.0) {
        return None;
    }
    let z = u * a.z + v * b.z + w * c.z;
    // The XY winding of (a, b, c) is the sign of the face normal's Z.
    let up = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) > 0.0;
    z.is_finite().then_some((z, if up { -1 } else { 1 }))
}
