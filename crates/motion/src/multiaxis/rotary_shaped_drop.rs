//! The drop of a flat end mill or a bull nose along its own axis
//! (#7523): how far a cutter whose tip stands at a point must move out
//! along its axis before no part of it is inside the mesh. It is the
//! rotary twin of the 3-axis drop cutter, for the radial pose of the
//! rotary kinds: the tool axis lies at right angles to the rotary axis.
//!
//! ## The law
//!
//! In the tool's frame (tip at the origin, axis `z`), the cutter is a
//! body of revolution: at lateral distance `q <= R` its bottom stands
//! at `beta(q)` - 0 on the flat (`q <= R - c`), and
//! `c - sqrt(c^2 - (q - R + c)^2)` on the corner of radius `c` - and
//! everything above the bottom is cutter (the flute, then a shank no
//! wider than `R`). A shank wider than the cutter is a second body: a
//! flat of its radius whose bottom stands at the flute length.
//!
//! A mesh point `P` is inside the cutter moved out by `t` exactly when
//! `q(P) <= R` and `z(P) >= t + beta(q(P))`. So the smallest `t` that
//! clears every point is the largest `f(P) = z(P) - beta(q(P))` over
//! the mesh inside the cylinder `q <= R`. On one triangle `z` is linear
//! and `beta(q)` is convex (`q` is a norm, `beta` convex and rising),
//! so `f` is CONCAVE on the convex set triangle-inside-the-cylinder.
//! Its largest value is then one of:
//!
//! - a corner of the triangle inside the cylinder;
//! - the largest value along an edge inside the cylinder: `f` is
//!   concave along the edge, so cuts between two tangents close on it (on
//!   a flat body `f` is linear there and the clipped ends suffice);
//! - inside the face, the point where the gradient of the plane meets
//!   the gradient of `beta`: `p = q* g/|g|`, `q* = R - c + c|g|/sqrt(1+|g|^2)`
//!   (the corner's tangent point; on a flat body `q* = R`, the rim);
//! - on the cylinder wall `q = R` inside the face, the plane's highest
//!   point `R g/|g|` (the rest of that arc ends on edges, read above).
//!
//! A face standing along `z` has its largest value on its edges. The
//! cutter is read a tenth of a micron narrower than it is ([`GRAZE`]).
//!
//! Provenance: the drop-cutter construction of public CAM literature
//! (a toroidal or flat cutter against a vertex, an edge and a face),
//! with the concavity argument of convex analysis; written from
//! geometry and our own design notes. No vendor code, output or text.

use super::rotary_shaped_body::{body_top, Body};
use super::rotary_shaped_cull::{Bound, Frame};
use super::rotary_shaped_grid::Grid;
use super::rotary_shaped_sweep::swept_over;
use super::axis::Axis;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;
use crate::tools::{Tool, ToolKind};

/// A pose further than this from square to the rotary axis is not the
/// radial pose the law is built for.
const SQUARE: f64 = 1e-6;
/// The cutter is read this much narrower, mm (a tenth of a micron): a
/// face whose rim only GRAZES an end face - the ball's pass riding down
/// that face stands up to ten nanometres inside the tangent station - is
/// not read as resting on it. The program's stations lie on a grid of six
/// decimals, so the half step at the end keeps every one of them off the
/// boundary itself, where rounding alone would pick the seat. Added to
/// the depth a proof allows, still far inside the verify allowance.
const GRAZE: f64 = 1.005e-4;

/// The cutter a flat or bull-nose drop reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapedCutter {
    /// The cutter radius, mm.
    pub radius: f64,
    /// The corner radius, mm: 0 for a flat end mill, under `radius` for a bull nose.
    pub corner: f64,
    /// The shank radius, mm, read only where it is wider than the cutter.
    pub shank_radius: f64,
    /// The flute length, mm: where a wider shank begins over the tip.
    pub flute_len: f64,
}

impl ShapedCutter {
    /// The cutter of `tool`, a flat end mill or a bull nose; any other
    /// kind, or a shape that is no such cutter, is refused in the words
    /// of `kind`.
    pub fn of(kind: &str, tool: &Tool) -> Result<Self, GenError> {
        let cut = ShapedCutter {
            radius: tool.diameter * 0.5,
            corner: tool.corner_r,
            shank_radius: tool.shank_d * 0.5,
            flute_len: tool.flute_len,
        };
        let shaped = matches!(tool.kind, ToolKind::EndMill | ToolKind::BullNose);
        let sane = cut.radius.is_finite() && cut.radius > 0.0 && cut.corner.is_finite() && cut.corner >= 0.0 && cut.corner < cut.radius;
        let shank = cut.shank_radius.is_finite() && cut.flute_len.is_finite() && cut.flute_len > 0.0;
        if !(shaped && sane && shank) {
            return Err(GenError::Invalid(format!(
                "{kind}: the flat or bull-nose contact law needs a cutter of positive radius with a corner \
                 radius of 0 or more and under the radius, and a finite shank (diameter {}, corner {}, a {})",
                tool.diameter, tool.corner_r, tool.kind
            )));
        }
        Ok(cut)
    }

    /// The tool's name in a refusal: a flat end mill or a bull nose.
    #[must_use]
    pub fn name(&self) -> &'static str {
        if self.corner > 0.0 {
            "a bull-nose tool"
        } else {
            "a flat end mill"
        }
    }
}

/// The drop over one mesh about one rotary axis, for one cutter.
pub struct ShapedDrop {
    tris: Vec<[Point3; 3]>,
    /// Each facet's bounds for the cheap cull.
    bounds: Vec<Bound>,
    frame: Frame,
    /// The mesh's first and last station along the axis.
    ends: (f64, f64),
    bodies: Vec<Body>,
    reach: f64,
    grid: Grid,
}

impl ShapedDrop {
    /// Prepares the drop. Refuses by name an empty mesh, a corner that
    /// is not finite and an axis that is no direction.
    pub fn new(facets: &[Triangle], ax: &Axis, cut: &ShapedCutter) -> Result<Self, GenError> {
        let l = ax.dir.dot(ax.dir).sqrt();
        if !(l.is_finite() && l > 1e-9 && ax.origin.is_finite()) {
            return Err(GenError::Invalid("the flat-tool drop's rotation axis is not a finite direction".into()));
        }
        if facets.is_empty() {
            return Err(GenError::Invalid("the flat-tool drop has no facets to rest the cutter on".into()));
        }
        let dir = Point3::new(ax.dir.x / l, ax.dir.y / l, ax.dir.z / l);
        let mut bodies = vec![Body { rho: cut.radius - GRAZE, flat: (cut.radius - cut.corner - GRAZE).max(0.0), corner: cut.corner, b0: 0.0 }];
        if cut.shank_radius > cut.radius {
            bodies.push(Body { rho: cut.shank_radius - GRAZE, flat: cut.shank_radius - GRAZE, corner: 0.0, b0: cut.flute_len });
        }
        let reach = bodies.iter().map(|b| b.rho).fold(0.0, f64::max);
        let mut tris = Vec::with_capacity(facets.len());
        let mut stations = Vec::with_capacity(facets.len());
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for (i, t) in facets.iter().enumerate() {
            if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
                return Err(GenError::Invalid(format!("facet {i} of the flat-tool drop's mesh has a corner that is not finite")));
            }
            let s = [t.a, t.b, t.c].map(|q| (q - ax.origin).dot(dir));
            let own = (s[0].min(s[1]).min(s[2]), s[0].max(s[1]).max(s[2]));
            (lo, hi) = (lo.min(own.0), hi.max(own.1));
            stations.push(own);
            tris.push([t.a, t.b, t.c]);
        }
        let frame = Frame::new(ax.origin, dir);
        let bounds: Vec<Bound> = tris.iter().map(|v| frame.bound(v)).collect();
        let grid = Grid::new(&stations, &bounds, 0.5 * reach);
        Ok(Self { tris, bounds, frame, ends: (lo, hi), bodies, reach, grid })
    }

    /// Is the cutter at `tip` (axis `a`) grown by `m` - its radius and
    /// corner `m` larger, its bottom `m` lower (the set of points within
    /// `m` of it) - clear of the mesh? A NEGATIVE `m` erodes it instead
    /// (radius and corner `|m|` smaller, the bottom `|m|` higher): a
    /// mesh point inside the real cutter but outside the eroded one is
    /// within `|m|` of the cutter's skin, so the cutter is then inside
    /// the part by at most `|m|`. Grown and clear, the real cutter stays
    /// clear over any motion that moves none of its points more than `m`.
    pub fn clear_by(&self, tip: Point3, a: Point3, m: f64) -> Result<bool, GenError> {
        let (bodies, n) = self.offset(m)?;
        Ok(self.scan(tip, a, &bodies[..n], (self.reach + m.max(0.0), m.max(0.0)), (Some(1e-9), true))?.is_none_or(|l| l <= 1e-9))
    }

    /// The bodies grown by `m` (eroded by a negative one), and how many.
    fn offset(&self, m: f64) -> Result<([Body; 2], usize), GenError> {
        if !(m.is_finite() && m <= 0.55 * self.reach) || self.bodies.iter().any(|b| b.rho + m <= 0.0) {
            return Err(GenError::Invalid(format!("the flat-tool drop cannot offset its cutter by {m} mm")));
        }
        let mut bodies = [self.bodies[0]; 2];
        for (to, b) in bodies.iter_mut().zip(&self.bodies) {
            let corner = (b.corner + m).max(0.0);
            *to = Body { rho: b.rho + m, flat: b.rho + m - corner, corner, b0: b.b0 - m };
        }
        Ok((bodies, self.bodies.len()))
    }

    /// The lift of the cutter whose tip stands at `tip` with its axis
    /// along the unit `a` (square to the rotary axis): the smallest `t`
    /// for which the cutter at `tip + t·a` holds no mesh point inside.
    /// Negative is air under the tip; None is nothing under the cutter
    /// at all. A pose that is not square to the rotary axis, or a
    /// point that is not finite, is refused.
    pub fn lift(&self, tip: Point3, a: Point3) -> Result<Option<f64>, GenError> {
        // Air under the tip counts too: no azimuth is culled.
        self.scan(tip, a, &self.bodies, (self.reach, f64::INFINITY), (None, false))
    }

    /// The lift (as [`ShapedDrop::lift`]) where it is over `floor`, None
    /// where it is not or nothing is under the cutter: the seat, which
    /// reads no deeper air than that.
    pub fn lift_over(&self, tip: Point3, a: Point3, floor: f64) -> Result<Option<f64>, GenError> {
        let best = self.scan(tip, a, &self.bodies, (self.reach, (-floor).max(0.0)), (Some(floor), false))?;
        Ok(best.filter(|l| *l > floor))
    }

    /// Do both tips stand so far past the same end of the mesh that a
    /// cutter square to the axis cannot reach a station of it? Then any
    /// straight move between them is clear, however the pose turns.
    pub fn past_an_end(&self, ta: Point3, tb: Point3) -> bool {
        let s = |t: Point3| (t - self.frame.origin).dot(self.frame.dir);
        let (sa, sb) = (s(ta), s(tb));
        sa.max(sb) + self.reach < self.ends.0 || sa.min(sb) - self.reach > self.ends.1
    }

    /// Refuses a pose that is not a unit square to the rotary axis, or a
    /// point that is not finite.
    fn square(&self, tip: Point3, a: Point3) -> Result<(), GenError> {
        let al = a.dot(a).sqrt();
        if !(tip.is_finite() && a.is_finite() && (al - 1.0).abs() <= SQUARE && a.dot(self.frame.dir).abs() <= SQUARE) {
            return Err(GenError::Invalid(format!(
                "the flat-tool drop reads a radial pose only: ({:.6}, {:.6}, {:.6}) at ({:.3}, {:.3}, {:.3}) is not one",
                a.x, a.y, a.z, tip.x, tip.y, tip.z
            )));
        }
        Ok(())
    }

    /// Does the cutter standing along `a` hold no mesh point deeper than
    /// `allow` under its skin while its tip slides straight from `ta` to
    /// `tb` without turning? The swept law of
    /// [`super::rotary_shaped_sweep`] on the cutter eroded by `allow`
    /// ([`ShapedDrop::clear_by`]): along the pose or across it.
    pub fn swept_clear(&self, ta: Point3, tb: Point3, a: Point3, allow: f64) -> Result<bool, GenError> {
        self.square(ta, a)?;
        self.square(tb, a)?;
        let (bodies, n) = self.offset(-allow)?;
        let (origin, dir) = (self.frame.origin, self.frame.dir);
        let e2 = a.cross(dir);
        let frame = |d: Point3| Point3::new(d.dot(dir), d.dot(e2), d.dot(a));
        let d = frame(tb - ta);
        let (sa, sb) = ((ta - origin).dot(dir), (tb - origin).dot(dir));
        let window = self.frame.window_over(ta, tb, a, self.reach, 0.0);
        let low = bodies[..n].iter().map(|b| b.b0).fold(f64::INFINITY, f64::min);
        let mut clear = true;
        self.grid.near((sa.min(sb) - self.reach, sa.max(sb) + self.reach), window, |i| {
            let bound = &self.bounds[i];
            if bound.top(ta, a).max(bound.top(tb, a)) <= low || !bound.meets_slide(ta, tb, a, self.reach, window) {
                return false;
            }
            let v = self.tris[i].map(|p| frame(p - ta));
            clear = !bodies[..n].iter().any(|b| swept_over(&v, d, b, 1e-9));
            !clear
        });
        Ok(clear)
    }

    /// The largest `z - beta(q)` of `bodies` over the mesh; with a
    /// `floor`, the scan starts there, and with `stop` it stops at the
    /// first value over it (a clearance question, not a measure).
    /// `reach` is the widest body's radius and how far its bottom stands
    /// below the tip.
    fn scan(&self, tip: Point3, a: Point3, bodies: &[Body], (reach, down): (f64, f64), (floor, stop): (Option<f64>, bool)) -> Result<Option<f64>, GenError> {
        let (origin, dir) = (self.frame.origin, self.frame.dir);
        self.square(tip, a)?;
        let s = (tip - origin).dot(dir);
        let e2 = a.cross(dir);
        let local = |p: Point3| {
            let d = p - tip;
            Point3::new(d.dot(dir), d.dot(e2), d.dot(a))
        };
        let window = self.frame.window(tip, a, reach, down);
        let mut best: Option<f64> = floor;
        let low = bodies.iter().map(|b| b.b0).fold(f64::INFINITY, f64::min);
        self.grid.near((s - reach, s + reach), window, |i| {
            let bound = &self.bounds[i];
            if best.is_some_and(|b| bound.top(tip, a) - low <= b) || !bound.meets(tip, a, reach, window) {
                return false;
            }
            let v = self.tris[i].map(local);
            let out = |k: fn(&Point3) -> f64| v.iter().all(|p| k(p) > reach) || v.iter().all(|p| k(p) < -reach);
            if out(|p| p.x) || out(|p| p.y) {
                return false;
            }
            let zmax = v[0].z.max(v[1].z).max(v[2].z);
            for body in bodies {
                if best.is_some_and(|b| zmax - body.b0 <= b) {
                    continue;
                }
                if let Some(f) = body_top(&v, body, best) {
                    best = Some(best.map_or(f, |b| b.max(f)));
                    if stop && floor.is_some_and(|fl| f > fl) {
                        return true;
                    }
                }
            }
            false
        });
        Ok(best)
    }
}

#[cfg(test)]
#[path = "rotary_shaped_drop_tests.rs"]
pub(super) mod tests;
