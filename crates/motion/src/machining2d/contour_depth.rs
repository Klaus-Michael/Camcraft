//! The contour's per-ring depth ladder against the part solid: a ring
//! sectioned off the model at the top plane is walked only at the levels
//! where the wall it trims still exists - a blind bore's ring ends at its
//! floor (plus the stock to leave), a through feature and an outer wall
//! keep every level. Specced from the 2.5D profiling rule of published
//! machining practice (a profile pass never descends below the floor of
//! the feature it finishes) read against ALL the part material standing
//! above each plane - its section plus the shadow of what hangs over it
//! (`slice::material_overhead`'s law, read in its two halves), so a ring
//! under an overhang or a part's underside is never walked through it.
//! Touching bodies (M13.11) are read as their union: the section is
//! sliced per body and united (`slice::material_above_of`), so a seam of
//! two coincident walls between two models is interior, not a refusal.
//! No vendor material consulted.

use std::ops::Range;

use crate::geo2d::{Point2, Region};
use crate::geometry::Triangle;

#[path = "contour_exterior.rs"]
mod exterior;
#[path = "contour_depth_law.rs"]
mod law;
#[path = "contour_depth_planes.rs"]
mod planes;
#[path = "contour_depth_spans.rs"]
mod spans;
#[path = "contour_section_index.rs"]
mod section_index;
#[path = "contour_shadow.rs"]
mod shadow;
#[cfg(test)]
#[path = "contour_depth_budget_tests.rs"]
mod budget_tests;
#[cfg(test)]
#[path = "contour_depth_identity_tests.rs"]
mod identity_tests;
#[cfg(test)]
#[path = "contour_depth_touching_tests.rs"]
mod touching_tests;
pub(super) use exterior::ladder_picked;
pub(super) use law::{check_band_unread, picked_law, unread_error};
pub(in crate::machining2d) use planes::Scope as PlaneScope;
use planes::{Sections, flank_planes};

/// Radial slack of the ring-legality test, mm: the offset ring's round
/// joins sit a chord sag inside the exact offset (`geo2d`'s 5 um arc
/// tolerance); anything nearer the part than `r + leave - LEGAL_SLACK`
/// means the wall moved in.
///
/// Held STRICTER than the verifier's tangency law (b), which convicts
/// below `r - gouge_tol` with `gouge_tol` = 0.01 mm (M13.7): a ring the
/// ladder walks keeps every sample - each move end the law reads, plus
/// the midpoints - at least `r - 0.008`, so the generator never ends a
/// pass where its own square verdict convicts a gouge that is not real.
/// The 2 um margin covers the two readers' separate micron-quantized
/// sections; the 3 um over the arc sag keeps ordinary walls walkable.
/// (It was 0.02, wider than the verdict: a wall facet leaning out
/// 0.01-0.02 mm let a flat-end ring down where law (b) blocked the post.)
const LEGAL_SLACK: f64 = 0.008;
/// Two heights closer than this are one level (a floor that lands on an
/// existing level never doubles it).
const SAME_LEVEL: f64 = 1e-6;
/// Probe heights per ring-level beyond which the flank check stops
/// sampling vertex planes (a dense curved mesh): bounded work, and the
/// verifier's model law still judges the posted path.
const MAX_FLANK_PROBES: usize = 256;

/// The ladder the contour walks: every level any ring is cut at
/// (descending), and per ring the levels it is cut at.
#[derive(Debug)]
pub(super) struct Ladder {
    pub zs: Vec<f64>,
    pub per_ring: Vec<Vec<f64>>,
    /// Per ring: why it stopped when the part could not be SECTIONED at
    /// the plane that failed (a slice error - fail closed), `None` when it
    /// stopped on material or never stopped. #1927's law reads it, so a
    /// ring on its legal side over an unreadable mesh is not blamed on
    /// its side.
    pub unread: Vec<Option<String>>,
}

impl Ladder {
    /// Every ring at every level - the flat-region law, byte for byte.
    pub(super) fn uniform(zs: &[f64], rings: usize) -> Self {
        Ladder { zs: zs.to_vec(), per_ring: vec![zs.to_vec(); rings], unread: vec![None; rings] }
    }

    /// Whether ring `li` is cut at level `z`.
    pub(super) fn walks(&self, li: usize, z: f64) -> bool {
        self.per_ring.get(li).is_some_and(|v| v.iter().any(|q| q.to_bits() == z.to_bits()))
    }

    /// Ring `li`'s own levels (descending).
    pub(super) fn ring(&self, li: usize) -> &[f64] {
        self.per_ring.get(li).map_or(&[], |v| v.as_slice())
    }
}

fn dist2_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (qx, qy) = (a.x + dx * t - p.x, a.y + dy * t - p.y);
    qx * qx + qy * qy
}

/// The ring's samples: its vertices and segment midpoints.
fn samples(ring: &[Point2]) -> Vec<Point2> {
    let mut v = Vec::with_capacity(ring.len() * 2);
    for w in ring.windows(2) {
        v.push(w[0]);
        v.push(Point2::new((w[0].x + w[1].x) * 0.5, (w[0].y + w[1].y) * 0.5));
    }
    if let Some(&l) = ring.last() {
        v.push(l);
    }
    v
}

/// Every sample keeps `need2` (squared) off the region and out of it.
fn clear_of(s: &Region, pts: &[Point2], need2: f64) -> bool {
    if s.is_empty() {
        return true;
    }
    pts.iter().all(|&p| {
        !s.contains(p)
            && s.loops().iter().all(|l| {
                let q = l.points();
                (0..q.len()).all(|k| dist2_seg(p, q[k], q[(k + 1) % q.len()]) >= need2)
            })
    })
}

/// The part's distinct vertex heights, ascending.
fn vertex_heights(facets: &[Triangle]) -> Vec<f64> {
    let mut v: Vec<f64> = facets
        .iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z])
        .filter(|z| z.is_finite())
        .collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| (*a - *b).abs() <= 1e-9);
    v
}

/// A hull-clear ring needs only a readable plane, at its tip and sampled flanks.
fn plane_clear(
    sec: &mut Sections,
    pts: &[Point2],
    z: f64,
    tip: bool,
    need: f64,
    proven: bool,
) -> Result<bool, String> {
    if proven {
        sec.read(z, tip).map(|_| true).map_err(str::to_string)
    } else {
        sec.clear(pts, z, need)
    }
}

/// Is the ring legal with its tip at `z` (the floor probed `leave` below
/// it) and its flank up to `above`? The first blocked or unreadable plane
/// decides, with a named error for an unreadable plane.
#[allow(clippy::too_many_arguments)]
fn legal_at(
    sec: &mut Sections,
    pts: &[Point2],
    heights: &[f64],
    z: f64,
    above: f64,
    leave: f64,
    need: f64,
    proven: bool,
) -> Result<bool, String> {
    if !plane_clear(sec, pts, z - leave, true, need, proven)? {
        return Ok(false);
    }
    for v in flank_planes(heights, z - leave, above, proven, MAX_FLANK_PROBES) {
        if !plane_clear(sec, pts, v, false, need, proven)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Build the ladder for `rings` (closed center polylines, contour order)
/// over the flat ladder `zs` against the part `facets`. A ring stops at
/// the first level it is not legal at; the deepest legal vertex plane
/// above that level (plus `leave`) becomes its floor level. Each dropped
/// range is named in `notes`. `bodies`: the per-solid ranges of
/// `facets` when the part is a union of touching models (empty or one
/// range reads `facets` as one body).
///
/// `top` is Top Z (#2004: never a level): a ring whose first level is under
/// its floor searches its floor up to `top`, so a blind feature shallower
/// than one stepdown is cut at its floor, never dropped.
#[allow(clippy::too_many_arguments)]
pub(super) fn ladder(
    rings: &[Vec<Point2>],
    facets: &[Triangle],
    bodies: &[Range<usize>],
    zs: &[f64],
    top: f64,
    r: f64,
    leave: f64,
    notes: &mut Vec<String>,
) -> Ladder {
    // A whole-model ring clear of the part's XY hull still reads its planes (an unreadable
    // plane refuses, #3518), but needs no clearance test at them (#6534).
    ladder_in(rings, facets, bodies, zs, top, r, leave, notes, exterior::bound(facets), true)
}

#[allow(clippy::too_many_arguments)]
fn ladder_in(
    rings: &[Vec<Point2>],
    facets: &[Triangle],
    bodies: &[Range<usize>],
    zs: &[f64],
    top: f64,
    r: f64,
    leave: f64,
    notes: &mut Vec<String>,
    hull: Option<Region>,
    whole: bool,
) -> Ladder {
    let need = r + leave - LEGAL_SLACK;
    let heights = vertex_heights(facets);
    let mut sec = Sections::new(facets, bodies);
    let mut per_ring: Vec<Vec<f64>> = Vec::with_capacity(rings.len());
    let mut unread: Vec<Option<String>> = Vec::with_capacity(rings.len());
    for ring in rings {
        // The full XY hull contains every section and overhead shadow.
        // A cutter clear of it stays clear at every height, even when an
        // unrelated interior hole cannot be sectioned at a vertex plane.
        let proven = hull.as_ref().is_some_and(|h| exterior::clear(h, ring, need));
        if proven && !whole {
            per_ring.push(zs.to_vec());
            unread.push(None);
            continue;
        }
        let pts = samples(ring);
        let mut mine: Vec<f64> = Vec::new();
        let mut above = f64::INFINITY;
        let mut why = None;
        for (k, &z_bad) in zs.iter().enumerate() {
            let stop = legal_at(&mut sec, &pts, &heights, z_bad, above, leave, need, proven);
            if matches!(stop, Ok(true)) {
                mine.push(z_bad);
                above = z_bad;
                continue;
            }

            // After a material stop, walk down from the last legal level
            // (or Top Z, which is not itself a level) to find the floor.
            let floor = stop.and_then(|_| {
                let ceiling = if !mine.is_empty() {
                    above
                } else if top.is_finite()
                    && top > z_bad + SAME_LEVEL
                    && legal_at(&mut sec, &pts, &heights, top, f64::INFINITY, leave, need, proven)?
                {
                    top
                } else {
                    return Ok(None);
                };
                let mut floor = None;
                for &v in heights.iter().rev() {
                    let c = v + leave;
                    if c >= ceiling - SAME_LEVEL || c <= z_bad + SAME_LEVEL {
                        continue;
                    }
                    if !legal_at(&mut sec, &pts, &heights, c, ceiling, leave, need, proven)? {
                        break;
                    }
                    floor = Some(c);
                }
                Ok(floor)
            });

            let skipped: Vec<String> = zs[k..].iter().map(|z| format!("{z:.3}")).collect();
            let at = ring.first().copied().unwrap_or(Point2::new(0.0, 0.0));
            match floor {
                Err(reason) => {
                    notes.push(format!(
                        "depth: the ring at ({:.3}, {:.3}) stopped above Z {z_bad:.3} - the part \
                         cannot be sectioned there; levels below skipped ({}): {reason}",
                        at.x, at.y, skipped.join(", ")
                    ));
                    why = Some(reason);
                }
                Ok(floor) => {
                    if let Some(c) = floor {
                        mine.push(c);
                    }
                    notes.push(match mine.last() {
                        Some(end) => format!(
                            "depth: the ring at ({:.3}, {:.3}) ends at its floor Z {end:.3} - the part is \
                             solid below it; levels below skipped ({})",
                            at.x, at.y, skipped.join(", ")
                        ),
                        None => format!(
                            "depth: the ring at ({:.3}, {:.3}) meets the part at its first level - not \
                             walked at any level ({})",
                            at.x, at.y, skipped.join(", ")
                        ),
                    });
                }
            }
            break;
        }
        per_ring.push(mine);
        unread.push(why);
    }
    let mut all: Vec<f64> = per_ring.iter().flatten().copied().collect();
    all.sort_by(|a, b| b.total_cmp(a));
    all.dedup_by(|a, b| a.to_bits() == b.to_bits());
    Ladder { zs: all, per_ring, unread }
}
