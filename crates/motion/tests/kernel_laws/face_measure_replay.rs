//! #4885: the replay of the moves on a height field of the stock and the reading of the steel boxes, parts of the
//! independent measure of a Face path (`face_measure.rs`). Provenance: our own tests; a height field of the stock
//! as in any dexel simulation.

use super::{Job, P3, Report, Seg};

struct Heights {
    cell: f64,
    nx: usize,
    ny: usize,
    h: Vec<f64>,
    j: Job,
}

impl Heights {
    fn new(j: &Job) -> Self {
        let cell = if j.flat_r > 6.0 { 1.0 } else { 0.5 };
        let [x0, y0, x1, y1] = j.stock;
        let (nx, ny) = (((x1 - x0) / cell).ceil() as usize, ((y1 - y0) / cell).ceil() as usize);
        Self { cell, nx, ny, h: vec![j.top; nx * ny], j: j.clone() }
    }
    fn centre(&self, ix: usize, iy: usize) -> (f64, f64) {
        (self.j.stock[0] + (ix as f64 + 0.5) * self.cell, self.j.stock[1] + (iy as f64 + 0.5) * self.cell)
    }
    /// Calls `f` for each cell whose centre is within `r` of `(x, y)`.
    fn near(&mut self, x: f64, y: f64, r: f64, mut f: impl FnMut(&mut f64)) {
        let c = self.cell;
        let lo = |v: f64, o: f64, n: usize| (((v - r - o) / c).floor().max(0.0) as usize).min(n);
        let hi = |v: f64, o: f64, n: usize| (((v + r - o) / c).ceil().max(0.0) as usize).min(n);
        for iy in lo(y, self.j.stock[1], self.ny)..hi(y, self.j.stock[1], self.ny) {
            for ix in lo(x, self.j.stock[0], self.nx)..hi(x, self.j.stock[0], self.nx) {
                let (cx, cy) = self.centre(ix, iy);
                if (cx - x).hypot(cy - y) <= r {
                    f(&mut self.h[iy * self.nx + ix]);
                }
            }
        }
    }
}

pub(super) fn samples(s: &Seg, every: f64) -> Vec<P3> {
    let l = ((s.b[0] - s.a[0]).powi(2) + (s.b[1] - s.a[1]).powi(2) + (s.b[2] - s.a[2]).powi(2)).sqrt();
    let n = (l / every).ceil().max(1.0) as usize;
    (0..=n).map(|i| {
        let t = i as f64 / n as f64;
        [s.a[0] + t * (s.b[0] - s.a[0]), s.a[1] + t * (s.b[1] - s.a[1]), s.a[2] + t * (s.b[2] - s.a[2])]
    }).collect()
}

/// Replays the moves in order on a height field of the stock. A horizontal feed lowers the stock under the flat to the
/// tip; a plunge or a rapid lowers nothing. The assembly is read against the standing stock: on a rapid or a plunge every
/// band, on a feed the shank and the holder, and the flute must be long enough for the bite.
pub(super) fn replay(all: &[Seg], j: &Job, r: &mut Report) {
    let mut g = Heights::new(j);
    let flute_hi = j.bands.first().map_or(f64::INFINITY, |b| b.1);
    for s in all {
        let vertical_down = !s.rapid && s.xy_len() < 1e-9 && s.b[2] < s.a[2];
        for p in samples(s, 0.25) {
            if s.rapid || vertical_down {
                let mut hit = false;
                for &(lo, _, rad) in &j.bands {
                    if p[2] + lo < j.top {
                        g.near(p[0], p[1], rad, |h| hit |= *h > p[2] + lo + 1e-6);
                    }
                }
                if hit && s.rapid {
                    r.rapid_in_stock += 1;
                    r.rapid_at.get_or_insert(p);
                } else if hit {
                    r.plunge_in_stock += 1;
                    r.rapid_at.get_or_insert(p);
                }
            } else {
                for &(lo, _, rad) in j.bands.iter().skip(1) {
                    if p[2] + lo < j.top {
                        let mut hit = false;
                        g.near(p[0], p[1], rad, |h| hit |= *h > p[2] + lo + 1e-6);
                        r.band_in_stock += usize::from(hit);
                    }
                }
                let mut short = false;
                g.near(p[0], p[1], j.flat_r, |h| short |= *h > p[2] + flute_hi + 1e-6);
                r.flute_short += usize::from(short);
                g.near(p[0], p[1], j.flat_r, |h| *h = h.min(p[2]));
            }
        }
    }
}

pub(super) fn jaws(all: &[Seg], j: &Job, r: &mut Report) {
    let reach = |b: &[f64; 6], x: f64, y: f64| (b[0] - x).max(x - b[3]).max(0.0).hypot((b[1] - y).max(y - b[4]).max(0.0));
    for s in all {
        for p in samples(s, 0.5) {
            for (bi, b) in j.jaws.iter().enumerate() {
                for (k, &(lo, hi, rad)) in j.bands.iter().enumerate() {
                    let over = p[2] + lo < b[5] && p[2] + hi > b[2];
                    if over && reach(b, p[0], p[1]) < rad {
                        if k == 0 {
                            r.jaw_cutter += 1;
                            let ov = (p[2] + hi).min(b[5]) - (p[2] + lo).max(b[2]);
                            r.jaw_first.get_or_insert((p, bi, ov, reach(b, p[0], p[1]) - rad));
                        } else {
                            r.jaw_holder += 1;
                        }
                    }
                }
            }
        }
    }
}

