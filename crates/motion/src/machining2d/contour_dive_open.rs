//! #8553: is the disc of a lifted keep-down ring-to-ring dive open down to
//! the level above, read with the setup's stock solid? In a near-net casting
//! a ring starts where the casting stands (`contour_stock_start`), and the
//! dive's disc can stand partly over stock this path cut and partly over
//! air the casting never filled. Provenance: our own covering argument (the
//! grid cover of `plunge_law::disc_cleared`, with the stock as cast as a
//! second witness: material is only ever removed); no vendor material
//! consulted.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::cl::{Move, MoveKind};
use crate::geo2d::{Point2, Region};

use super::contour_stock_start::StockSolid;

/// Grid pitch as a fraction of the tool radius (as `disc_cleared`).
const DISC_STEP: f64 = 0.1;
/// Chord tolerance (mm) of an arc read as straight pieces.
const CHORD_TOL: f64 = 0.01;
/// Slack (mm) on "at or below the level".
const Z_EPS: f64 = 1e-6;

/// Does a plunge of a tool of radius `r` at `xy` meet no stock above `z`?
/// Each point of the disc lies within `delta = DISC_STEP * r / sqrt 2` of a
/// grid point `DISC_STEP * r` apart (moved onto the rim when it lies past
/// it). Each grid point must have no stock of `solid` above `z` within
/// `delta` (the stock as cast, which the path only lessens), or lie within
/// `r - delta - CHORD_TOL` of a chord of an earlier cutting move wholly at
/// or below `z`, under that move's swept disc. A sufficient proof, never an
/// estimate: a miss costs the caller's refusal. `false` for an input that
/// is not finite, a radius that is not positive, or a stock that cannot be
/// sectioned at `z`.
pub(super) fn dive_open(moves: &[Move], solid: &StockSolid, xy: Point2, z: f64, r: f64) -> bool {
    if !([xy.x, xy.y, z, r].iter().all(|v| v.is_finite()) && r > 0.0) {
        return false;
    }
    let Some(stock) = solid.above(z) else { return false };
    let step = DISC_STEP * r;
    let delta = step * FRAC_1_SQRT_2;
    let reach = r - delta - CHORD_TOL;
    if reach <= 0.0 {
        return false;
    }
    let chords: Vec<(Point2, Point2)> = moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid && m.from.z.min(m.to.z) <= z + Z_EPS)
        .flat_map(|m| m.segments3(CHORD_TOL))
        .filter(|(a, b)| a.z.max(b.z) <= z + Z_EPS)
        .map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y)))
        .filter(|(a, b)| seg_dist(xy, *a, *b) <= reach + r)
        .collect();
    let n = ((r + delta) / step).ceil();
    if !(n.is_finite() && n <= 64.0) {
        return false;
    }
    #[allow(clippy::cast_possible_truncation)] // 0 <= n <= 64, checked above
    let n = n as i32;
    for i in -n..=n {
        for j in -n..=n {
            let (dx, dy) = (f64::from(i) * step, f64::from(j) * step);
            let d = dx.hypot(dy);
            if d > r + delta {
                continue;
            }
            let s = if d > r { r / d } else { 1.0 };
            let p = Point2::new(xy.x + dx * s, xy.y + dy * s);
            if near(&stock, p, delta) && !chords.iter().any(|c| seg_dist(p, c.0, c.1) <= reach) {
                return false;
            }
        }
    }
    true
}

/// Does `stock` hold a point within `d` of `p`: `p` itself, or a point of
/// one of its edges?
fn near(stock: &Region, p: Point2, d: f64) -> bool {
    stock.contains(p)
        || stock.loops().iter().any(|l| {
            let q = l.points();
            q.iter().zip(q.iter().cycle().skip(1)).any(|(a, b)| seg_dist(p, *a, *b) <= d)
        })
}

/// The distance from `p` to the segment `a`-`b`.
fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (a.x + t * dx - p.x).hypot(a.y + t * dy - p.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, cube};

    fn solid() -> StockSolid {
        // A casting step: stock to Z 7 over x <= 0, none past it.
        StockSolid::new(cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(0.0, 20.0, 7.0)).facets.to_vec(), 0.0)
            .expect("solid")
    }

    fn feed(a: (f64, f64), b: (f64, f64), z: f64) -> Move {
        Move::new(MoveKind::Feed, Point3::new(a.0, a.1, z), Point3::new(b.0, b.1, z), Some(1000.0))
    }

    #[test]
    fn a_disc_wholly_off_the_stock_is_open() {
        assert!(dive_open(&[], &solid(), Point2::new(5.0, 0.0), 6.0, 3.0));
        // Nothing stands above Z 7.
        assert!(dive_open(&[], &solid(), Point2::new(0.0, 0.0), 7.0, 3.0));
    }

    #[test]
    fn a_disc_over_uncut_stock_is_not_open() {
        assert!(!dive_open(&[], &solid(), Point2::new(2.0, 0.0), 6.0, 3.0), "1 mm of the disc over the casting");
        // Cut at Z 6.5 only: still over Z 6.
        let high = [feed((-1.0, -10.0), (-1.0, 10.0), 6.5)];
        assert!(!dive_open(&high, &solid(), Point2::new(2.0, 0.0), 6.0, 3.0), "a cut above the level opens nothing");
    }

    #[test]
    fn a_disc_partly_cut_and_partly_off_the_stock_is_open() {
        // The disc at x 2 reaches x -1 over the casting; a cut at Z 6 along
        // x -1 swept x -4..2 there, the rest of the disc is off the stock.
        let cut = [feed((-1.0, -10.0), (-1.0, 10.0), 6.0)];
        assert!(dive_open(&cut, &solid(), Point2::new(2.0, 0.0), 6.0, 3.0));
        // The same cut leaves stock under a disc reaching x -5.
        assert!(!dive_open(&cut, &solid(), Point2::new(-2.0, 0.0), 6.0, 3.0));
    }

    #[test]
    fn an_input_that_is_not_finite_proves_nothing() {
        assert!(!dive_open(&[], &solid(), Point2::new(f64::NAN, 0.0), 6.0, 3.0));
        assert!(!dive_open(&[], &solid(), Point2::new(5.0, 0.0), 6.0, 0.0));
        assert!(!dive_open(&[], &solid(), Point2::new(5.0, 0.0), f64::INFINITY, 3.0));
    }
}
