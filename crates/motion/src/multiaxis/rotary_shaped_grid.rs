//! The facet grid of the flat-tool drop (#7523): the facets filed by the
//! station slab along the rotary axis and the azimuth sector about it that
//! they span, so a cutter reads only those near it. A fine mesh holds
//! thousands of facets in the stations under one cutter, and only a few
//! hundredths of them stand on the side the cutter does.
//!
//! The grid never decides: it hands over every facet whose stations meet
//! the asked span and whose arc meets the asked window (and some more),
//! each once; the exact law reads them.

use super::rotary_shaped_cull::Bound;
use std::f64::consts::TAU;

/// The azimuth sectors about the axis.
const SECTORS: usize = 64;
/// The most station slabs.
const MAX_SLABS: usize = 1024;
/// The most entries over all cells; a grid past it takes wider slabs.
const MAX_ENTRIES: usize = 16_000_000;

/// The cells a facet spans: its first and last slab, its first sector and
/// how many sectors it covers from there (wrapping round).
#[derive(Clone, Copy, Debug)]
struct Span {
    slabs: (usize, usize),
    first: usize,
    count: usize,
}

pub(super) struct Grid {
    s0: f64,
    w: f64,
    slabs: usize,
    spans: Vec<Span>,
    /// The facets of cell `slab * SECTORS + sector`: `items[start[c]..start[c + 1]]`.
    start: Vec<usize>,
    items: Vec<usize>,
}

impl Grid {
    /// Files the facets of the stations `stations` (first and last of
    /// each) and the bounds `bounds`; `w` is the wanted slab width.
    pub(super) fn new(stations: &[(f64, f64)], bounds: &[Bound], w: f64) -> Self {
        let (lo, hi) = stations.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| (a.min(s.0), b.max(s.1)));
        let span = (hi - lo).max(1e-9);
        let mut slabs = ((span / w).ceil().max(1.0) as usize).min(MAX_SLABS);
        loop {
            let w = span / slabs as f64;
            let spans: Vec<Span> = stations
                .iter()
                .zip(bounds)
                .map(|(s, b)| {
                    let (first, count) = sectors(b.arc());
                    Span { slabs: (slab(s.0, lo, w, slabs), slab(s.1, lo, w, slabs)), first, count }
                })
                .collect();
            let entries: usize = spans.iter().map(|s| (s.slabs.1 - s.slabs.0 + 1) * s.count).sum();
            if entries > MAX_ENTRIES && slabs > 1 {
                slabs /= 2;
                continue;
            }
            return Self::fill(lo, w, slabs, spans, entries);
        }
    }

    fn fill(s0: f64, w: f64, slabs: usize, spans: Vec<Span>, entries: usize) -> Self {
        let cells = |s: &Span| {
            let (first, count) = (s.first, s.count);
            (s.slabs.0..=s.slabs.1).flat_map(move |b| (0..count).map(move |k| b * SECTORS + (first + k) % SECTORS))
        };
        let mut start = vec![0usize; slabs * SECTORS + 1];
        for c in spans.iter().flat_map(cells) {
            start[c + 1] += 1;
        }
        for c in 1..start.len() {
            start[c] += start[c - 1];
        }
        let mut next = start.clone();
        let mut items = vec![0usize; entries];
        for (i, s) in spans.iter().enumerate() {
            for c in cells(s) {
                items[next[c]] = i;
                next[c] += 1;
            }
        }
        Self { s0, w, slabs, spans, start, items }
    }

    /// Every facet that may stand in the stations `lo..hi` within `half`
    /// of the azimuth `az`, each handed to `f` once, until it says stop
    /// (true). The order is that of the cells, the same for every run.
    pub(super) fn near(&self, (lo, hi): (f64, f64), (az, half): (f64, f64), mut f: impl FnMut(usize) -> bool) {
        if hi < self.s0 || lo > self.s0 + self.w * self.slabs as f64 + 1e-9 {
            return;
        }
        let (b0, b1) = (slab(lo, self.s0, self.w, self.slabs), slab(hi, self.s0, self.w, self.slabs));
        let (q0, count) = sectors((az, half));
        for b in b0..=b1 {
            for k in 0..count {
                let sector = (q0 + k) % SECTORS;
                let c = b * SECTORS + sector;
                for &i in &self.items[self.start[c]..self.start[c + 1]] {
                    // Read in the first cell of the window it spans only.
                    let s = &self.spans[i];
                    let covers = (q0 + SECTORS - s.first) % SECTORS < s.count;
                    if b != s.slabs.0.max(b0) || sector != if covers { q0 } else { s.first } {
                        continue;
                    }
                    if f(i) {
                        return;
                    }
                }
            }
        }
    }
}

/// The first sector and the count of sectors of the arc of half width
/// `half` about `mid`, a little wider than it.
fn sectors((mid, half): (f64, f64)) -> (usize, usize) {
    let size = TAU / SECTORS as f64;
    let half = half + 1e-6;
    if !(mid.is_finite() && 2.0 * half + 2.0 * size < TAU) {
        return (0, SECTORS);
    }
    let lo = ((mid - half) / size).floor();
    let hi = ((mid + half) / size).floor();
    (lo.rem_euclid(SECTORS as f64) as usize % SECTORS, (hi - lo) as usize + 1)
}

fn slab(s: f64, s0: f64, w: f64, n: usize) -> usize {
    (((s - s0) / w).floor().max(0.0) as usize).min(n - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;
    use crate::multiaxis::rotary_shaped_cull::Frame;

    /// Against a plain list of every facet: each one whose stations and
    /// arc meet the asked window is handed over, and none twice - with
    /// arcs over the seam at half a turn, whole turns, and slabs passed.
    #[test]
    fn the_grid_hands_over_every_facet_in_the_window_once() {
        let f = Frame::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0));
        let at = |x: f64, r: f64, t: f64| Point3::new(x, r * t.cos(), r * t.sin());
        let mut tris = Vec::new();
        for k in 0..90 {
            let t = TAU * f64::from(k) / 90.0;
            tris.push([at(0.0, 10.0, t), at(0.0, 10.0, t + 0.07), at(40.0, 10.0, t)]);
            tris.push([at(7.0, 5.0, t), at(9.0, 5.0, t + 0.9), at(8.0, 5.0, t + 0.4)]);
            tris.push([at(20.0, 0.0, 0.0), at(20.0, 5.0, t), at(20.0, 5.0, t + 0.07)]);
        }
        let bounds: Vec<Bound> = tris.iter().map(|v| f.bound(v)).collect();
        let stations: Vec<(f64, f64)> = tris.iter().map(|v| (v[0].x.min(v[1].x).min(v[2].x), v[0].x.max(v[1].x).max(v[2].x))).collect();
        let g = Grid::new(&stations, &bounds, 1.5);
        for (lo, hi) in [(-3.0, -1.0), (-3.0, 0.0), (6.0, 9.5), (19.0, 60.0), (-9.0, 99.0)] {
            for az in [-3.1, -1.0, 0.0, 0.8, 3.1, 7.0] {
                for half in [0.01, 0.3, 1.6, 3.05, std::f64::consts::PI] {
                    let mut got = vec![0u32; tris.len()];
                    g.near((lo, hi), (az, half), |i| {
                        got[i] += 1;
                        false
                    });
                    assert!(got.iter().all(|&n| n <= 1), "a facet handed over twice");
                    for (i, b) in bounds.iter().enumerate() {
                        let meets = stations[i].1 >= lo && stations[i].0 <= hi && b.in_window((az, half));
                        assert!(!meets || got[i] == 1, "facet {i} missed: {lo}..{hi} about {az} by {half}");
                    }
                }
            }
        }
    }
}
