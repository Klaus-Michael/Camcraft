//! The gentle ring of #6930, shared by the edge-join pins (#2209) and the
//! Select-all filter pins (#7693).
//!
//! Provenance: our own test shape; no vendor material consulted.

use camcraft_app::geometry::{Point3, Triangle};

fn tri(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Triangle {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Triangle::new(p(a), p(b), p(c))
}

/// #6930: a closed `n`-sided ring, R 100 mm, H 80 mm, the top turned 25
/// degrees about z, two flat caps. Each side panel bulges out by `camber`
/// mm as a sin(pi v) sin(pi t) bell, so the corner bend is the polygon's
/// 360/n degrees at the caps and passes 40 degrees at mid height. The weld
/// joins the sides near the caps, so the whole wall is ONE patch, and each
/// corner is a sharp crease inside it, cut into 6 chords. As a fine mesher
/// does, each chord is flanked by a thin obtuse facet whose third corner
/// sits close to the chord's middle (a column 1% of the panel in).
pub fn gentle_ring(n: usize, camber: f64) -> Vec<Triangle> {
    let (r, h, m) = (100.0, 80.0, 6usize);
    let pi = std::f64::consts::PI;
    let corner = |k: usize| {
        let a = 2.0 * pi * (k % n) as f64 / n as f64;
        [r * a.cos(), r * a.sin()]
    };
    // Panel point at (v, t) in [0, 1]^2 of side `k`.
    let p = |k: usize, v: f64, t: f64| -> [f64; 3] {
        let (c0, c1) = (corner(k), corner(k + 1));
        let (nx, ny) = (c1[1] - c0[1], c0[0] - c1[0]);
        let l = (nx * nx + ny * ny).sqrt();
        let edge = v <= 0.0 || v >= 1.0 || t <= 0.0 || t >= 1.0;
        let bulge = if edge { 0.0 } else { camber * (pi * v).sin() * (pi * t).sin() / l };
        let base = if v >= 1.0 { c1 } else { [c0[0] + (c1[0] - c0[0]) * v, c0[1] + (c1[1] - c0[1]) * v] };
        let (x, y) = (base[0] + nx * bulge, base[1] + ny * bulge);
        let (s, c) = (25.0f64.to_radians() * t).sin_cos();
        [x * c - y * s, x * s + y * c, h * t]
    };
    // Outward facets: counter-clockwise in the (v, t) plane of the panel.
    let face = |k: usize, a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        let ccw = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) > 0.0;
        let (b, c) = if ccw { (b, c) } else { (c, b) };
        tri(p(k, a.0, a.1), p(k, b.0, b.1), p(k, c.0, c.1))
    };
    let d = 0.01;
    let rows: Vec<f64> = (0..=m).map(|j| j as f64 / m as f64).collect();
    let mut half = vec![0.0];
    half.extend((0..m).map(|j| (j as f64 + 0.5) / m as f64));
    half.push(1.0);
    let mut cols = vec![d];
    cols.extend((1..m).map(|i| i as f64 / m as f64));
    cols.push(1.0 - d);
    let mut out = Vec::new();
    for k in 0..n {
        // The strips along both corners: a chord, a near point at its middle.
        for (edge, near) in [(0.0, d), (1.0, 1.0 - d)] {
            for j in 0..m {
                out.push(face(k, (edge, rows[j]), (edge, rows[j + 1]), (near, half[j + 1])));
            }
            for j in 0..=m {
                out.push(face(k, (edge, rows[j]), (near, half[j]), (near, half[j + 1])));
            }
        }
        for w in cols.windows(2) {
            for q in half.windows(2) {
                out.push(face(k, (w[0], q[0]), (w[1], q[0]), (w[1], q[1])));
                out.push(face(k, (w[0], q[0]), (w[1], q[1]), (w[0], q[1])));
            }
        }
        let mut rim = vec![0.0];
        rim.extend(cols.iter().copied());
        rim.push(1.0);
        for w in rim.windows(2) {
            out.push(tri([0.0, 0.0, 0.0], p(k, w[1], 0.0), p(k, w[0], 0.0)));
            out.push(tri([0.0, 0.0, h], p(k, w[0], 1.0), p(k, w[1], 1.0)));
        }
    }
    out
}

/// Facet -> source face of [`gentle_ring`]`(n, _)`: one per side panel,
/// one per cap (126 facets a side, the last 16 the cap fans, bottom first).
pub fn ring_faces(n: usize) -> Vec<u32> {
    (0..n * 126)
        .map(|i| {
            let local = i % 126;
            if local < 110 { (i / 126) as u32 } else { (n + (local - 110) % 2) as u32 }
        })
        .collect()
}
