//! #4888: the readings of the wall and of the floor on rays from the centre of the hole, parts of the independent
//! measure of a Circular path (`circular_measure.rs`). Provenance: our own tests; the reach of a disc and of a capsule
//! along a ray is plane geometry.

use super::{Job, P3, Piece, Seg};
use std::f64::consts::TAU;

/// How far the disc of radius `r` about `p` reaches along the ray of direction `u`.
fn reach(p: [f64; 2], u: [f64; 2], r: f64) -> f64 {
    let (along, across) = (p[0] * u[0] + p[1] * u[1], p[0] * u[1] - p[1] * u[0]);
    if across.abs() >= r { f64::NEG_INFINITY } else { along + (r * r - across * across).sqrt() }
}

/// Over and short of the wall on 3,600 rays, from the feeds of one level.
pub(super) fn wall_error(level: &[&Piece], j: &Job) -> (f64, f64) {
    const N: usize = 3600;
    let mut far = vec![0.0f64; N];
    let dir: Vec<[f64; 2]> = (0..N).map(|k| (k as f64 / N as f64 * TAU).sin_cos()).map(|(s, c)| [c, s]).collect();
    for p in level {
        let step = (p.xy_len() / 0.05).max(p.arc.map_or(0.0, |(_, _, s)| s.abs() / 0.002)).ceil().max(1.0) as usize;
        for i in 0..=step {
            let q = p.at(i as f64 / step as f64);
            let d = q[0].hypot(q[1]);
            if d + j.r < j.wall() - 0.3 {
                continue;
            }
            let k0 = (q[1].atan2(q[0]).rem_euclid(TAU) / TAU * N as f64).round() as usize;
            // Near its own direction a disc reaches farthest; a disc about the centre reaches each ray.
            let wide = if d < 0.5 * j.r { N / 2 } else { 60 };
            for k in (k0 + N - wide)..=(k0 + N + wide) {
                far[k % N] = far[k % N].max(reach([q[0], q[1]], dir[k % N], j.r));
            }
        }
    }
    far.iter().fold((f64::MIN, f64::MIN), |(o, s), f| (o.max(f - j.wall()), s.max(j.wall() - f)))
}

/// The longest part of a ray from the centre to the wall that no capsule of `level` covers.
pub(super) fn floor_gap(level: &[Seg], j: &Job) -> f64 {
    let mut worst = 0.0f64;
    for k in 0..720 {
        let (s, c) = (k as f64 / 720.0 * TAU + 1e-4).sin_cos();
        let turned = |p: P3| [p[0] * c + p[1] * s, p[1] * c - p[0] * s];
        let mut iv: Vec<(f64, f64)> = Vec::new();
        for g in level {
            let (a, b) = (turned(g.a), turned(g.b));
            if a[1].min(b[1]) > j.r || a[1].max(b[1]) < -j.r {
                continue;
            }
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            let mut take = |x: f64| (lo, hi) = (lo.min(x), hi.max(x));
            for p in [a, b] {
                if p[1].abs() <= j.r {
                    let h = (j.r * j.r - p[1] * p[1]).sqrt();
                    take(p[0] - h);
                    take(p[0] + h);
                }
            }
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            for side in [-1.0, 1.0] {
                // The two long edges of the capsule, where they cross the ray.
                if l > 1e-12 && dy.abs() > 1e-12 {
                    let (ox, oy) = (-dy / l * j.r * side, dx / l * j.r * side);
                    let t = -(a[1] + oy) / dy;
                    if (0.0..=1.0).contains(&t) {
                        take(a[0] + ox + t * dx);
                    }
                }
            }
            if hi > 0.0 && lo < hi {
                iv.push((lo.max(0.0), hi));
            }
        }
        iv.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut end = 0.0f64;
        for (lo, hi) in iv {
            worst = worst.max(lo - end);
            end = end.max(hi);
        }
        worst = worst.max(j.wall() - end);
    }
    worst
}

/// The most stock (mm, on 3,600 rays) that stands on the wall when the first circle on the wall starts; none when no
/// circle on the wall is cut. `level` holds the feeds that end at the depth, the way down too.
pub(super) fn wall_stock(level: &[&Piece], j: &Job) -> Option<f64> {
    let first = level.iter().position(|p| p.on_wall(j))?;
    Some(wall_error(&level[..first], j).1)
}
