//! Verify the faces at a slot that opens into a blind threaded bore.
//!
//! Provenance: our own mesh adjacency and plane tests on the same welding
//! lattice as the feature reader. No vendor source consulted.
//!
//! A plane that crosses the bore is not by itself evidence of an opening.
//! Its wall must share a manifold edge with the bore, and its foot must
//! meet a floor that opens upward. Follow only coplanar neighbours and
//! keep every admitted facet outside the bore's minor core.

use std::collections::HashMap;

use super::thread_bore::{CHORD_CREDIT, ThreadBore};
use crate::geo2d::SCALE;
use crate::geometry::{Point3, Triangle};

const PLANE_TOL: f64 = 1e-6;
type Vertex = [i64; 3];
type Edge = (Vertex, Vertex);

#[derive(Clone, Copy)]
struct Face {
    normal: Point3,
    lo: f64,
    hi: f64,
}

impl Face {
    fn new(t: &Triangle) -> Option<Self> {
        let n = (t.b - t.a).cross(t.c - t.a);
        let len = n.dot(n).sqrt();
        (len.is_finite() && len > f64::EPSILON).then(|| Self {
            normal: Point3::new(n.x / len, n.y / len, n.z / len),
            lo: t.a.z.min(t.b.z).min(t.c.z),
            hi: t.a.z.max(t.b.z).max(t.c.z),
        })
    }

    fn same_direction(self, other: Self) -> bool {
        let d = self.normal - other.normal;
        d.dot(d) <= PLANE_TOL * PLANE_TOL
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Patch {
    Other,
    Rim,
    Side,
    Floor,
}

fn classify(bore: &ThreadBore, bottom: f64, t: &Triangle, face: Face) -> Patch {
    let plan = bore.plan_nearest(t);
    if plan < bore.minor - CHORD_CREDIT || plan > bore.major + CHORD_CREDIT {
        return Patch::Other;
    }
    if face.normal.z.abs() <= 0.1
        && [t.a, t.b, t.c].iter().all(|&v| (bore.rho(v) - bore.minor).abs() <= CHORD_CREDIT)
    {
        return Patch::Rim;
    }
    if face.lo < bottom - PLANE_TOL || face.hi > bore.top + PLANE_TOL {
        return Patch::Other;
    }
    if face.normal.z.abs() <= PLANE_TOL {
        let offset = (face.normal.x * (t.a.x - bore.xy.x) + face.normal.y * (t.a.y - bore.xy.y)).abs();
        if offset < bore.minor - CHORD_CREDIT {
            return Patch::Side;
        }
    }
    if face.normal.z >= 1.0 - PLANE_TOL && face.hi - face.lo <= PLANE_TOL && face.hi < bore.top - PLANE_TOL {
        return Patch::Floor;
    }
    Patch::Other
}

fn key(p: Point3) -> Option<Vertex> {
    let xyz = [p.x, p.y, p.z].map(|v| (v * SCALE).round());
    xyz.iter().all(|&v| v.is_finite() && v.abs() < i64::MAX as f64)
        .then(|| xyz.map(|v| v as i64))
}

fn neighbours(facets: &[Triangle]) -> Vec<Vec<usize>> {
    let mut edges: HashMap<Edge, Vec<(usize, bool)>> = HashMap::new();
    for (i, t) in facets.iter().enumerate() {
        let [Some(a), Some(b), Some(c)] = [t.a, t.b, t.c].map(key) else { continue };
        if a == b || b == c || c == a {
            continue;
        }
        for (a, b) in [(a, b), (b, c), (c, a)] {
            let (lo, hi) = if a < b { (a, b) } else { (b, a) };
            edges.entry((lo, hi)).or_default().push((i, a == lo));
        }
    }
    let mut links = vec![Vec::new(); facets.len()];
    for uses in edges.values() {
        if let [(a, forward), (b, reverse)] = uses.as_slice()
            && a != b && forward != reverse
        {
            links[*a].push(*b);
            links[*b].push(*a);
        }
    }
    links
}

fn flood(
    seeds: impl IntoIterator<Item = usize>,
    links: &[Vec<usize>],
    seen: &mut [bool],
    joins: impl Fn(usize, usize) -> bool,
) -> Vec<usize> {
    let mut connected = Vec::new();
    for i in seeds {
        if !std::mem::replace(&mut seen[i], true) {
            connected.push(i);
        }
    }
    let mut next = 0;
    while let Some(&i) = connected.get(next) {
        for &k in &links[i] {
            if !seen[k] && joins(i, k) {
                seen[k] = true;
                connected.push(k);
            }
        }
        next += 1;
    }
    connected
}

/// Sparse mapping from finish facets to the threaded bores they open into.
pub(super) fn opening_facets(facets: &[Triangle], bores: &[ThreadBore]) -> HashMap<usize, Vec<usize>> {
    let mut result: HashMap<usize, Vec<usize>> = HashMap::new();
    if bores.iter().all(|b| b.opening_floor.is_none()) {
        return result;
    }
    let faces: Vec<_> = facets.iter().map(Face::new).collect();
    let mut neighbours_cache = None;
    for (hole, bore) in bores.iter().enumerate() {
        let Some(bottom) = bore.opening_floor.filter(|z| z.is_finite() && *z < bore.top) else { continue };
        if !bore.valid() || bore.exit.is_some() {
            continue;
        }
        let patches: Vec<_> = facets.iter().zip(&faces)
            .map(|(t, face)| face.map_or(Patch::Other, |f| classify(bore, bottom, t, f)))
            .collect();
        if !patches.contains(&Patch::Side) || !patches.contains(&Patch::Floor) {
            continue;
        }
        let links = neighbours_cache.get_or_insert_with(|| neighbours(facets));
        let mut seen_side = vec![false; facets.len()];
        let mut seen_floor = vec![false; facets.len()];
        for seed in 0..facets.len() {
            if seen_side[seed] || patches[seed] != Patch::Side || !links[seed].iter().any(|&i| patches[i] == Patch::Rim) {
                continue;
            }
            let sides = flood([seed], links, &mut seen_side, |i, k| {
                patches[k] == Patch::Side && faces[i].zip(faces[k]).is_some_and(|(a, b)| a.same_direction(b))
            });
            let mut feet = Vec::new();
            for &i in &sides {
                feet.extend(links[i].iter().copied().filter(|&k| {
                    patches[k] == Patch::Floor
                        && faces[i].zip(faces[k]).is_some_and(|(side, floor)| (side.lo - floor.hi).abs() <= PLANE_TOL)
                }));
            }
            if feet.is_empty() {
                continue;
            }
            let floors = flood(feet, links, &mut seen_floor, |i, k| {
                patches[k] == Patch::Floor && faces[i].zip(faces[k]).is_some_and(|(a, b)| (a.hi - b.hi).abs() <= PLANE_TOL)
            });
            for i in sides.into_iter().chain(floors) {
                result.entry(i).or_default().push(hole);
            }
        }
    }
    result
}

/// Sparse mapping from finish facets to the threaded bores whose mouth
/// they are (#5260, #5267 review finding 1): planar facets of the entry
/// plane that face up - and of a through bore's exit plane that face
/// down - reached across coplanar manifold edges from a facet sewn to the
/// bore's own rim wall (drawn on [`ThreadBore::wall_circle`]: the minor
/// circle, a stated bore, or a declared wire insert's nominal), and standing within the
/// major circle in plan. A face at the same height that is not joined to
/// that rim, or that faces the other way, is never in it. The grant
/// itself is [`ThreadBore::holds_mouth`], for the cutting edge only.
pub(super) fn mouth_facets(facets: &[Triangle], bores: &[ThreadBore]) -> HashMap<usize, Vec<usize>> {
    let mut result: HashMap<usize, Vec<usize>> = HashMap::new();
    if !bores.iter().any(ThreadBore::valid) {
        return result;
    }
    let faces: Vec<_> = facets.iter().map(Face::new).collect();
    let links = neighbours(facets);
    for (hole, bore) in bores.iter().enumerate() {
        if !bore.valid() {
            continue;
        }
        let wall = bore.wall_circle();
        // The entry plane, facing up, the rim wall reaching it from below;
        // a through bore's exit plane, facing down, the wall reaching it
        // from above.
        for (z, facing) in [(Some(bore.top), 1.0), (bore.exit, -1.0)] {
            let Some(z) = z.filter(|z| z.is_finite()) else { continue };
            let flat = |i: usize| faces[i].is_some_and(|f| {
                facing * f.normal.z >= 1.0 - PLANE_TOL && (f.lo - z).abs() <= PLANE_TOL && (f.hi - z).abs() <= PLANE_TOL
            });
            let rim = |i: usize| {
                let t = &facets[i];
                faces[i].is_some_and(|f| f.normal.z.abs() <= 0.1 && (if facing > 0.0 { f.hi } else { f.lo } - z).abs() <= PLANE_TOL)
                    && [t.a, t.b, t.c].iter().all(|&v| (bore.rho(v) - wall).abs() <= CHORD_CREDIT)
            };
            let seeds: Vec<_> = (0..facets.len()).filter(|&i| flat(i) && links[i].iter().any(|&k| rim(k))).collect();
            if seeds.is_empty() {
                continue;
            }
            let mut seen = vec![false; facets.len()];
            for i in flood(seeds, &links, &mut seen, |_, k| flat(k)) {
                let plan = bore.plan_nearest(&facets[i]);
                if plan >= wall - CHORD_CREDIT && plan <= bore.major + CHORD_CREDIT {
                    result.entry(i).or_default().push(hole);
                }
            }
        }
    }
    result
}

#[cfg(test)]
#[path = "thread_opening_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "thread_opening_mouth_tests.rs"]
mod mouth_tests;
