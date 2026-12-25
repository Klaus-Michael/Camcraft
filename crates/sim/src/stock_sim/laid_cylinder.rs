//! Provenance: analytic circle sections, z = centre +/- sqrt(r*r - offset*offset) (#2758).

use crate::geometry::Point3;
use super::{dexel::Dexel, kernel::StockError};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LaidCylinder {
    pub origin: Point3,
    radius: f64,
    length: f64,
    along_x: bool,
}

impl LaidCylinder {
    fn section(&self, q: crate::geo2d::Point2) -> Option<(f64, f64)> {
        let (long, cross) = if self.along_x {
            (q.x - self.origin.x, q.y - self.origin.y)
        } else {
            (q.y - self.origin.y, q.x - self.origin.x)
        };
        if !(0.0..=self.length).contains(&long) || cross.abs() >= self.radius {
            return None;
        }
        // The ratio avoids squaring dimensions that could overflow.
        let ratio = cross / self.radius;
        let half = self.radius * (1.0 - ratio * ratio).max(0.0).sqrt();
        Some((self.origin.z - half, self.origin.z + half))
    }

    /// The exact Z span a reader's vertical ray at `(x, y)` cuts from the
    /// bar through a carried frame (#8363): the same analytic circle
    /// section as `section`, solved along the ray and clamped to the
    /// bar's length. The span endpoints are world Z values, as
    /// [`super::carry_exact::box_span`] answers them.
    pub(super) fn ray_span(&self, frame: super::carry_exact::Frame, x: f64, y: f64) -> Option<(f64, f64)> {
        let (a, d) = frame.ray(x, y);
        // The ray in stock coordinates: p(t) = a + t*d. `d` is a signed
        // unit permutation, so `t` is the world Z exactly.
        let (o, p) = ([self.origin.x, self.origin.y, self.origin.z], [a.x, a.y, a.z]);
        // The axis coordinate and the two across it; Z is always across
        // (the section is vertical).
        let (ax, c1, c2) = if self.along_x { (0, 1, 2) } else { (1, 0, 2) };
        let e = |i: usize| (p[i] - o[i], d[i]);
        let (e1, d1) = e(c1);
        let (e2, d2) = e(c2);
        // (e1 + t*d1)^2 + (e2 + t*d2)^2 <= r^2. With `d` a signed
        // permutation, `aq` is exactly 0 or 1 - no degenerate quadratic.
        let (aq, bq, cq) = (
            d1 * d1 + d2 * d2,
            2.0 * (e1 * d1 + e2 * d2),
            e1 * e1 + e2 * e2 - self.radius * self.radius,
        );
        let (mut t_lo, mut t_hi) = if aq == 0.0 {
            // The ray runs parallel to the axis: inside the tube or missed.
            if cq > 0.0 {
                return None;
            }
            (f64::NEG_INFINITY, f64::INFINITY)
        } else {
            let disc = bq * bq - 4.0 * aq * cq;
            if disc.is_nan() || disc < 0.0 {
                return None; // a miss, or non-finite coordinates
            }
            let root = disc.sqrt();
            let (u, v) = ((-bq - root) / (2.0 * aq), (-bq + root) / (2.0 * aq));
            (u.min(v), u.max(v))
        };
        // The bar's length along its axis.
        let (ea, da) = e(ax);
        if da == 0.0 {
            if !(0.0..=self.length).contains(&ea) {
                return None;
            }
        } else {
            let (u, v) = ((-ea) / da, (self.length - ea) / da);
            t_lo = t_lo.max(u.min(v));
            t_hi = t_hi.min(u.max(v));
        }
        (t_lo <= t_hi).then_some((t_lo, t_hi))
    }

    /// Does an axis-aligned box in stock coordinates miss the bar whole
    /// (#8363)? The region classifier's `Empty` test: the length slab
    /// and the circle section each answer exactly, and a box that misses
    /// the solid misses every eroded stock point of it.
    pub(super) fn misses(&self, lo: [f64; 3], hi: [f64; 3]) -> bool {
        let (ax, c1, c2) = if self.along_x { (0, 1, 2) } else { (1, 0, 2) };
        let o = [self.origin.x, self.origin.y, self.origin.z];
        let gap = |l: f64, h: f64, s0: f64, s1: f64| if h < s0 { s0 - h } else if l > s1 { l - s1 } else { 0.0 };
        if gap(lo[ax], hi[ax], o[ax], o[ax] + self.length) > 0.0 {
            return true;
        }
        let near = |l: f64, h: f64, v: f64| gap(l, h, v, v);
        let (n1, n2) = (near(lo[c1], hi[c1], o[c1]), near(lo[c2], hi[c2], o[c2]));
        n1 * n1 + n2 * n2 >= self.radius * self.radius
    }

    /// Is the box's footprint wholly within the round side and its
    /// length wholly within the slab (#8363)? The region classifier's
    /// `Full` test: every vertical line through the box then meets the
    /// bar in a chord, so [`Self::span_envelope`] answers the exact union
    /// of those chords and the scan does not split there. A box whose
    /// footprint reaches the circle or a slab end straddles: its leaves
    /// read the chord exactly.
    pub(super) fn footprint_inside(&self, lo: [f64; 3], hi: [f64; 3]) -> bool {
        let (ax, c1) = if self.along_x { (0, 1) } else { (1, 0) };
        let o = [self.origin.x, self.origin.y, self.origin.z];
        if lo[ax] < o[ax] || hi[ax] > o[ax] + self.length {
            return false;
        }
        let far = (lo[c1] - o[c1]).abs().max((hi[c1] - o[c1]).abs());
        far < self.radius
    }

    /// The exact world-Z envelope of the chords a footprint wholly
    /// inside the round side meets (#8363): the section is widest at the
    /// across-coordinate nearest the axis, so the widest chord over the
    /// footprint's across-range bounds every chord in it, and every
    /// chord in it lies inside that bound. The endpoints are world Z
    /// values, as [`super::carry_exact::box_span`] answers them.
    ///
    /// A frame keeps the stock Z axis along the world Z axis when its q
    /// row 2 is `(0, 0, s)` - every lattice frame is one. A frame that
    /// tilts the section out of that row returns `None`: the caller then
    /// straddles the region and its leaves read the chord exactly.
    pub(super) fn span_envelope(
        &self,
        frame: super::carry_exact::Frame,
        lo: [f64; 3],
        hi: [f64; 3],
    ) -> Option<(f64, f64)> {
        if frame.q[2][0] != 0.0 || frame.q[2][1] != 0.0 {
            return None;
        }
        let c1 = if self.along_x { 1 } else { 0 };
        let o = [self.origin.x, self.origin.y, self.origin.z];
        let (l, h) = (lo[c1], hi[c1]);
        let nearest = if o[c1] < l { l } else if o[c1] > h { h } else { o[c1] };
        // `footprint_inside` kept every across-coordinate within the
        // radius, so the radicand is positive; the max guards a NaN-free
        // zero at the tangent.
        let d = (nearest - o[c1]).abs().min(self.radius);
        let half = (self.radius * self.radius - d * d).max(0.0).sqrt();
        let s = frame.q[2][2];
        let (w0, w1) = (s * (o[2] - half) + frame.t.z, s * (o[2] + half) + frame.t.z);
        Some((w0.min(w1), w0.max(w1)))
    }
}

impl Dexel {
    /// A horizontal cylinder, starting at zero along +X or +Y. Its axis
    /// stands at Z=0. Translate the grid to place the stock in world.
    ///
    /// # Errors
    /// Invalid dimensions, cell size or a grid beyond the cell limit.
    pub fn laid_cylinder(diameter: f64, height: f64, along_x: bool, cell: f64) -> Result<Self, StockError> {
        if !(diameter.is_finite() && height.is_finite() && diameter > 0.0 && height > 0.0) {
            return Err(StockError::Invalid("laid cylinder stock needs finite positive diameter, height".into()));
        }
        let r = diameter * 0.5;
        let (x0, y0, x1, y1) = if along_x { (0.0, -r, height, r) } else { (-r, 0.0, r, height) };
        let mut dex = Self::block(x0, y0, x1, y1, r, cell)?;
        let cylinder = LaidCylinder { origin: Point3::ZERO, radius: r, length: height, along_x };
        // The per-column writes below build the stock, they are not grid
        // edits: the block's provenance is kept and given the analytic
        // section, as `air_outside_circle` keeps the round's (#8363). Its
        // floor is the bar's own bounding bottom - finite, so the exact
        // read has bounds (#8305's law for a standing bar).
        let kept = dex
            .history
            .as_deref()
            .filter(|h| !h.active && h.cuts.is_empty() && h.clips.is_empty())
            .cloned()
            .map(|mut h| {
                h.laid = Some(cylinder.clone());
                h.lo.z = -r;
                std::sync::Arc::new(h)
            });
        for iy in 0..dex.ny {
            for ix in 0..dex.nx {
                let top = cylinder.section(dex.center(ix, iy)).map_or(f64::NEG_INFINITY, |(_, hi)| hi);
                dex.set(ix + iy * dex.nx, top);
            }
        }
        dex.history = kept;
        dex.laid = Some(cylinder);
        Ok(dex)
    }

    /// The initial rounded underside, when this grid models a laid
    /// cylinder. `Some(+inf)` denotes a column outside the initial stock.
    #[must_use]
    pub(super) fn stock_floor_at(&self, k: usize) -> Option<f64> {
        self.laid.as_ref().map(|c| c.section(self.center(k % self.nx, k / self.nx))
            .map_or(f64::INFINITY, |(lo, _)| lo))
    }

    /// A record-free read of the material top in a disk for a laid bar
    /// (#8703). A same-setup prior drops its cut records (#8212), but the
    /// tiles still carry the result of each cut, so the column tops answer
    /// the read. A column whose top is not above the bar's own analytic
    /// underside (`stock_floor_at`) is air: the bar does not reach below its
    /// floor, so a through hole leaves no material and a phantom cone top
    /// below the underside is not stock. This is what lets the prior still
    /// see an open hole as open without the records. The read belongs to that
    /// record-free state alone: a grid that still holds its records keeps the
    /// exact read, and over the exact read's budget the caller falls back to
    /// the conservative column tops - the floor rule never reads a recorded
    /// grid, whose tiles are the lying bar of #8703 and not proven air. A
    /// height that is not a number is unreadable, not air: the read refuses
    /// on it, as the column-top law does. Returns `None` when this grid is
    /// not a laid cylinder or the disk input is not valid, so the caller
    /// falls back to the conservative column tops.
    pub(crate) fn record_free_top_in_disk(
        &self,
        q: crate::geo2d::Point2,
        r: f64,
    ) -> Option<Option<f64>> {
        self.laid.as_ref()?;
        // The floor rule reads a prior whose records are gone (#8212): the
        // tiles are its only honest read. A grid that still holds its
        // records keeps the exact read; over the exact read's budget the
        // caller falls back to the conservative column tops, not here.
        if self.history.as_deref().is_some_and(|h| h.record) {
            return None;
        }
        if !(r.is_finite()
            && r >= 0.0
            && self.cell.is_finite()
            && self.cell > 0.0
            && q.x.is_finite()
            && q.y.is_finite())
        {
            return None;
        }
        // A column at or below its analytic floor is air; otherwise its tile
        // top. A height that is not a number refuses the read: `max` would
        // silently drop a NaN column and answer a lower stock top.
        let col_top = |k: usize| -> Option<f64> {
            let t = self.top_at(k);
            if t.is_nan() {
                return None;
            }
            Some(match self.stock_floor_at(k) {
                Some(floor) if t <= floor => f64::NEG_INFINITY,
                _ => t,
            })
        };
        let rr = r + self.cell * 0.5;
        let mut top: Option<f64> = None;
        if let Some(k) = self.col(q) {
            top = Some(col_top(k)?);
        }
        let lo_i = |v: f64, o: f64| ((v - rr - o) / self.cell).floor().max(0.0);
        let hi_i = |v: f64, o: f64, n: usize| ((v + rr - o) / self.cell).ceil().min(n as f64);
        let (ix0, ix1) = (lo_i(q.x, self.x0), hi_i(q.x, self.x0, self.nx));
        let (iy0, iy1) = (lo_i(q.y, self.y0), hi_i(q.y, self.y0, self.ny));
        let r2 = r * r;
        let mut iy = iy0;
        while iy < iy1 {
            let mut ix = ix0;
            while ix < ix1 {
                let c = self.center(ix as usize, iy as usize);
                let (ex, ey) = (c.x - q.x, c.y - q.y);
                if ex * ex + ey * ey <= r2 {
                    let z = col_top(ix as usize + (iy as usize) * self.nx)?;
                    top = Some(top.map_or(z, |t| t.max(z)));
                }
                ix += 1.0;
            }
            iy += 1.0;
        }
        Some(top)
    }

    pub(super) fn removed_depth(&self, k: usize) -> f64 {
        let sim = self.top_at(k);
        match &self.laid {
            Some(c) => c.section(self.center(k % self.nx, k / self.nx))
                .map_or(0.0, |(lo, hi)| (hi - sim.max(lo)).max(0.0)),
            None => (self.stock_z - sim).max(0.0),
        }
    }
}
