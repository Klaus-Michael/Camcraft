//! The tool column Rotary Offset's world proof sweeps above the ball
//! (#7479 slice B): the real tool, band by band along its axis from the
//! tip, read off the same stack the application's verify sweeps
//! (`verify::Cutter`): the ball's radius up to the flute length; above
//! it the shank - the drawn neck's bands (#852) where the tool has one,
//! else the stated shank cylinder; above the shank the modelled tool
//! body's bands (#835) where the job has one, else the stated holder
//! cylinder. The topmost band runs on (the spindle side is read as at
//! least that wide). A tool with no flute length reads no band narrower
//! than its ball. A band of no width (no holder stated) is skipped, so the
//! band below runs on through it.
//!
//! The column is read along the tool's axis as far as it could reach the
//! part at all: past the part's bounding sphere by the band's radius, no
//! facet is within reach. (Read only to the clearance radius, a column
//! tilted by a lead or a lag stops short of it, and a wide holder beyond
//! it still reaches back inside.)
//!
//! Each band is swept along a move as a ruled quad between the band's
//! two ends at the move's sub-chord joints. Read as its two triangles,
//! every point of the quad is within `|T| / 4` of them (`T = q0 - q1 +
//! q2 - q3 = (pb - pa)(s1 - s0)`: the ruled point less the triangle's at
//! the same parameters is `v (1 - u) T`). The pose blend adds its drift at
//! the slice's top. A slice that fails only by those allowances is read
//! again in halves - along the column first (the allowances shrink with
//! the slice's height, so the slice at the ball reads close to as the
//! ball does), then along the move - within a budget of reads; out of
//! budget, it fails.
//!
//! Provenance: segment and triangle distances (Ericson, "Real-Time
//! Collision Detection" 5.1) and the bilinear patch's own algebra; our
//! own composition. No vendor material.

use crate::finishing3d::seg_tri;
use crate::geometry::{Point3, Triangle};
use crate::tools::Tool;
use crate::verify::Cutter;

use super::axis::Axis;
use super::rotary_flow_guard_sweep::{axis_drift, pose_at};
use super::rotary_flow_pass::TOUCH;

/// The most quad reads one band of one piece may take while halving.
const READS: u32 = 512;
/// A slice thinner than this along the column is halved along the move.
const THIN: f64 = 1e-9;

/// One band of the tool: from `from` mm above the tip (along its axis)
/// up to the next band, `radius` wide, named in a refusal.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Band {
    from: f64,
    radius: f64,
    name: &'static str,
}

/// The tool's body above the ball, as Rotary Offset's world proof reads
/// it (see the module).
#[derive(Clone, Debug, PartialEq)]
pub struct ToolColumn {
    bands: Vec<Band>,
}

impl ToolColumn {
    /// A bare ball of radius `r` on a shank as wide as itself, all the
    /// way up: what a caller that names no tool is read with.
    #[must_use]
    pub fn ball(r: f64) -> Self {
        ToolColumn { bands: vec![Band { from: 0.0, radius: r, name: "the tool above the ball" }] }
    }

    /// The column of `tool` with its stated shank and holder cylinders.
    #[must_use]
    pub fn of(tool: &Tool) -> Self {
        Self::of_cutter(&Cutter::of(tool))
    }

    /// The column of the assembly `c` the application verifies: its neck
    /// and its modelled body where it has them (see the module).
    #[must_use]
    pub fn of_cutter(c: &Cutter) -> Self {
        let given = |v: f64| v.is_finite() && v > 0.0;
        let no_flutes = !given(c.flute_len);
        let mut bands = vec![Band { from: 0.0, radius: c.radius, name: "the flutes above the ball" }];
        let mut push = |from: f64, radius: f64, len: f64, name: &'static str| {
            if given(radius) && len.is_finite() && len >= 0.0 && from.is_finite() {
                let radius = if no_flutes { radius.max(c.radius) } else { radius };
                bands.push(Band { from: from.max(0.0), radius, name });
            }
        };
        for (from, radius, len) in c.shank_bands() {
            push(from, radius, len, "the shank");
        }
        for (from, radius, len) in c.holder_bands() {
            push(from, radius, len, "the holder");
        }
        bands.sort_by(|a, b| a.from.total_cmp(&b.from));
        ToolColumn { bands }
    }
}

/// What the column is read against on one move: the ball centre at a
/// fraction of it, the poses it blends, the part's bounding sphere
/// (centre, radius), the ball radius and the move's chord allowance.
pub(super) struct Reach<'a> {
    pub at: &'a dyn Fn(f64) -> Option<Point3>,
    pub poses: ([f64; 3], [f64; 3]),
    pub part: (Point3, f64),
    pub r: f64,
    pub slack: f64,
}

impl ToolColumn {
    /// The worst margin of the column over the fraction `ta..tb` of the
    /// move, and the band it is on; negative inside that band's radius.
    pub(super) fn worst(&self, m: &Reach, (ta, tb): (f64, f64), facets: &[Triangle], boxes: &[[f64; 6]]) -> (f64, &'static str) {
        let (Some(ca), Some(cb)) = ((m.at)(ta), (m.at)(tb)) else { return (f64::NAN, "the tool") };
        // Past this along the axis from either end no facet is in reach.
        let far = |c: Point3| len(c - m.part.0) + m.part.1;
        let reach = far(ca).max(far(cb));
        let mut worst = (f64::INFINITY, "");
        for (i, b) in self.bands.iter().enumerate() {
            let top = self.bands.get(i + 1).map_or(f64::INFINITY, |n| n.from);
            let (s0, s1) = ((b.from - m.r).max(0.0), (top - m.r).min(reach + b.radius));
            if s1 <= s0 {
                continue;
            }
            let mut reads = READS;
            let got = slice(m, b.radius, (s0, s1), (ta, tb), &mut reads, facets, boxes);
            if got.is_nan() {
                return (f64::NAN, b.name);
            }
            if got < worst.0 {
                worst = (got, b.name);
            }
        }
        worst
    }
}

/// One slice of a band (`s0..s1` along the pose from the ball centre,
/// `radius` wide) over the fraction `ta..tb` of the move.
fn slice(m: &Reach, radius: f64, (s0, s1): (f64, f64), (ta, tb): (f64, f64), reads: &mut u32, facets: &[Triangle], boxes: &[[f64; 6]]) -> f64 {
    let (p0, p1) = m.poses;
    let (Some(pa), Some(pb)) = (pose_at(p0, p1, ta), pose_at(p0, p1, tb)) else { return f64::NAN };
    let (Some(ca), Some(cb)) = ((m.at)(ta), (m.at)(tb)) else { return f64::NAN };
    let q = [along(ca, pa, s0), along(cb, pb, s0), along(cb, pb, s1), along(ca, pa, s1)];
    let allow = axis_drift(pa, pb, m.r + s1) + ruled_gap(q);
    let base = radius - TOUCH - m.slack;
    let got = quad_clearance(q, facets, boxes, base + allow + 1e-6);
    *reads = reads.saturating_sub(1);
    let margin = got - base - allow;
    if !(margin < 0.0 && got >= base - allow && *reads > 0) {
        return margin;
    }
    let (lo, hi) = if s1 - s0 > THIN {
        let mid = 0.5 * (s0 + s1);
        (slice(m, radius, (s0, mid), (ta, tb), reads, facets, boxes), slice(m, radius, (mid, s1), (ta, tb), reads, facets, boxes))
    } else {
        let mid = 0.5 * (ta + tb);
        (slice(m, radius, (s0, s1), (ta, mid), reads, facets, boxes), slice(m, radius, (s0, s1), (mid, tb), reads, facets, boxes))
    };
    if lo.is_nan() || hi.is_nan() { f64::NAN } else { lo.min(hi) }
}

/// How far the ruled quad `q` (its rows the linear blend of the edges
/// q0 q3 and q1 q2) can stand off its triangles q0 q1 q2 and q0 q2 q3:
/// `|T| / 4`, `T = q0 - q1 + q2 - q3` (see the module).
pub(super) fn ruled_gap(q: [Point3; 4]) -> f64 {
    0.25 * len(Point3::new(q[0].x - q[1].x + q[2].x - q[3].x, q[0].y - q[1].y + q[2].y - q[3].y, q[0].z - q[1].z + q[2].z - q[3].z))
}

fn along(a: Point3, d: [f64; 3], t: f64) -> Point3 {
    Point3::new(a.x + d[0] * t, a.y + d[1] * t, a.z + d[2] * t)
}

/// `q` less its run along the axis: its offset from the axis line.
pub(super) fn flat(q: Point3, ax: &Axis) -> Point3 {
    let d = q - ax.origin;
    let v = d.dot(ax.dir);
    Point3::new(d.x - ax.dir.x * v, d.y - ax.dir.y * v, d.z - ax.dir.z * v)
}

pub(super) fn len(v: Point3) -> f64 {
    v.dot(v).sqrt()
}

/// The smallest distance from the quad `q` (as the two triangles q0 q1
/// q2 and q0 q2 q3) to the facets whose boxes come within `reach`:
/// between two triangles it is that of an edge of one to the other (zero
/// when they cross). Infinite in empty air; non-finite input reads 0.
fn quad_clearance(q: [Point3; 4], facets: &[Triangle], boxes: &[[f64; 6]], reach: f64) -> f64 {
    if !(q.iter().all(|p| p.is_finite()) && reach.is_finite()) {
        return 0.0;
    }
    let lo = |f: fn(&Point3) -> f64| q.iter().map(f).fold(f64::INFINITY, f64::min) - reach;
    let hi = |f: fn(&Point3) -> f64| q.iter().map(f).fold(f64::NEG_INFINITY, f64::max) + reach;
    let (x0, x1, y0, y1, z0, z1) = (lo(|p| p.x), hi(|p| p.x), lo(|p| p.y), hi(|p| p.y), lo(|p| p.z), hi(|p| p.z));
    let halves = [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
    let mut best = f64::INFINITY;
    for (f, bx) in facets.iter().zip(boxes) {
        if x1 < bx[0] || x0 > bx[3] || y1 < bx[1] || y0 > bx[4] || z1 < bx[2] || z0 > bx[5] {
            continue;
        }
        for h in &halves {
            for (a, b) in [(h.a, h.b), (h.b, h.c), (h.c, h.a)] {
                best = best.min(seg_tri(a, b, f));
            }
            for (a, b) in [(f.a, f.b), (f.b, f.c), (f.c, f.a)] {
                best = best.min(seg_tri(a, b, h));
            }
        }
    }
    best
}
