//! The developed radial field of the rotary law ([`super::rotary`]):
//! the standing radius `M(θ, v)` and the part's `P(θ, v)` over the
//! azimuth and station cells about the fitted axis, the flute's carve
//! of `M`, and the bands' conviction against both - with the spot each
//! conviction names (#6716): the point on the struck material's own
//! skin and the band's depth inside that material.
//!
//! Provenance: the developed (unwrapped) surface of a turned work and
//! radial rest-material reading from public 4-axis / mill-turn CAM
//! literature; the ray geometry is [`super::rotary_geom`]'s (sources
//! cited there). Our own design; no vendor source consulted.

use crate::geometry::{Point3, Triangle};

use super::probe::Atom;
use super::rotary::RotaryAxis;
use super::rotary_geom::{add_s, cross, dot, p3, ray_tri, shapes, sub, unit, Shape, V3};

/// Field size cap: the cell grows until the grid fits.
const MAX_CELLS: usize = 2_000_000;

/// A convicted cell's reading, named for the finding (#6716): the point
/// on the struck material's surface at the cell's ray, and the radial
/// depth the band's leading edge stands inside that material (the
/// flute's reach ends that far short of it).
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub(super) point: [f64; 3],
    pub(super) short_mm: f64,
}

impl Spot {
    /// The reading on the ray `o + t d` of a skin standing at radius
    /// `skin` that the band enters at `tin`.
    fn on(o: V3, d: V3, skin: f64, tin: f64) -> Self {
        Spot { point: add_s(o, d, skin), short_mm: skin - tin }
    }

    fn worst(self, b: Spot) -> Spot {
        if b.short_mm > self.short_mm { b } else { self }
    }
}

/// One conviction: whether the part was touched too, the worst cell of
/// the standing material (read on `M`), and the worst cell below the
/// part's own surface (read on `P`).
#[derive(Clone, Copy, Debug)]
pub(super) struct Hit {
    pub(super) part: bool,
    pub(super) spot: Spot,
    pub(super) part_spot: Option<Spot>,
}

impl Hit {
    /// Two convictions of one move as one: the part flag joined, each
    /// material's worst reading kept.
    pub(super) fn join(self, h: Hit) -> Hit {
        Hit {
            part: self.part || h.part,
            spot: self.spot.worst(h.spot),
            part_spot: match (self.part_spot, h.part_spot) {
                (Some(a), Some(b)) => Some(a.worst(b)),
                (a, b) => a.or(b),
            },
        }
    }

    /// The spot the finding names: the part's where the part was
    /// touched, else the standing material's.
    pub(super) fn named(&self) -> Spot {
        if self.part { self.part_spot.unwrap_or(self.spot) } else { self.spot }
    }
}

/// The developed field: rows of stations, columns of azimuth.
pub(super) struct Field {
    o: V3,
    u: V3,
    e1: V3,
    e2: V3,
    v0: f64,
    dv: f64,
    nv: usize,
    dth: f64,
    nth: usize,
    cs: Vec<(f64, f64)>,
    m: Vec<f64>,
    p: Vec<f64>,
    top: f64,
}

impl Field {
    pub(super) fn build(ax: &RotaryAxis, stock: Option<&[Triangle]>, part: &[Triangle], cell: f64) -> Option<Self> {
        let u = unit(ax.dir)?;
        let o = p3(ax.origin);
        if !o.iter().all(|x| x.is_finite()) || !(cell.is_finite() && cell > 0.0) {
            return None;
        }
        let any = if u[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let e1 = unit(cross(u, any))?;
        let e2 = cross(u, e1);
        let all = stock.unwrap_or(&[]).iter().chain(part.iter());
        let (mut vlo, mut vhi, mut rmax) = (f64::INFINITY, f64::NEG_INFINITY, 0.0f64);
        for t in all {
            for q in [t.a, t.b, t.c] {
                let d = sub(p3(q), o);
                if !d.iter().all(|x| x.is_finite()) {
                    return None;
                }
                let v = dot(d, u);
                vlo = vlo.min(v);
                vhi = vhi.max(v);
                rmax = rmax.max(dot(add_s(d, u, -v), add_s(d, u, -v)).sqrt());
            }
        }
        let mut f = Field { o, u, e1, e2, v0: 0.0, dv: 1.0, nv: 0, dth: 1.0, nth: 0, cs: Vec::new(), m: Vec::new(), p: Vec::new(), top: 0.0 };
        if vhi < vlo || rmax <= 0.0 {
            return Some(f); // no material: nothing to meet
        }
        let mut cell = cell;
        let (nth, nv) = loop {
            let nth = ((std::f64::consts::TAU * rmax / cell).ceil() as usize).clamp(16, 8192);
            let nv = (((vhi - vlo) / cell).ceil() as usize).clamp(1, 8192);
            if nth.saturating_mul(nv) <= MAX_CELLS {
                break (nth, nv);
            }
            cell *= 1.5;
        };
        f.v0 = vlo;
        f.dv = (vhi - vlo) / nv as f64;
        f.nv = nv;
        f.nth = nth;
        f.dth = std::f64::consts::TAU / nth as f64;
        f.cs = (0..nth).map(|j| ((j as f64 + 0.5) * f.dth).sin_cos()).collect();
        let stock_m = stock.map(|s| f.cast(s));
        f.p = f.cast(part);
        f.m = match stock_m {
            Some(s) => s.iter().zip(&f.p).map(|(a, b)| a.max(*b)).collect(),
            None => f.p.clone(),
        };
        f.top = f.m.iter().copied().fold(0.0, f64::max);
        Some(f)
    }

    fn ray(&self, iv: usize, j: usize) -> (V3, V3) {
        let v = self.v0 + (iv as f64 + 0.5) * self.dv;
        let (s, c) = self.cs[j];
        let d = [self.e1[0] * c + self.e2[0] * s, self.e1[1] * c + self.e2[1] * s, self.e1[2] * c + self.e2[2] * s];
        (add_s(self.o, self.u, v), d)
    }

    /// The outermost radius each cell's ray meets the mesh at, 0 where
    /// it meets nothing. Facets bucket by station row.
    fn cast(&self, tris: &[Triangle]) -> Vec<f64> {
        let mut rows: Vec<Vec<usize>> = vec![Vec::new(); self.nv];
        for (k, t) in tris.iter().enumerate() {
            let vs = [t.a, t.b, t.c].map(|q| dot(sub(p3(q), self.o), self.u));
            let (lo, hi) = (vs[0].min(vs[1]).min(vs[2]), vs[0].max(vs[1]).max(vs[2]));
            let (a, b) = (self.row(lo), self.row(hi));
            for row in rows.iter_mut().take(b + 1).skip(a) {
                row.push(k);
            }
        }
        let mut out = vec![0.0; self.nv * self.nth];
        for (iv, row) in rows.iter().enumerate() {
            for j in 0..self.nth {
                let (o, d) = self.ray(iv, j);
                let mut best = 0.0f64;
                for &k in row {
                    if let Some(t) = ray_tri(o, d, &tris[k]) {
                        best = best.max(t);
                    }
                }
                out[iv * self.nth + j] = best;
            }
        }
        out
    }

    fn row(&self, v: f64) -> usize {
        let r = ((v - self.v0) / self.dv).floor();
        if r.is_finite() { r.clamp(0.0, (self.nv.max(1) - 1) as f64) as usize } else { 0 }
    }

    /// The cells whose rays may meet `s`, or none when its nearest
    /// point stands outside every standing radius.
    fn cells(&self, s: &Shape, mut each: impl FnMut(usize, usize)) {
        if self.nv == 0 || self.nth == 0 {
            return;
        }
        let (a, b, r) = s.ends();
        let (wa, wb) = (sub(a, self.o), sub(b, self.o));
        let (va, vb) = (dot(wa, self.u), dot(wb, self.u));
        let (pa, pb) = (add_s(wa, self.u, -va), add_s(wb, self.u, -vb));
        let dp = sub(pb, pa);
        let tt = if dot(dp, dp) > 1e-18 { (-dot(pa, dp) / dot(dp, dp)).clamp(0.0, 1.0) } else { 0.0 };
        let near = add_s(pa, dp, tt);
        let rho_min = dot(near, near).sqrt();
        if !rho_min.is_finite() || rho_min - r > self.top {
            return;
        }
        let vlo = va.min(vb) - r;
        let vhi = va.max(vb) + r;
        if vhi < self.v0 || vlo > self.v0 + self.dv * self.nv as f64 {
            return;
        }
        let (i0, i1) = (self.row(vlo), self.row(vhi));
        let full = rho_min <= r * 1.000_001 + 1e-9;
        let cols: Vec<usize> = if full {
            (0..self.nth).collect()
        } else {
            let ang = |p: V3| dot(p, self.e2).atan2(dot(p, self.e1));
            let (t0, t1) = (ang(pa), ang(pb));
            let mut d = t1 - t0;
            while d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            }
            while d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            let half = (r / rho_min).clamp(0.0, 1.0).asin() + self.dth;
            let (lo, hi) = (t0.min(t0 + d) - half, t0.max(t0 + d) + half);
            if hi - lo >= std::f64::consts::TAU {
                (0..self.nth).collect()
            } else {
                let j0 = (lo / self.dth).floor() as i64;
                let j1 = (hi / self.dth).ceil() as i64;
                let n = self.nth as i64;
                (j0..=j1).map(|j| j.rem_euclid(n) as usize).collect()
            }
        };
        for iv in i0..=i1 {
            for &j in &cols {
                each(iv, j);
            }
        }
    }

    /// The flute's pieces (ball, flute cylinder) are one solid: per ray
    /// their intervals are merged before the carve rule reads them, so
    /// the ball's reach below the cylinder is never lost.
    pub(super) fn carve(&mut self, atoms: &[Atom], tip: Point3, a: V3, fl: f64, pilot: f64) {
        let mut per: std::collections::HashMap<usize, Vec<(f64, f64)>> = std::collections::HashMap::new();
        for (s, flute, carve) in shapes(atoms, tip, a, fl, pilot) {
            if !(flute && carve) {
                continue;
            }
            self.cells(&s, |iv, j| {
                let (o, d) = self.ray(iv, j);
                if let Some(iv_) = s.interval(o, d) {
                    per.entry(iv * self.nth + j).or_default().push(iv_);
                }
            });
        }
        for (k, mut ivs) in per {
            ivs.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut runs: Vec<(f64, f64)> = Vec::with_capacity(ivs.len());
            for (lo, hi) in ivs {
                match runs.last_mut() {
                    Some(l) if lo <= l.1 + 1e-9 => l.1 = l.1.max(hi),
                    _ => runs.push((lo, hi)),
                }
            }
            let m = self.m[k];
            if let Some(&(tin, _)) = runs.iter().find(|(lo, hi)| *lo < m && *hi >= m - 1e-9) {
                self.m[k] = m.min(tin.max(self.p[k]));
            }
        }
    }

    /// Whether the assembly above `from_z` (the bands for a cut, the
    /// whole tool for a rapid) enters standing material: the conviction
    /// and, with it (#6716), the worst cell's name - the point on the
    /// standing surface and the depth the band's leading edge stands
    /// inside it, and, where the part was touched, the same read on the
    /// part's own surface `P`. The part-hit stop can cut a worse cell
    /// off; the stock readings are exact.
    pub(super) fn check(&self, atoms: &[Atom], tip: Point3, a: V3, from_z: f64, pilot: f64, allow: f64) -> Option<Hit> {
        let mut part = false;
        let mut convicted = false;
        let mut worst: Option<Spot> = None;
        let mut worst_part: Option<Spot> = None;
        for (s, flute, _) in shapes(atoms, tip, a, from_z.max(1e-12), pilot) {
            if from_z > 0.0 && flute {
                continue; // a cut's flute is the cut itself
            }
            self.cells(&s, |iv, j| {
                if part {
                    return;
                }
                let k = iv * self.nth + j;
                let (o, d) = self.ray(iv, j);
                if let Some((tin, _)) = s.interval(o, d)
                    && tin < self.m[k] - allow
                {
                    convicted = true;
                    // Each material is named by its own skin and its own
                    // depth: the stock's spot on `M`, the part's on `P`.
                    let spot = Spot::on(o, d, self.m[k], tin);
                    if worst.is_none_or(|c| spot.short_mm > c.short_mm) {
                        worst = Some(spot);
                    }
                    if tin < self.p[k] - allow {
                        part = true;
                        let on_part = Spot::on(o, d, self.p[k], tin);
                        if worst_part.is_none_or(|c| on_part.short_mm > c.short_mm) {
                            worst_part = Some(on_part);
                        }
                    }
                }
            });
            if part {
                break;
            }
        }
        match (convicted, worst) {
            (true, Some(spot)) => Some(Hit { part, spot, part_spot: worst_part }),
            _ => None,
        }
    }
}
