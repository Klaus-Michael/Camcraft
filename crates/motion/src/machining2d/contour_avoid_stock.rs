//! #8397: stock a clipped contour has already opened, so a later piece
//! does not feed more than one stepdown into a place the levels above
//! left standing.
//!
//! A place counts as opened only where earlier cuts opened the WHOLE tool
//! disc: a cut along a line opens the stock up to one tool radius from
//! that line, so a disc whose center stands beside the line still has a
//! crescent of standing stock under it. The disc is proved by square
//! cells: a cell is opened when one cut reaches every point of it, and a
//! cell that is still not proved at the leaf size counts as standing.
//! Every rounding is thus on the safe side - an extra pass, never a deep
//! one.
//! Provenance: the axial checks of issues #8397 and #8864 (a height grid
//! read 0.02 mm inside the tool radius) and plane geometry of a swept
//! disc; no vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;

/// The axial check reads the disc this far inside the tool radius. A
/// graze at exactly the radius leaves that ring of stock standing. A rest
/// thinner than this is not seen: at 0.05 a small corner arc of the level
/// above hid a rest of 0.05 mm that a sharp corner then cut at the full
/// depth of all levels above (#8864).
const OPEN_INSET: f64 = 0.02;
/// Leaf half-diagonal of the cell proof, as a part of the inset. Two of
/// them and the chord error of a flattened arc fit in the inset, so a
/// path cut again on its own line always proves.
const LEAF: f64 = 0.2;
/// Chord error of a posted arc that is read back.
const CHORD: f64 = 0.005;

/// One tool-center polyline already cut, with the Z it reached.
struct Cut {
    path: Vec<Point2>,
    z: f64,
    min: Point2,
    max: Point2,
}

/// The tool-center cuts already posted, read from the path itself.
#[derive(Default)]
pub(super) struct Opened {
    cuts: Vec<Cut>,
    read: usize,
}

impl Opened {
    /// Read the moves posted since the last call. A sloped cut counts at
    /// its higher end; a straight dive opens its column to its lower end.
    pub(super) fn read(&mut self, moves: &[Move]) {
        for m in moves.get(self.read..).unwrap_or_default() {
            if m.kind == MoveKind::Rapid {
                continue;
            }
            for (a, b) in m.segments3(CHORD) {
                let z = if a.x == b.x && a.y == b.y { a.z.min(b.z) } else { a.z.max(b.z) };
                self.remember(Point2::new(a.x, a.y), Point2::new(b.x, b.y), z);
            }
        }
        self.read = moves.len();
    }

    /// One cut from `a` to `b` at `z`, joined to the cut before it.
    fn remember(&mut self, a: Point2, b: Point2, z: f64) {
        if ![a.x, a.y, b.x, b.y, z].iter().all(|v| v.is_finite()) {
            return;
        }
        let joined = self.cuts.last().is_some_and(|c| {
            c.z.to_bits() == z.to_bits() && c.path.last().is_some_and(|e| e.x == a.x && e.y == a.y)
        });
        if !joined {
            self.cuts.push(Cut { path: vec![a], z, min: a, max: a });
        }
        if let Some(c) = self.cuts.last_mut() {
            c.path.push(b);
            c.min = Point2::new(c.min.x.min(b.x), c.min.y.min(b.y));
            c.max = Point2::new(c.max.x.max(b.x), c.max.y.max(b.y));
        }
    }

    /// The cut segments within `reach` of `q`, newest first.
    fn near(&self, q: Point2, reach: f64) -> impl Iterator<Item = (Point2, Point2, f64)> + '_ {
        self.cuts
            .iter()
            .rev()
            .filter(move |c| {
                q.x >= c.min.x - reach && q.x <= c.max.x + reach && q.y >= c.min.y - reach && q.y <= c.max.y + reach
            })
            .flat_map(|c| c.path.windows(2).map(move |w| (w[0], w[1], c.z)))
            .filter(move |&(a, b, _)| dist2_seg(a, b, q) <= reach * reach)
    }
}

fn dist2_seg(a: Point2, b: Point2, q: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (a.x + dx * t - q.x, a.y + dy * t - q.y);
    x * x + y * y
}

/// The proof of one tool disc.
struct Disc<'a> {
    cuts: &'a [(Point2, Point2, f64)],
    q: Point2,
    /// The radius that is read, and the radius that a cut opens.
    r: f64,
    tool_r: f64,
    top: f64,
    leaf: f64,
}

impl Disc<'_> {
    /// Lowest Z that one cut opened over everything within `hd` of `c`.
    fn floor(&self, c: Point2, hd: f64) -> f64 {
        let reach = self.tool_r - hd;
        if reach < 0.0 {
            return self.top;
        }
        self.cuts
            .iter()
            .filter(|&&(a, b, z)| z < self.top && dist2_seg(a, b, c) <= reach * reach)
            .fold(self.top, |m, &(_, _, z)| m.min(z))
    }

    /// The highest standing stock in the cell at `c` of half side `h`, or
    /// `known` when that is not lower.
    fn highest(&self, c: Point2, h: f64, known: f64) -> f64 {
        let hd = h * std::f64::consts::SQRT_2;
        let off = (c.x - self.q.x).hypot(c.y - self.q.y);
        if known >= self.top || off > self.r + hd {
            return known;
        }
        let all = self.floor(c, hd);
        if all <= known {
            return known;
        }
        if hd <= self.leaf {
            return all;
        }
        let mut known = if off <= self.r { known.max(self.floor(c, 0.0)) } else { known };
        let k = h * 0.5;
        for (sx, sy) in [(-k, -k), (k, -k), (-k, k), (k, k)] {
            known = self.highest(Point2::new(c.x + sx, c.y + sy), k, known);
        }
        known
    }
}

/// The highest stock that stands under the tool anywhere on `paths`, or
/// `low` when none stands above it.
fn standing(opened: &Opened, top: f64, low: f64, tool_r: f64, paths: &[&[Point2]]) -> f64 {
    let inset = OPEN_INSET.min(tool_r * 0.25);
    let r = tool_r - inset;
    // Between two samples the swept disc bulges past both by the sagitta
    // of this chord, one leaf at most.
    let gap = (8.0 * r * inset * LEAF).sqrt();
    let mut known = low;
    for path in paths {
        // On a stretch that one cut already ran along, the disc is inside
        // that cut's own sweep (a swept disc is convex).
        let along = |a: Point2, b: Point2| {
            opened.near(a, inset).any(|(c, d, z)| z <= low && dist2_seg(c, d, b) <= inset * inset)
        };
        let mut at = |q: Point2| {
            if known < top && !opened.near(q, inset).any(|(_, _, z)| z <= known) {
                let cuts: Vec<_> = opened.near(q, r + tool_r).collect();
                known = Disc { cuts: &cuts, q, r, tool_r, top, leaf: inset * LEAF }.highest(q, r, known);
            }
        };
        if let Some(&q) = path.first() {
            at(q);
        }
        for w in path.windows(2) {
            let (a, b) = (w[0], w[1]);
            if along(a, b) {
                continue;
            }
            let n = ((b.x - a.x).hypot(b.y - a.y) / gap).ceil().clamp(1.0, 1e6) as usize;
            for k in 1..=n {
                let t = k as f64 / n as f64;
                at(Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t));
            }
        }
    }
    known
}

/// Z passes along `paths` down to `target`, each at most one `step` below
/// the stock that stands under it. One pass when `target` is already
/// within a step of the opened stock everywhere on `paths`. A pass opens
/// every disc of its own path, so the next one is one step lower.
pub(super) fn stock_planes(opened: &Opened, top: f64, step: f64, tool_r: f64, paths: &[&[Point2]], target: f64) -> Vec<f64> {
    let sane = step > 0.0 && step.is_finite() && target.is_finite() && top.is_finite() && tool_r > 0.0 && tool_r.is_finite();
    if !sane || paths.iter().any(|p| p.iter().any(|q| !(q.x.is_finite() && q.y.is_finite()))) {
        return vec![target];
    }
    let low = target + step + 1e-6;
    if top <= low {
        return vec![target];
    }
    let high = standing(opened, top, low, tool_r, paths);
    let mut out = Vec::new();
    if high > low {
        let passes = ((high - target - 1e-6) / step).ceil().max(1.0) as usize;
        out.extend((1..passes).map(|k| high - step * k as f64));
    }
    out.push(target);
    out
}

#[cfg(test)]
mod tests {
    use super::{Opened, stock_planes};
    use crate::geo2d::Point2;

    fn line(a: (f64, f64), b: (f64, f64)) -> Vec<Point2> {
        vec![Point2::new(a.0, a.1), Point2::new(b.0, b.1)]
    }

    fn cut(o: &mut Opened, a: (f64, f64), b: (f64, f64), z: f64) {
        o.remember(Point2::new(a.0, a.1), Point2::new(b.0, b.1), z);
    }

    /// Radius 3, stock to Z 0, stepdown 4, the target two steps down.
    fn planes(opened: &Opened, path: &[Point2]) -> Vec<f64> {
        stock_planes(opened, 0.0, 4.0, 3.0, &[path], -8.0)
    }

    #[test]
    fn a_path_on_its_own_earlier_cut_takes_one_pass() {
        let mut o = Opened::default();
        let l = line((0.0, 0.0), (20.0, 0.0));
        o.remember(l[0], l[1], -4.0);
        assert_eq!(planes(&o, &l), [-8.0]);
        assert_eq!(planes(&o, &line((15.0, 0.0), (5.0, 0.0))), [-8.0]);
    }

    #[test]
    fn a_center_near_a_cut_is_not_opened_while_its_disc_is_not() {
        let mut o = Opened::default();
        cut(&mut o, (0.0, 0.0), (20.0, 0.0), -4.0);
        for off in [0.5, 1.0, 2.0, 2.9] {
            assert_eq!(planes(&o, &line((5.0, off), (15.0, off))), [-4.0, -8.0], "{off} mm beside the cut");
        }
    }

    #[test]
    fn a_disc_that_two_cuts_open_together_is_opened() {
        let mut o = Opened::default();
        cut(&mut o, (0.0, -1.0), (20.0, -1.0), -4.0);
        cut(&mut o, (0.0, 1.0), (20.0, 1.0), -4.0);
        assert_eq!(planes(&o, &line((8.0, 0.0), (12.0, 0.0))), [-8.0]);
    }

    #[test]
    fn a_gap_in_the_middle_of_a_segment_is_seen() {
        let mut o = Opened::default();
        cut(&mut o, (0.0, 0.0), (10.0, 0.0), -4.0);
        cut(&mut o, (18.0, 0.0), (30.0, 0.0), -4.0);
        assert_eq!(planes(&o, &line((2.0, 0.0), (28.0, 0.0))), [-4.0, -8.0]);
    }

    /// #8864: the level above rounded a corner of 56 degrees with an arc of
    /// 0.25 mm (two chords here), 0.033 mm short of the sharp point.
    #[test]
    fn a_sharp_corner_over_a_thin_rest_of_a_rounded_one_steps_down() {
        let mut o = Opened::default();
        let (t1, mid, v, t2) = ((-1.3205, -13.8758), (-1.1996, -13.8852), (-1.194, -13.918), (-1.0884, -13.8364));
        cut(&mut o, (-9.542, -11.132), t1, -4.0);
        cut(&mut o, t1, mid, -4.0);
        cut(&mut o, mid, t2, -4.0);
        cut(&mut o, t2, (10.25, -5.077), -4.0);
        assert_eq!(planes(&o, &line((-9.542, -11.132), v)), [-4.0, -8.0]);
    }

    #[test]
    fn uncut_stock_steps_down_from_the_top() {
        let got = stock_planes(&Opened::default(), 0.0, 4.0, 3.0, &[&line((0.0, 0.0), (5.0, 0.0))], -10.0);
        assert_eq!(got, [-4.0, -8.0, -10.0]);
    }
}
