//! #4888: the two replays of the independent measure of a Circular path (`circular_measure.rs`): the contact angle
//! of the cutter in cut order, and the stock as a height field under the whole tool. Provenance: our own tests; a
//! height field of the stock as in any dexel simulation.

use super::{Job, Piece, Report, SAME_Z, Seg, seg_dist};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// One straight piece of a cut.
type Bit = ([f64; 3], [f64; 3]);

/// The cut of one level so far, by square cells of one tool radius.
struct Cleared {
    r: f64,
    cells: HashMap<(i64, i64), Vec<Bit>>,
}

impl Cleared {
    fn cell(&self, x: f64, y: f64) -> (i64, i64) {
        ((x / self.r).floor() as i64, (y / self.r).floor() as i64)
    }
    /// `a` to `b` is at most half a tool radius long, so that its middle finds it.
    fn add(&mut self, a: [f64; 3], b: [f64; 3]) {
        let k = self.cell(0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1]));
        self.cells.entry(k).or_default().push((a, b));
    }
    /// The cuts that can reach the rim of the cutter at `p`.
    fn near(&self, p: [f64; 3]) -> Vec<Bit> {
        let (i, j) = self.cell(p[0], p[1]);
        let cells = (i - 3..=i + 3).flat_map(|i| (j - 3..=j + 3).filter_map(move |j| self.cells.get(&(i, j))));
        cells.flatten().filter(|(a, b)| seg_dist([p[0], p[1]], *a, *b) < 2.0 * self.r).copied().collect()
    }
}

/// The contact angle (deg) at each place of the level at `z`, in cut order: the part of the front half of the rim that
/// stands in stock that no earlier cut of the level took. The flat circle that closes a helix belongs to the entry and
/// is not read: it only takes the slope that the last turn left.
pub(super) fn contact(all: &[Piece], segs: &[Seg], z: f64, j: &Job, r: &mut Report) {
    let mut done = Cleared { r: j.r, cells: HashMap::new() };
    let (mut turned, mut walked, mut slot, mut after) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut closing: Option<([f64; 2], f64, f64)> = None;
    let mut last_mv = usize::MAX;
    let mut skip = false;
    for s in segs.iter().filter(|s| !s.rapid) {
        let p = &all[s.mv];
        if s.mv != last_mv {
            last_mv = s.mv;
            skip = false;
            match (p.arc, p.flat()) {
                (Some((c, rad, _)), false) => closing = Some((c, rad, 0.0)),
                (Some((c, rad, sweep)), true) => {
                    if let Some((k, kr, used)) = &mut closing
                        && (c[0] - k[0]).hypot(c[1] - k[1]) < 1e-5
                        && (rad - *kr).abs() < 1e-5
                        && *used < TAU - 1e-3
                    {
                        *used += sweep.abs();
                        skip = true;
                    } else {
                        closing = None;
                    }
                }
                _ => closing = None,
            }
        }
        if (s.b[2] - z).abs() > SAME_Z {
            continue;
        }
        if (s.a[2] - z).abs() > SAME_Z {
            done.add(s.b, s.b);
            continue;
        }
        let l = (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1]);
        let step = if walked < 60.0 { 0.25 } else { 1.0f64 }.min(0.4 * j.r);
        let n = (l / step).ceil().max(1.0) as usize;
        let head = (s.b[1] - s.a[1]).atan2(s.b[0] - s.a[0]);
        let at = |t: f64| [s.a[0] + t * (s.b[0] - s.a[0]), s.a[1] + t * (s.b[1] - s.a[1]), z];
        for i in 0..n {
            let (a, b) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
            if !skip {
                let rim = |k: usize| {
                    let t = head + (k as f64 - 89.5).to_radians();
                    [a[0] + j.r * t.cos(), a[1] + j.r * t.sin()]
                };
                let old = done.near(a);
                let gone = |q: [f64; 2]| old.iter().rev().any(|(a, b)| seg_dist(q, *a, *b) < j.r - 0.004);
                let deg = (0..180).map(rim).filter(|q| j.height(q[0], q[1]).is_some_and(|h| h > z + 1e-9) && !gone(*q)).count() as f64;
                if turned >= TAU {
                    after = after.max(deg);
                } else {
                    r.contact_first = r.contact_first.max(deg);
                }
                slot += if deg > 170.0 { l / n as f64 } else { 0.0 };
                walked += l / n as f64;
                turned += ((b[1].atan2(b[0]) - a[1].atan2(a[0]) + PI).rem_euclid(TAU) - PI).abs();
            }
            done.add(a, b);
        }
    }
    (r.slot_mm, r.contact_after) = (r.slot_mm.max(slot), r.contact_after.max(after));
}

struct Field {
    cell: f64,
    half: f64,
    n: usize,
    h: Vec<f64>,
}

impl Field {
    fn new(j: &Job) -> Self {
        let cell = (j.r / 15.0).clamp(0.1, 0.6);
        let half = j.bore + j.bands.iter().map(|b| b.2).fold(j.r, f64::max) + 1.0;
        let n = (2.0 * half / cell).ceil() as usize;
        let c = |i: usize| (i as f64 + 0.5) * cell - half;
        let h = (0..n * n).map(|k| j.height(c(k % n), c(k / n)).unwrap_or(f64::NEG_INFINITY)).collect();
        Self { cell, half, n, h }
    }
    /// Calls `f` with the height of each cell and its distance to the segment, within `r` of it.
    fn near(&mut self, a: [f64; 3], b: [f64; 3], r: f64, mut f: impl FnMut(&mut f64, f64)) {
        let lo = |v: f64| (((v - r + self.half) / self.cell).floor().max(0.0) as usize).min(self.n);
        let hi = |v: f64| (((v + r + self.half) / self.cell).ceil().max(0.0) as usize).min(self.n);
        let (x0, x1, y0, y1) = (lo(a[0].min(b[0])), hi(a[0].max(b[0])), lo(a[1].min(b[1])), hi(a[1].max(b[1])));
        for iy in y0..y1 {
            for ix in x0..x1 {
                let q = [(ix as f64 + 0.5) * self.cell - self.half, (iy as f64 + 0.5) * self.cell - self.half];
                let d = seg_dist(q, a, b);
                if d <= r {
                    f(&mut self.h[iy * self.n + ix], d);
                }
            }
        }
    }
}

/// Replays the moves in order on a height field of the stock. Each feed lowers the stock under the flat of the cutter;
/// a rapid lowers nothing. The whole tool is read against the stock that stands at that moment, before the cut.
pub(super) fn replay(all: &[Piece], segs: &[Seg], j: &Job, r: &mut Report) {
    let mut g = Field::new(j);
    let flute = j.bands.first().map_or(f64::INFINITY, |b| b.1);
    let mut taken = vec![0.0f64; r.levels.len()];
    for s in segs {
        let l = (s.b[0] - s.a[0]).hypot(s.b[1] - s.a[1]);
        let n = (l / 0.5).ceil().max(1.0) as usize;
        let at = |t: f64| [s.a[0] + t * (s.b[0] - s.a[0]), s.a[1] + t * (s.b[1] - s.a[1]), s.a[2] + t * (s.b[2] - s.a[2])];
        let stated = l < 1e-9 && s.b[2] < s.a[2] && s.b[0].hypot(s.b[1]) <= j.plunge_r;
        for i in 0..n {
            let (a, b) = (at(i as f64 / n as f64), at((i + 1) as f64 / n as f64));
            let z = a[2].min(b[2]);
            for &[x0, y0, z0, x1, y1, z1] in &j.jaws {
                let (x, y) = (b[0] + j.c[0], b[1] + j.c[1]);
                let gap = (x0 - x).max(x - x1).max(0.0).hypot((y0 - y).max(y - y1).max(0.0));
                r.jaw += j.bands.iter().filter(|(lo, hi, rad)| z + lo < z1 - 1e-9 && z + hi > z0 + 1e-9 && gap <= *rad).count();
            }
            if z >= j.top - 1e-9 && z >= j.stock_max() - 1e-9 {
                continue;
            }
            for (k, &(lo, _, rad)) in j.bands.iter().enumerate() {
                // The cutter itself is read on a rapid and on a plunge that the job does not state.
                let cutter = k == 0;
                if (cutter && !s.rapid && (l > 1e-9 || stated)) || z + lo >= j.stock_max() {
                    continue;
                }
                let mut hit = false;
                g.near(b, b, rad - 0.01, |h, _| hit |= *h > z + lo + 1e-6);
                if hit && cutter {
                    *(if s.rapid { &mut r.rapid_in_stock } else { &mut r.plunge_in_stock }) += 1;
                } else if hit {
                    r.band_in_stock += 1;
                    r.band_first.get_or_insert((b, k));
                }
            }
            if s.rapid {
                continue;
            }
            let (top, mut short, mut took) = (a[2].max(b[2]).min(if l < 1e-9 { z } else { f64::INFINITY }), false, 0.0f64);
            let mut bite = 0.0f64;
            g.near(a, b, j.r, |h, d| {
                if *h > top {
                    short |= *h > top + flute + 1e-6;
                    bite = if d < j.r - 0.02 { bite.max(*h - top) } else { bite };
                    took += *h - top;
                    *h = top;
                }
            });
            r.flute_short += usize::from(short);
            r.max_bite = r.max_bite.max(bite);
            if (all[s.mv].flat() || l < 1e-9)
                && let Some(k) = r.levels.iter().position(|v| (v - z).abs() < SAME_Z)
            {
                taken[k] += took;
            }
        }
    }
    r.air_levels = taken.iter().filter(|t| **t < 1e-6).count();
}

impl Job {
    /// The highest point of the stock.
    pub fn stock_max(&self) -> f64 {
        self.patches.iter().map(|p| match *p {
            super::Patch::Disc(_, z) | super::Patch::Box(_, z) => z,
        }).fold(self.top, f64::max)
    }
}
