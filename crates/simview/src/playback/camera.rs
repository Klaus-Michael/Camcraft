//! The eye of the 3D playback (#2587): it orbits a point, with Z up.
//! Provenance: textbook spherical coordinates and pinhole projection; the
//! rays are those of `camcraft_sim::stock_sim::preview::PreviewCamera`.

use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::preview::PreviewCamera;

/// The tangent of half the vertical field of view (30 degrees in all).
const TAN_HALF: f64 = 0.267_949;
/// The elevation stops short of straight down, where Z up has no meaning.
const MAX_ELEVATION: f64 = 1.55;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub target: Point3,
    pub distance: f64,
    /// Radians about +Z from +X.
    pub azimuth: f64,
    /// Radians above the XY plane.
    pub elevation: f64,
    /// The radius of the box that the camera was fitted to.
    radius: f64,
}

impl Camera {
    /// Look at the box `lo..hi` from the front and above, all of it in a
    /// frame `aspect` (width over height) wide.
    #[must_use]
    pub fn fit(lo: Point3, hi: Point3, aspect: f64) -> Self {
        let target = Point3::new(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y), 0.5 * (lo.z + hi.z));
        let size = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z];
        let radius = (0.5 * size.iter().map(|s| s * s).sum::<f64>().sqrt()).max(1e-3);
        let aspect = if aspect.is_finite() && aspect > 0.0 { aspect } else { 1.0 };
        let half = (TAN_HALF * aspect.min(1.0)).atan();
        Self { target, distance: 1.05 * radius / half.sin(), azimuth: -2.0, elevation: 0.65, radius }
    }

    /// Turn about the target, in radians.
    pub fn orbit(&mut self, azimuth: f64, elevation: f64) {
        self.azimuth += azimuth;
        self.elevation = (self.elevation + elevation).clamp(-MAX_ELEVATION, MAX_ELEVATION);
    }

    /// Come nearer by `factor` over 1, go away under it.
    pub fn zoom(&mut self, factor: f64) {
        if factor.is_finite() && factor > 0.0 {
            self.distance = (self.distance / factor).clamp(0.05 * self.radius, 20.0 * self.radius);
        }
    }

    /// Move the picture by (`dx`, `dy`) pixels (down is positive) of a
    /// frame `height` pixels high: the point at the target follows.
    pub fn pan(&mut self, dx: f64, dy: f64, height: f64) {
        let Some(eye) = self.preview() else { return };
        if !(height > 0.0 && dx.is_finite() && dy.is_finite()) {
            return;
        }
        let per_pixel = 2.0 * self.distance * TAN_HALF / height;
        let along = |t: f64, right: f64, up: f64| t + per_pixel * (up * dy - right * dx);
        self.target = Point3::new(
            along(self.target.x, eye.right.x, eye.up.x),
            along(self.target.y, eye.right.y, eye.up.y),
            along(self.target.z, eye.right.z, eye.up.z),
        );
    }

    /// The camera of the ray march; `None` for a camera that is not finite.
    #[must_use]
    pub fn preview(&self) -> Option<PreviewCamera> {
        let (sa, ca) = self.azimuth.sin_cos();
        let (se, ce) = self.elevation.sin_cos();
        let t = self.target;
        let eye = Point3::new(t.x + self.distance * ce * ca, t.y + self.distance * ce * sa, t.z + self.distance * se);
        PreviewCamera::look_at(eye, t, Point3::new(0.0, 0.0, 1.0), TAN_HALF).ok()
    }

    /// The pixel of `p` in a `w` x `h` frame (row 0 is the top); `None`
    /// for a point that is not in front of the eye.
    #[must_use]
    pub fn project(&self, p: Point3, w: f64, h: f64) -> Option<(f64, f64)> {
        let eye = self.preview()?;
        let v = p - eye.eye;
        let dot = |a: Point3| a.x * v.x + a.y * v.y + a.z * v.z;
        let depth = dot(eye.fwd);
        if !(depth > 1e-9 && w > 0.0 && h > 0.0) {
            return None;
        }
        let u = dot(eye.right) / (depth * eye.tan_half_fov * (w / h));
        let up = dot(eye.up) / (depth * eye.tan_half_fov);
        Some((0.5 * (u + 1.0) * w, 0.5 * (1.0 - up) * h))
    }

    /// The pixels of the ends of the line `a`-`b`, cut off just in front of
    /// the eye; `None` for a line that is all behind it. An edge of the
    /// machine is long, and one that passes the eye must not vanish.
    #[must_use]
    pub fn project_line(&self, [a, b]: [Point3; 2], w: f64, h: f64) -> Option<[(f64, f64); 2]> {
        let eye = self.preview()?;
        let depth = |p: Point3| {
            let v = p - eye.eye;
            eye.fwd.x * v.x + eye.fwd.y * v.y + eye.fwd.z * v.z
        };
        let near = 1e-3 * self.distance;
        let (da, db) = (depth(a), depth(b));
        let cut = |p: Point3, q: Point3, dp: f64, dq: f64| {
            if dp >= near {
                return p;
            }
            let f = (near - dp) / (dq - dp);
            Point3::new(p.x + (q.x - p.x) * f, p.y + (q.y - p.y) * f, p.z + (q.z - p.z) * f)
        };
        if !(da >= near || db >= near) {
            return None;
        }
        Some([self.project(cut(a, b, da, db), w, h)?, self.project(cut(b, a, db, da), w, h)?])
    }
}
