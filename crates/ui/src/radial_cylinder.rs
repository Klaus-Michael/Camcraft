//! The drawn shape of one radius height (#8007): a see-through cylinder
//! about the rotation axis - a circle at each end, a few lines along the
//! length and a light fill. The fill is a part of the viewport's region
//! pass (translucent, no depth write, no wire); its colour rides the vertex
//! class ([`fill_class`]), so no pipeline is added. Each wall facet is there
//! in both windings: the pass culls back faces, and the far wall and a
//! camera inside the cylinder must show too.
//!
//! The shape is built when a cylinder changes and read from a memo on each
//! other frame (crates/ui/AGENTS.md "Frame cost").
//!
//! Provenance: our own display design; a circle about a line is elementary
//! geometry. No vendor material consulted.

use std::cell::RefCell;
use std::sync::Arc;

use camcraft_app::geometry::Point3;

use crate::interact::{ftoz, push_line};

/// Chords per circle and wall facets per cylinder: round at any zoom this
/// overlay reaches, and far under the overlay cap.
pub(crate) const SEGMENTS: usize = 64;
/// Lines along the length, one at every [`SEGMENTS`]` / RULES`-th chord.
pub(crate) const RULES: usize = 8;

/// One cylinder: its radius about the line through `on_axis` along the unit
/// `dir`, between two stations measured from `on_axis`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cylinder {
    pub rgb: [f32; 3],
    pub radius: f64,
    pub on_axis: [f64; 3],
    pub dir: [f64; 3],
    pub span: (f64, f64),
}

/// A unit vector standing off `d`. The shortest component of `d` picks the
/// helper, so any direction gets a perpendicular, never a degenerate one.
fn off_axis(d: [f64; 3]) -> [f64; 3] {
    let helper = if d[0].abs() <= d[1].abs() && d[0].abs() <= d[2].abs() {
        [1.0, 0.0, 0.0]
    } else if d[1].abs() <= d[2].abs() {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    unit(cross(helper, d))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len.is_finite() && len > 1e-12 { v.map(|c| c / len) } else { [0.0; 3] }
}

/// The circle's orthonormal basis in the plane square to `dir`: `u` a unit
/// perpendicular of `dir`, `v` the unit `dir x u` - already the second
/// perpendicular, NEVER passed back through `off_axis` (which picks another
/// helper and turns `v` out of the circle's plane; #3490).
pub(crate) fn ring_basis(dir: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let u = off_axis(dir);
    (u, unit(cross(dir, u)))
}

impl Cylinder {
    /// The circle at `station`: [`SEGMENTS`] points at the radius, in the
    /// plane square to the axis.
    pub(crate) fn circle(&self, station: f64) -> Vec<[f64; 3]> {
        let (u, v) = ring_basis(self.dir);
        let step = std::f64::consts::TAU / SEGMENTS as f64;
        (0..SEGMENTS)
            .map(|i| {
                let (s, c) = (step * i as f64).sin_cos();
                std::array::from_fn(|k| {
                    self.on_axis[k] + self.dir[k] * station + (u[k] * c + v[k] * s) * self.radius
                })
            })
            .collect()
    }

    /// The two end circles.
    pub(crate) fn ends(&self) -> [Vec<[f64; 3]>; 2] {
        [self.circle(self.span.0), self.circle(self.span.1)]
    }
}

/// The fill's vertex class: the colour packed at 6 bits a channel, plus 1
/// (class 0 is the cut region's own orange). 18 bits stay far inside what a
/// `f32` holds exactly, so the interpolated value rounds back to itself.
/// `fs_region` (`viewport/shader.rs`) is the reader.
pub(crate) fn fill_class(rgb: [f32; 3]) -> f32 {
    let six = |c: f32| (c.clamp(0.0, 1.0) * 63.0).round();
    1.0 + six(rgb[0]) * 4096.0 + six(rgb[1]) * 64.0 + six(rgb[2])
}

/// What the scene draws for a set of cylinders.
#[derive(Default)]
pub(crate) struct Drawn {
    /// Overlay lines, two `[x, y, z, r, g, b]` vertices each.
    pub lines: Arc<Vec<[f32; 6]>>,
    /// The fill's triangle list and the class of each vertex.
    pub fill: Arc<Vec<[f32; 3]>>,
    pub classes: Vec<f32>,
}

fn build(all: &[Cylinder]) -> Drawn {
    let (mut lines, mut fill, mut classes) = (Vec::new(), Vec::new(), Vec::new());
    let point = |p: [f64; 3]| Point3::new(p[0], p[1], p[2]);
    for c in all {
        let [lo, hi] = c.ends();
        let class = fill_class(c.rgb);
        for i in 0..SEGMENTS {
            let j = (i + 1) % SEGMENTS;
            for end in [&lo, &hi] {
                push_line(&mut lines, point(end[i]), point(end[j]), c.rgb);
            }
            if i % (SEGMENTS / RULES) == 0 {
                push_line(&mut lines, point(lo[i]), point(hi[i]), c.rgb);
            }
            let quad = [lo[i], lo[j], hi[j], lo[i], hi[j], hi[i]].map(|p| p.map(ftoz));
            fill.extend(quad);
            fill.extend(quad.into_iter().rev());
            classes.extend([class; 12]);
        }
    }
    Drawn { lines: Arc::new(lines), fill: Arc::new(fill), classes }
}

thread_local! {
    static MEMO: RefCell<(Vec<Cylinder>, Arc<Drawn>)> = RefCell::new((Vec::new(), Arc::new(Drawn::default())));
    #[cfg(test)]
    static BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The shape of `all`, built when a cylinder changed since the last call.
pub(crate) fn drawn(all: Vec<Cylinder>) -> Arc<Drawn> {
    MEMO.with(|memo| {
        let mut memo = memo.borrow_mut();
        if memo.0 != all {
            let _span = crate::frame_cost::span("scene/height_cylinders.build");
            #[cfg(test)]
            BUILDS.with(|n| n.set(n.get() + 1));
            *memo = (all.clone(), Arc::new(build(&all)));
        }
        Arc::clone(&memo.1)
    })
}

#[cfg(test)]
pub(crate) fn builds() -> u64 {
    BUILDS.with(std::cell::Cell::get)
}

#[cfg(test)]
#[path = "radial_cylinder_tests.rs"]
mod tests;
