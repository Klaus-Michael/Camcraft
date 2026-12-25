//! #8398: the stock law of the bore side's straight ramp chord. A lower
//! level's column is open only along the path that the levels above cut
//! (`contour_bore::column_top`); off it, the core of the pocket stands at
//! the top of the cut. A straight ramp stands only where it meets at most
//! the level's own step of stock at each point.
//! Provenance: our own law (the axial engagement of a flat end mill is the
//! stock it meets above its tip); no vendor material consulted.

use crate::cl::{Move, MoveKind};
use crate::geo2d::Point2;

use super::contour_bore::{ON_PATH, column_top, dist};
use super::contour_entry::seg_dist;

/// `column_top` at the reads of one chord `st -> e`: the same value at
/// each read, at the cost of the path near the read only. The plunges and
/// the path's segments are taken once: those whose box comes near the
/// chord's box, each segment filed in the bins along the chord that its
/// box spans. A read outside the chord's box takes `column_top` itself.
pub(super) struct ChordColumn<'a> {
    done: &'a [Move],
    path: &'a [Point2],
    st: Point2,
    u: (f64, f64),
    l2: f64,
    lo: Point2,
    hi: Point2,
    dives: Vec<Point2>,
    /// Segments read at every point (a box that is not finite).
    always: Vec<usize>,
    bins: Vec<Vec<usize>>,
    prev_z: f64,
    top: f64,
}

/// The margin (mm, and of the place along the chord) on every box: far
/// over the rounding of a read, far under any distance that matters.
const PAD: f64 = 1e-6;

impl<'a> ChordColumn<'a> {
    pub(super) fn new(done: &'a [Move], path: &'a [Point2], st: Point2, e: Point2, prev_z: f64, top: f64) -> Self {
        let lo = Point2::new(st.x.min(e.x) - PAD, st.y.min(e.y) - PAD);
        let hi = Point2::new(st.x.max(e.x) + PAD, st.y.max(e.y) + PAD);
        let u = (e.x - st.x, e.y - st.y);
        let l2 = u.0 * u.0 + u.1 * u.1;
        let scale = [lo.x, lo.y, hi.x, hi.y].iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        // Bins only where a read's place along the chord is exact to far
        // under PAD (a chord over 1 mm, coordinates under 1e6 mm).
        let n = if l2 > 1.0 && scale < 1e6 { path.len().clamp(1, 4096) } else { 1 };
        let mut c = Self { done, path, st, u, l2, lo, hi, dives: Vec::new(), always: Vec::new(), bins: vec![Vec::new(); n], prev_z, top };
        c.dives = done
            .iter()
            .filter(|mv| mv.kind == MoveKind::Plunge && mv.to.z <= prev_z + 1e-9 && c.inside(Point2::new(mv.to.x, mv.to.y)))
            .map(|mv| Point2::new(mv.to.x, mv.to.y))
            .collect();
        let r = ON_PATH + PAD;
        for (i, w) in path.windows(2).enumerate() {
            let (x0, x1) = (w[0].x.min(w[1].x) - r, w[0].x.max(w[1].x) + r);
            let (y0, y1) = (w[0].y.min(w[1].y) - r, w[0].y.max(w[1].y) + r);
            // Dropped only where the boxes are provably apart.
            if x1 < lo.x || x0 > hi.x || y1 < lo.y || y0 > hi.y {
                continue;
            }
            let ts = [(x0, y0), (x0, y1), (x1, y0), (x1, y1)].map(|(x, y)| c.along(Point2::new(x, y)));
            if n == 1 {
                c.bins[0].push(i);
            } else if ts.iter().all(|t| t.is_finite()) {
                let t0 = ts.iter().fold(f64::INFINITY, |m, &t| m.min(t));
                let t1 = ts.iter().fold(f64::NEG_INFINITY, |m, &t| m.max(t));
                for k in c.bin(t0 - PAD)..=c.bin(t1 + PAD) {
                    c.bins[k].push(i);
                }
            } else {
                c.always.push(i);
            }
        }
        c
    }

    fn inside(&self, q: Point2) -> bool {
        q.x >= self.lo.x && q.x <= self.hi.x && q.y >= self.lo.y && q.y <= self.hi.y
    }

    /// Where `q` falls along the chord (0 at `st`, 1 at `e`).
    fn along(&self, q: Point2) -> f64 {
        ((q.x - self.st.x) * self.u.0 + (q.y - self.st.y) * self.u.1) / self.l2
    }

    /// The bin of a finite place along the chord (monotone in `t`).
    fn bin(&self, t: f64) -> usize {
        let n = self.bins.len();
        ((t.clamp(0.0, 1.0) * n as f64) as usize).min(n - 1)
    }

    /// `column_top(done, path, q, prev_z, top)`, the same bits.
    pub(super) fn top(&self, q: Point2) -> f64 {
        let t = self.along(q);
        if !self.inside(q) || (self.bins.len() > 1 && !t.is_finite()) {
            return column_top(self.done, self.path, q, self.prev_z, self.top);
        }
        let p = self.path;
        let near = |i: &usize| seg_dist(p[*i], p[*i + 1], q) <= ON_PATH;
        let bin = &self.bins[if self.bins.len() == 1 { 0 } else { self.bin(t) }];
        let on_path = (p.len() == 1 && dist(p[0], q) <= ON_PATH) || bin.iter().any(near) || self.always.iter().any(near);
        let dived = self.dives.iter().any(|d| d.x == q.x && d.y == q.y);
        if on_path || dived { self.prev_z } else { self.top.max(self.prev_z) }
    }
}

/// Does the straight ramp `st` at `zf` -> `e` at `z` meet at most `step`
/// mm of stock at each point? `top(q)` is the material's top over a dive
/// at `q`. Read at a pitch of a hundredth of the tool diameter, so a chord
/// that leaves the cut path between two reads strays under that from it.
pub(super) fn chord_within_step(st: Point2, e: Point2, zf: f64, z: f64, step: f64, tool_d: f64, top: impl Fn(Point2) -> f64) -> bool {
    let run = (e.x - st.x).hypot(e.y - st.y);
    let pitch = (tool_d * 0.01).max(0.005);
    let n = (run / pitch).ceil().clamp(1.0, 1e5) as usize;
    (0..=n).all(|k| {
        let t = k as f64 / n as f64;
        let q = Point2::new(st.x + (e.x - st.x) * t, st.y + (e.y - st.y) * t);
        top(q) - (zf + (z - zf) * t) <= step + 1e-9
    })
}

#[cfg(test)]
mod tests {
    use super::{ChordColumn, chord_within_step};
    use crate::cl::{Move, MoveKind};
    use crate::geo2d::Point2;
    use crate::geometry::Point3;

    const ST: Point2 = Point2 { x: 0.0, y: 0.0 };
    const E: Point2 = Point2 { x: 10.0, y: 0.0 };

    #[test]
    fn a_chord_over_the_floor_above_stands_and_one_over_the_core_does_not() {
        // From the floor above (24.5) down to 24.0: 0.5 mm of stock at the end.
        assert!(chord_within_step(ST, E, 24.5, 24.0, 0.5, 6.0, |_| 24.5));
        // The core at 36.5 anywhere under the chord: 12 mm and more.
        assert!(!chord_within_step(ST, E, 24.5, 24.0, 0.5, 6.0, |q| if q.x > 4.0 && q.x < 6.0 { 36.5 } else { 24.5 }));
    }

    #[test]
    fn the_step_is_a_closed_bound() {
        // Exactly the step at the end stands; a micron more does not.
        assert!(chord_within_step(ST, E, 25.0, 24.0, 1.0, 6.0, |_| 25.0));
        assert!(!chord_within_step(ST, E, 25.0, 24.0, 1.0, 6.0, |_| 25.001));
    }

    #[test]
    fn a_narrow_core_between_the_ends_is_read() {
        // Both ends on the path, a strip of core 0.1 mm wide in the middle:
        // the pitch (0.06 mm for a 6 mm tool) reads it.
        let strip = |q: Point2| if (q.x - 5.03).abs() < 0.05 { 36.5 } else { 24.5 };
        assert!(!chord_within_step(ST, E, 24.5, 24.0, 0.5, 6.0, strip));
    }

    #[test]
    fn a_chord_that_starts_over_the_top_meets_only_its_own_step() {
        // The first level: the chord descends from over the top of the cut.
        assert!(chord_within_step(ST, E, 38.5, 32.5, 4.0, 6.0, |_| 36.5));
        assert!(!chord_within_step(ST, E, 38.5, 32.5, 3.9, 6.0, |_| 36.5));
    }

    /// Compares `ChordColumn::top` with `column_top` bit for bit at
    /// 20001 reads of the chord and at `extra`; returns the reads on the
    /// path or a dive.
    fn same_bits(done: &[Move], path: &[Point2], st: Point2, e: Point2, extra: &[Point2]) -> usize {
        let col = ChordColumn::new(done, path, st, e, 5.0, 9.0);
        let at = |t: f64| Point2::new(st.x + (e.x - st.x) * t, st.y + (e.y - st.y) * t);
        let mut on = 0;
        for q in (0..=20_000).map(|k| at(f64::from(k) / 20_000.0)).chain(extra.iter().copied()) {
            let want = super::column_top(done, path, q, 5.0, 9.0);
            assert_eq!(col.top(q).to_bits(), want.to_bits(), "at {q:?}");
            on += usize::from(want == 5.0);
        }
        on
    }

    #[test]
    fn the_chord_column_reads_the_same_bits_as_column_top() {
        // A lead-in along the second half of the chord in fine pieces, on
        // to a 64-gon ring of r 40; two plunges on chord reads (one at the
        // plane above, one under it) and one off the chord.
        let (st, e) = (Point2::new(-39.0, -7.0), Point2::new(40.0, 0.0));
        let at = |t: f64| Point2::new(st.x + (e.x - st.x) * t, st.y + (e.y - st.y) * t);
        let mut path: Vec<Point2> = (200..400).map(|k| at(f64::from(k) / 400.0)).collect();
        path.extend((0..=64).map(|k| {
            let t = f64::from(k) / 64.0 * std::f64::consts::TAU;
            Point2::new(40.0 * t.cos(), 40.0 * t.sin())
        }));
        let dive = |q: Point2, z: f64| Move::new(MoveKind::Plunge, Point3::new(q.x, q.y, 9.0), Point3::new(q.x, q.y, z), None);
        let done = vec![dive(at(0.25), 5.0), dive(at(0.3), 4.0), dive(Point2::new(3.0, 3.0), 4.0)];
        let extra = [at(0.25), at(0.3), Point2::new(3.0, 3.0), Point2::new(40.0, 0.0), Point2::new(0.0, 40.0)];
        let on = same_bits(&done, &path, st, e, &extra);
        // Both kinds of read occur: on the path or a dive, and the core.
        assert!(on > 9_000 && on < 12_000, "{on}");
        // A path that runs beside an axis-parallel chord, 0.05 um off it:
        // on the path, though its box (a line) misses the chord's.
        let side: Vec<Point2> = (0..=40).map(|k| Point2::new(2.0 + f64::from(k) * 0.15, 5e-5)).collect();
        let on = same_bits(&[], &side, Point2::new(0.0, 0.0), Point2::new(10.0, 0.0), &[]);
        assert!(on > 11_000 && on < 13_000, "{on}");
    }
}
