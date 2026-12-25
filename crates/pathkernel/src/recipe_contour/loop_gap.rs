//! The narrow gaps between the loops of a region (#8495): where the air
//! between two parts is less wide than a tool needs. A disc of radius `d`
//! that touches one wall of a gap under `2 d`, at the closest pair of points,
//! has its centre nearer than `d` to the other wall: it does not enter.
//! Provenance: the closest pair of two polygons from the point-segment
//! distance, as in O'Rourke, "Computational Geometry in C" (2nd ed., 1998),
//! ch. 1 and 7; no vendor material consulted.

use crate::{Loop, Point2, Region};
use camcraft_geometry::geo2d::ARC_TOL;

/// Two loops nearer than this (mm) touch: they bound no gap.
const TOUCH: f64 = 1e-3;
/// Two distances this near are one (mm).
const TIE: f64 = 1e-9;

/// The narrowest place of the air between two loops of a region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LoopGap {
    /// The middle of the closest pair of points.
    pub at: Point2,
    /// The distance between that pair (mm).
    pub width: f64,
}

type Box2 = (Point2, Point2);

fn box_of(pts: &[Point2]) -> Option<Box2> {
    let first = *pts.first()?;
    Some(pts.iter().fold((first, first), |(lo, hi), p| {
        (Point2::new(lo.x.min(p.x), lo.y.min(p.y)), Point2::new(hi.x.max(p.x), hi.y.max(p.y)))
    }))
}

/// The distance between two boxes: never more than that of what they hold.
fn box_gap(a: Box2, b: Box2) -> f64 {
    let dx = (a.0.x - b.1.x).max(b.0.x - a.1.x).max(0.0);
    let dy = (a.0.y - b.1.y).max(b.0.y - a.1.y).max(0.0);
    dx.hypot(dy)
}

fn sides(l: &Loop) -> impl Iterator<Item = [Point2; 2]> + '_ {
    let pts = l.points();
    pts.iter().zip(pts.iter().cycle().skip(1)).map(|(a, b)| [*a, *b])
}

/// The point of the segment `s` nearest to `p`.
fn nearest(p: Point2, [a, b]: [Point2; 2]) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    Point2::new(a.x + t * dx, a.y + t * dy)
}

fn dist(p: Point2, q: Point2) -> f64 {
    (p.x - q.x).hypot(p.y - q.y)
}

/// The closest pair of points of two loops that do not cross, when it is
/// nearer than `under`.
fn closest(a: (&Loop, Box2), b: (&Loop, Box2), under: f64) -> Option<(Point2, Point2, f64)> {
    let near = |l: &Loop, other: Box2| -> Vec<([Point2; 2], Box2)> {
        sides(l).filter_map(|s| box_of(&s).map(|x| (s, x))).filter(|(_, x)| box_gap(*x, other) < under).collect()
    };
    let (sa, sb) = (near(a.0, b.1), near(b.0, a.1));
    // The pair, its distance, and how long the stretch is that ties with it.
    let mut best: Option<(Point2, Point2, f64, f64)> = None;
    for (s, bs) in &sa {
        for (t, bt) in &sb {
            if box_gap(*bs, *bt) >= best.map_or(under, |b| b.2 + TIE) {
                continue;
            }
            let pairs = [(s[0], nearest(s[0], *t)), (s[1], nearest(s[1], *t)), (nearest(t[0], *s), t[0]), (nearest(t[1], *s), t[1])];
            let w = pairs.iter().map(|(p, q)| dist(*p, *q)).fold(f64::INFINITY, f64::min);
            if w >= best.map_or(under, |b| b.2 + TIE) {
                continue;
            }
            // Two parallel sides are nearest along a whole stretch. The
            // distance is convex over the two sides, so the middle of the
            // stretch is nearest too: the middle of the gap, not a corner.
            let (mut end, mut long) = (None, 0.0);
            for (p, q) in pairs.iter().filter(|(p, q)| dist(*p, *q) <= w + TIE) {
                let (p0, q0) = *end.get_or_insert((*p, *q));
                if dist(p0, *p) >= long {
                    long = dist(p0, *p);
                    let mid = (Point2::new(0.5 * (p0.x + p.x), 0.5 * (p0.y + p.y)), Point2::new(0.5 * (q0.x + q.x), 0.5 * (q0.y + q.y)));
                    if best.is_none_or(|b| w < b.2 - TIE || long > b.3) {
                        best = Some((mid.0, mid.1, w, long));
                    }
                }
            }
        }
    }
    best.map(|(p, q, w, _)| (p, q, w))
}

/// The gaps between two loops of the region that are narrower than
/// `under` (mm), the narrowest first: one for each pair of loops, at its
/// closest place. Only air is a gap: the thin wall between a bore and the
/// outline of its part is none. Loops that touch (1 um) have no gap, and
/// a gap within the flattening of the round joins ([`ARC_TOL`] on each
/// wall) of `under` counts as wide enough. Empty for a value of `under`
/// that is not finite.
pub(super) fn loop_gaps(region: &Region, under: f64) -> Vec<LoopGap> {
    let under = under - 2.0 * ARC_TOL;
    if !(under.is_finite() && under > TOUCH) {
        return Vec::new();
    }
    let loops: Vec<(&Loop, Box2)> = region.loops().iter().filter_map(|l| box_of(l.points()).map(|b| (l, b))).collect();
    let mut out = Vec::new();
    for (i, a) in loops.iter().enumerate() {
        for b in loops.iter().skip(i + 1).filter(|b| box_gap(a.1, b.1) < under) {
            let Some((p, q, width)) = closest(*a, *b, under).filter(|(_, _, w)| *w > TOUCH) else { continue };
            let along = |t: f64| Point2::new(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y));
            if [0.05, 0.5, 0.95].iter().all(|t| !region.contains(along(*t))) {
                out.push(LoopGap { at: along(0.5), width });
            }
        }
    }
    out.sort_by(|a, b| a.width.total_cmp(&b.width));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::new([(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point2::new(x, y)).to_vec()).expect("rect")
    }

    fn region(loops: Vec<Loop>) -> Region {
        Region::new(loops).expect("region")
    }

    #[test]
    fn the_gap_of_two_parts_is_named_only_under_the_width() {
        let two = region(vec![rect(0.0, 0.0, 10.0, 10.0), rect(13.0, 2.0, 20.0, 8.0)]);
        let gaps = loop_gaps(&two, 6.0);
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert!((gaps[0].width - 3.0).abs() < 1e-6 && (gaps[0].at.x - 11.5).abs() < 1e-6, "{gaps:?}");
        assert!((gaps[0].at.y - 5.0).abs() < 1e-6, "the middle of the walls that face each other: {gaps:?}");
        assert!(loop_gaps(&two, 3.0).is_empty(), "a tool as wide as the gap goes in");
        for bad in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            assert!(loop_gaps(&two, bad).is_empty(), "{bad}");
        }
        assert!(loop_gaps(&Region::empty(), 6.0).is_empty());
    }

    #[test]
    fn a_wall_of_material_is_no_gap() {
        // A 2 mm ring wall, two bores with a 2 mm rib, and a part in a bore.
        assert!(loop_gaps(&region(vec![rect(0.0, 0.0, 40.0, 40.0), rect(2.0, 2.0, 38.0, 38.0)]), 6.0).is_empty());
        let rib = region(vec![rect(0.0, 0.0, 60.0, 40.0), rect(10.0, 10.0, 29.0, 30.0), rect(31.0, 10.0, 50.0, 30.0)]);
        assert!(loop_gaps(&rib, 6.0).is_empty());
        let nest = region(vec![rect(0.0, 0.0, 40.0, 40.0), rect(2.0, 2.0, 38.0, 38.0), rect(5.0, 5.0, 35.0, 35.0)]);
        let gaps = loop_gaps(&nest, 6.0);
        assert!(gaps.len() == 1 && (gaps[0].width - 3.0).abs() < 1e-6, "the bore and the part in it: {gaps:?}");
    }

    #[test]
    fn a_row_of_parts_gives_each_gap_and_the_narrowest_first() {
        let row = region(vec![rect(0.0, 0.0, 10.0, 10.0), rect(14.0, 0.0, 24.0, 10.0), rect(26.0, 0.0, 36.0, 10.0)]);
        let widths: Vec<f64> = loop_gaps(&row, 30.0).iter().map(|g| (g.width * 1e3).round() / 1e3).collect();
        assert_eq!(widths, [2.0, 4.0], "the pair with a part between them is no gap");
    }

    #[test]
    fn parts_that_touch_at_a_corner_have_no_gap() {
        let touch = region(vec![rect(0.0, 0.0, 10.0, 10.0), rect(10.0, 10.0, 20.0, 20.0)]);
        assert!(loop_gaps(&touch, 6.0).is_empty());
    }
}
