//! The turning move on the f32 cut twin (#2628 S4, the lathe part):
//! `field_lathe::LatheSweep` in IEEE-754 single precision on
//! tile-relative coordinates. Split from `cut_twin` by the 400-line law.
//!
//! Provenance: the solid of revolution of a meridian footprint (the
//! nose disc's bare chord, or a blade's or thread's swept convex hull,
//! `field_blade::Footprint::swept`) about a stated spindle line, read
//! in the query's own meridian at both signs of its radius - the
//! field's own law, re-stated in f32. Nothing from vendor binaries.
//!
//! ## The laws here
//!
//! - **Small numbers in f32.** The axis is carried as its point nearest
//!   the tile origin (tile-relative) and its unit direction, so the
//!   chord's and the query's stations are small; the radii are the
//!   part's own.
//! - **The same hull.** The hull is the field's (`Footprint::swept`) on
//!   the chord's (radius, station) about that point, in f64, then cast;
//!   the nose's bare chord is the two-point hull, whose convex distance
//!   is the segment distance.
//! - **Bounded inline.** A hull has at most [`LATHE_HULL_MAX`] vertices
//!   (a blade's 8, a thread's 10); a form crown with more refuses by
//!   name in `twin_work` and stays on the field.

use super::cut_twin::{
    KIND_LATHE, LATHE_HULL_MAX, TWIN_TILT_ULPS, TWIN_ULPS, TileChord, TwinChord,
};
use super::field::BRICK;
use super::field_blade::LatheProfile;
use super::field_lathe::LatheAxis;

/// The turning chord `ch` seen from the tile at `origin`: the axis
/// point nearest the tile (in `a`), its direction (in `axis`), the
/// swept hull in (radius, station) about that point, the footprint's
/// dilation (in `r`). The profile was validated by `twin_work`.
pub(crate) fn lathe_tile(
    ch: &TwinChord,
    profile: &LatheProfile,
    ax: &LatheAxis,
    origin: [f64; 3],
    cell: f64,
) -> TileChord {
    let d = ax.dir();
    let o = ax.origin();
    let st = (origin[0] - o.x) * d[0] + (origin[1] - o.y) * d[1] + (origin[2] - o.z) * d[2];
    let p = [o.x + st * d[0], o.y + st * d[1], o.z + st * d[2]];
    let split = |q: [f64; 3]| {
        let w = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let s = w[0] * d[0] + w[1] * d[1] + w[2] * d[2];
        ([w[0] - s * d[0], w[1] - s * d[1], w[2] - s * d[2]], s)
    };
    let len = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (ra, z0) = split(ch.a);
    let (rb, z1) = split(ch.b);
    let (r0, mut r1) = (len(ra), len(rb));
    // the side law of `LatheSweep::of`: a chord past the centre keeps
    // its sign
    if ra[0] * rb[0] + ra[1] * rb[1] + ra[2] * rb[2] < 0.0 {
        r1 = -r1;
    }
    let (hull, round, reach) = match profile.footprint() {
        Ok(f) if !(f.poly.len() == 1 && f.poly[0] == [0.0, 0.0]) => {
            (f.swept(r0, z0, r1, z1), f.round, f.reach())
        }
        Ok(f) => {
            let mut h = vec![[r0, z0]];
            if [r1, z1] != [r0, z0] {
                h.push([r1, z1]);
            }
            (h, f.round, f.reach())
        }
        Err(_) => (Vec::new(), 0.0, 0.0),
    };
    let mut out = [[0.0f32; 2]; LATHE_HULL_MAX];
    for (o, v) in out.iter_mut().zip(&hull) {
        *o = [v[0] as f32, v[1] as f32];
    }
    let rel = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let big = hull
        .iter()
        .fold(0.0f64, |m, v| m.max(v[0].abs()).max(v[1].abs()));
    let scale = big + len(rel) + reach + f64::from(BRICK) * cell;
    // the meridian split is the tilted pose's projection: the tilt ulps
    let margin =
        f64::from(TWIN_ULPS + TWIN_TILT_ULPS) * f64::from(f32::EPSILON) * scale + ch.extra.max(0.0);
    TileChord {
        a: rel.map(|v| v as f32),
        b: [0.0; 3],
        r: round as f32,
        flank: 0.0,
        kind: KIND_LATHE,
        cot: 0.0,
        corner: 0.0,
        shank: 0.0,
        margin: (margin as f32) * (1.0 + f32::EPSILON),
        axis: d.map(|v| v as f32),
        hull: out,
        hull_n: u32::try_from(hull.len().min(LATHE_HULL_MAX)).unwrap_or(0),
    }
}

/// The revolved footprint's signed distance at tile-relative `q`: the
/// query's meridian about the axis, both signs of its radius.
pub(crate) fn lathe_dist(tc: &TileChord, q: [f32; 3]) -> f32 {
    let w = [q[0] - tc.a[0], q[1] - tc.a[1], q[2] - tc.a[2]];
    let u = tc.axis;
    let s = w[0] * u[0] + w[1] * u[1] + w[2] * u[2];
    let p = [w[0] - s * u[0], w[1] - s * u[1], w[2] - s * u[2]];
    let rho = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    let n = (tc.hull_n as usize).min(LATHE_HULL_MAX);
    let h = &tc.hull[..n];
    sd_convex(h, rho, s).min(sd_convex(h, -rho, s)) - tc.r
}

/// `field_blade::sd_convex` in f32: the nearest edge's distance,
/// negated strictly inside a counter-clockwise polygon of 3 or more.
fn sd_convex(h: &[[f32; 2]], x: f32, y: f32) -> f32 {
    let n = h.len();
    if n == 0 {
        return f32::INFINITY;
    }
    if n == 1 {
        return hyp(x - h[0][0], y - h[0][1]);
    }
    let mut d = f32::INFINITY;
    let mut inside = n >= 3;
    for i in 0..n {
        let (a, b) = (h[i], h[(i + 1) % n]);
        d = d.min(seg2(x, y, a[0], a[1], b[0], b[1]));
        if (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) < 0.0 {
            inside = false;
        }
    }
    if inside { -d } else { d }
}

fn seg2(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (dx, dy) = (bx - ax, by - ay);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 {
        (((px - ax) * dx + (py - ay) * dy) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    hyp(px - (ax + dx * t), py - (ay + dy * t))
}

fn hyp(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}
