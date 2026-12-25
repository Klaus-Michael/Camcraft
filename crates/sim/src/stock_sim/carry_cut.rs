//! One retained cut of a carried stock's history (#1805): its swept solid,
//! the columns it can reach and what it leaves of a vertical span.
//! Provenance: interval subtraction and the existing field sweep distance laws.

use std::sync::Arc;

use super::carry_exact::Frame;
use super::carry_history::{RAY_SPENT, Span};
use super::carry_profile::Profile;
use super::carry_spans::minus;
use super::field_sweep::Sweep;
use crate::geometry::Point3;

const RAY_EPS: f64 = 0.0001;

#[derive(Clone)]
pub(super) enum Shape {
    Sweep(Arc<Sweep>),
    Cone(f64),
}

#[derive(Clone)]
pub(super) struct Cut {
    pub(super) frame: Frame,
    pub(super) shape: Shape,
    pub(super) profile: Arc<Profile>,
}

impl std::fmt::Debug for Cut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cut").field("frame", &self.frame).finish_non_exhaustive()
    }
}

/// Padding on a cut's reach, mm: a column on the box's edge is read.
const REACH_PAD: f64 = 1e-6;

impl Cut {
    /// The reach of a cut whose bounds cannot be read: every column.
    pub(super) const OPEN: [f64; 4] = [f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY];

    /// The reader's columns this cut can reach, as `[x0, x1, y0, y1]`,
    /// never smaller than the cut: its move's box (an arc's whole circle
    /// in its plane, the helix's travel along the normal), widened by the
    /// tool's radius and lowered by it (a ball rides its centre path),
    /// open up its own tool axis (the tool reaches past the stock top:
    /// `Profile::floor` takes the whole column above the floor), through
    /// the cut's signed permutation. Unbounded where it cannot be read.
    pub(super) fn reach(&self) -> [f64; 4] {
        let m = &self.profile.motion;
        let (a, b) = (m.from, m.to);
        let mut lo = [a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)];
        let mut hi = [a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)];
        if let Some(arc) = m.arc {
            let (cu, cv) = arc.plane.center_uv(arc.center);
            let ((au, av, aw), (bu, bv, bw)) = (arc.plane.uvw(a), arc.plane.uvw(b));
            let rad = (au - cu).hypot(av - cv).max((bu - cu).hypot(bv - cv));
            let (p, q) = (arc.plane.point(cu - rad, cv - rad, aw.min(bw)), arc.plane.point(cu + rad, cv + rad, aw.max(bw)));
            for (i, (l, h)) in [(p.x, q.x), (p.y, q.y), (p.z, q.z)].into_iter().enumerate() {
                lo[i] = lo[i].min(l);
                hi[i] = hi[i].max(h);
            }
        }
        let r = self.profile.radius.max(0.0) + REACH_PAD;
        let lo = [lo[0] - r, lo[1] - r, lo[2] - r];
        let hi = [hi[0] + r, hi[1] + r, f64::INFINITY];
        let mut out = Self::OPEN;
        for i in 0..2 {
            let row = self.frame.q[i];
            let mut axes = (0..3).filter(|&j| row[j] != 0.0);
            let (Some(j), None) = (axes.next(), axes.next()) else {
                return Self::OPEN;
            };
            let t = if i == 0 { self.frame.t.x } else { self.frame.t.y };
            let (l, h) = if row[j] > 0.0 { (row[j] * lo[j], row[j] * hi[j]) } else { (row[j] * hi[j], row[j] * lo[j]) };
            out[2 * i] = l + t;
            out[2 * i + 1] = h + t;
        }
        if out.iter().any(|v| v.is_nan()) {
            return Self::OPEN;
        }
        out
    }

    fn distance(&self, p: Point3) -> (f64, f64) {
        match &self.shape {
            Shape::Sweep(s) => (s.dist([0.0, 0.0, 1.0], p), s.residual()),
            Shape::Cone(cot) => self.profile.cone_distance(p, *cot),
        }
    }

    /// Only an interval proven wholly inside the swept tool is removed.
    /// Ambiguous surface intervals remain material, including sub-cell skins.
    pub(super) fn keep(&self, x: f64, y: f64, span: Span, budget: &mut usize, out: &mut Vec<Span>) -> Result<(), String> {
        let (p, direction) = self.frame.ray(x, y);
        // Along the cutter's own axis: its floor. A slanted ray (#5435)
        // takes the subdivision below, a level one the flat span.
        if direction[0] == 0.0 && direction[1] == 0.0 {
            let floor = self.profile.floor(p.x, p.y);
            if floor == f64::INFINITY {
                out.push(span);
                return Ok(());
            }
            if !floor.is_finite() {
                return Err("exact side-on carry read a non-finite tool floor".into());
            }
            let z = self.frame.apply(Point3::new(p.x, p.y, floor)).z;
            let kept = if direction[2] > 0.0 { (span.0, span.1.min(z)) } else { (span.0.max(z), span.1) };
            if kept.0 <= kept.1 {
                out.push(kept);
            }
            return Ok(());
        }
        if direction[2] == 0.0 && self.profile.straight_flat() {
            match self.profile.flat_span(p, direction) {
                Some(removed) => out.extend(minus(vec![span], removed)),
                None => out.push(span),
            }
            return Ok(());
        }
        // The section's chord holds along a level ray only: a slanted one
        // leaves the section's band, so it takes the subdivision (#5435).
        if direction[2] == 0.0
            && let Some(kept) = self.level_flat_keep(span, p, direction)
        {
            out.extend(kept);
            return Ok(());
        }
        let mut pending = vec![span];
        while let Some((lo, hi)) = pending.pop() {
            if *budget == 0 {
                return Err(RAY_SPENT.into());
            }
            *budget -= 1;
            let mid = lo + (hi - lo) * 0.5;
            let half = (hi - lo) * 0.5;
            let p = self.frame.back(Point3::new(x, y, mid));
            let (d, residual) = self.distance(p);
            if !d.is_finite() {
                return Err("exact side-on carry read a non-finite tool distance".into());
            }
            let convex = match &self.shape {
                Shape::Sweep(s) => !matches!(s.as_ref(), Sweep::Arc(_) | Sweep::Lathe(_)),
                Shape::Cone(_) => self.profile.motion.arc.is_none(),
            };
            if convex {
                let a = self.distance(self.frame.back(Point3::new(x, y, lo))).0;
                let b = self.distance(self.frame.back(Point3::new(x, y, hi))).0;
                // A convex swept solid contains the whole segment between
                // two proven-inside endpoints, including a stock-edge tie.
                if a <= 0.0 && b <= 0.0 {
                    continue;
                }
            }
            if d + half < -1e-9 {
                continue;
            }
            if d - residual > half || hi - lo <= RAY_EPS || mid == lo || mid == hi {
                out.push((lo, hi));
            } else {
                pending.push((mid, hi));
                pending.push((lo, mid));
            }
        }
        Ok(())
    }
}
