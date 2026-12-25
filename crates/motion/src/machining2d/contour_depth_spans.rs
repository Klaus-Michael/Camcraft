//! Blocked Z-interval index over a part's facets for the contour depth walk
//! (#8524): at a level plane `z`, returns only the triangles whose Z span can
//! meet any of `material_above`'s probe planes (`z + k * 1e-6`, `k = 1..=3`)
//! including `slice`'s vertex-Z snap margin. A mesh with any non-finite or
//! out-of-range vertex, or an out-of-bounds body range, falls back to the full
//! slice so `material_above_of` emits its exact error.
//!
//! Provenance: textbook sorted-interval block-max stabbing query; no vendor
//! material consulted.

use std::ops::Range;

use crate::geometry::Triangle;

/// Matches `geometry::geo2d::COORD_LIMIT` (`contour_shadow.rs:21`).
const COORD_LIMIT: f64 = 1e12;

/// Number of facets summarized by each `block_max_z` entry.
const BLOCK: usize = 64;
/// Matches `geometry::slice::material_above` (`EPS = 1e-6`, probes `1..=3`).
const PROBE_EPS: f64 = 1e-6;

/// One body's facets sorted by `min_z`, with per-block `max_z` bounds.
struct SpanList {
    items: Vec<(f64, f64, usize)>,
    block_max: Vec<f64>,
}

impl SpanList {
    fn new(facets: &[Triangle], range: Range<usize>) -> Self {
        let mut items: Vec<(f64, f64, usize)> = range
            .map(|idx| {
                let t = &facets[idx];
                let lo = t.a.z.min(t.b.z).min(t.c.z);
                let hi = t.a.z.max(t.b.z).max(t.c.z);
                (lo, hi, idx)
            })
            .collect();
        items.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let block_max: Vec<f64> = items
            .chunks(BLOCK)
            .map(|chunk| chunk.iter().fold(f64::NEG_INFINITY, |acc, &(_, hi, _)| acc.max(hi)))
            .collect();
        SpanList { items, block_max }
    }

    /// The facets that reach the window, in mesh order: the slicer's weld depends on the order.
    fn collect(&self, facets: &[Triangle], win_lo: f64, win_hi: f64, out: &mut Vec<Triangle>) {
        let end = self.items.partition_point(|&(lo, _, _)| lo <= win_hi);
        let mut picked: Vec<usize> = Vec::new();
        for (chunk, &top) in self.items[..end].chunks(BLOCK).zip(&self.block_max) {
            if top >= win_lo {
                picked.extend(chunk.iter().filter(|&&(_, hi, _)| hi >= win_lo).map(|&(_, _, idx)| idx));
            }
        }
        picked.sort_unstable();
        out.extend(picked.into_iter().map(|idx| facets[idx]));
    }
}

/// Spatial index over Z spans of one mesh (single-body or multi-body).
pub(super) struct SpanIndex {
    bodies: Vec<SpanList>,
    multi_body: bool,
    /// True when any vertex fails finite/horizon checks or a body range is
    /// invalid, so callers fall back to the full mesh for exact diagnostics.
    fallback_full: bool,
}

impl SpanIndex {
    pub(super) fn new(facets: &[Triangle], bodies: &[Range<usize>]) -> Self {
        let bad_vertex = facets.iter().any(|t| {
            [t.a, t.b, t.c].iter().any(|p| {
                !p.is_finite()
                    || p.x.abs() >= COORD_LIMIT
                    || p.y.abs() >= COORD_LIMIT
                    || p.z.abs() >= COORD_LIMIT
            })
        });
        let bad_body = bodies.len() >= 2 && bodies.iter().any(|b| b.start > b.end || b.end > facets.len());
        if bad_vertex || bad_body {
            return SpanIndex { bodies: Vec::new(), multi_body: bodies.len() >= 2, fallback_full: true };
        }
        let multi_body = bodies.len() >= 2;
        let lists = if multi_body {
            bodies.iter().map(|b| SpanList::new(facets, b.clone())).collect()
        } else {
            vec![SpanList::new(facets, 0..facets.len())]
        };
        SpanIndex { bodies: lists, multi_body, fallback_full: false }
    }

    /// Return the subset of facets (and matching body ranges) that can meet
    /// any probe of `material_above_of(facets, bodies, z)`, or `None` when the
    /// full mesh must be passed straight through for exact error reporting.
    pub(super) fn reaching(&self, facets: &[Triangle], z: f64) -> Option<(Vec<Triangle>, Vec<Range<usize>>)> {
        if self.fallback_full || !z.is_finite() {
            return None;
        }
        let max_abs_z = z.abs().max((z + 3.0 * PROBE_EPS).abs());
        // Twice `slice_with`'s `z_snap` clamp ensures no boundary rounding drops a crossing facet.
        let z_snap = (max_abs_z * 1e-12).clamp(1e-10, 1e-8) * 2.0;
        let win_lo = z + PROBE_EPS - z_snap;
        let win_hi = z + 3.0 * PROBE_EPS + z_snap;

        let mut out_facets = Vec::new();
        if !self.multi_body {
            if let Some(list) = self.bodies.first() {
                list.collect(facets, win_lo, win_hi, &mut out_facets);
            }
            return Some((out_facets, Vec::new()));
        }
        let mut out_bodies = Vec::with_capacity(self.bodies.len());
        for list in &self.bodies {
            let start = out_facets.len();
            list.collect(facets, win_lo, win_hi, &mut out_facets);
            let end = out_facets.len();
            if start < end {
                out_bodies.push(start..end);
            }
        }
        Some((out_facets, out_bodies))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point3;

    #[test]
    fn reaching_preserves_mesh_facet_order() {
        let tri = |z0: f64, z1: f64, x: f64| {
            Triangle::new(Point3::new(x, 0.0, z0), Point3::new(x + 1.0, 0.0, z1), Point3::new(x, 1.0, z0))
        };
        // Intentionally unsorted by min_z across >1 block (BLOCK = 64).
        let facets: Vec<Triangle> = (0..140)
            .map(|i| {
                let z = 10.0 - (i as f64) * 0.05;
                tri(z - 4.0, z + 4.0, i as f64)
            })
            .collect();
        let idx = SpanIndex::new(&facets, &[]);
        let (got, _) = idx.reaching(&facets, 5.0).expect("filtered");
        assert!(got.len() > 10, "expected multiple reaching facets, got {}", got.len());
        let xs: Vec<f64> = got.iter().map(|t| t.a.x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "facets must remain in mesh order: {xs:?}");
    }
}
