//! Vertical curved-wall tessellation chord sliver detection (#7261).
//!
//! Provenance: our own surface-level classification over complete-mesh edge
//! topology. A steep facet (`1e-6 < cos_z < 0.15`) is skipped only when we
//! prove its connected surface is a vertical wall:
//! 1. Every edge of every facet in the surface group has exactly one partner
//!    in the complete mesh (open edges, T-junctions, small gaps, and
//!    non-manifold seams fail closed).
//! 2. Strictly vertical wall facets (`slope = 0`) and thin flatter sliver
//!    strips (`xy_altitude < 0.02 mm`) stay in the surface group so they never
//!    split a leaning surface into sub-threshold fragments.
//! 3. Horizontal run is measured both along same-lean steep components and per
//!    local horizontal-normal direction on consistently oriented smooth walls
//!    (`wall_sliver_run`).

use std::collections::HashMap;

use super::wall_sliver_run::{mark_same_lean_overhangs, mark_smooth_wall_overhangs};
use crate::geometry::{Point3, Triangle};

const VERTICAL_COS_Z: f64 = 1e-6;
const STEEP_COS_Z: f64 = 0.15;
pub(super) const SLIVER_MAX_RUN: f64 = 0.02;
pub(super) const ALIGN_DOT: f64 = 0.7;
/// Minimum 3D normal cosine (~31.8 deg dihedral) for a steep facet to be
/// treated as smoothly continuing a real sloped facet (`cos_z < 0.65`),
/// excluding 45 deg chamfers (~0.71) and 90 deg caps.
const SMOOTH_SLOPE_DOT: f64 = 0.85;
const SMOOTH_SLOPE_MAX_COS_Z: f64 = 0.65;
const HORIZ_COS_Z: f64 = 0.999;
const NONE_NODE: u32 = u32::MAX;

type VKey = [u64; 3];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum WallKind {
    Vertical,
    Steep,
    FlatterSliver,
}

pub(super) struct WallNode {
    pub(super) idx: usize,
    pub(super) kind: WallKind,
    n3: [f64; 3],
    pub(super) h: [f64; 2],
    pub(super) u_up: [f64; 2],
    pub(super) slope: f64,
    pub(super) nz_sign: f64,
    pub(super) z_lo: f64,
    pub(super) z_hi: f64,
    pub(super) width: f64,
    verts: [VKey; 3],
}

struct EdgeSlot {
    wall_a: u32,
    wall_b: u32,
    total_uses: u32,
}

struct NonWall {
    n3: [f64; 3],
    cos_z: f64,
    is_horiz_sliver: bool,
    verts: [VKey; 3],
}

fn vert_key(p: Point3) -> VKey {
    let b = |v: f64| if v == 0.0 { 0.0f64.to_bits() } else { v.to_bits() };
    [b(p.x), b(p.y), b(p.z)]
}
fn edge_key(a: VKey, b: VKey) -> (VKey, VKey) { if a < b { (a, b) } else { (b, a) } }
pub(super) fn dot2(a: [f64; 2], b: [f64; 2]) -> f64 { a[0] * b[0] + a[1] * b[1] }
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

fn xy_altitude(t: &Triangle, nz_abs: f64) -> f64 {
    let e1 = (t.b.x - t.a.x).hypot(t.b.y - t.a.y);
    let e2 = (t.c.x - t.b.x).hypot(t.c.y - t.b.y);
    let e3 = (t.a.x - t.c.x).hypot(t.a.y - t.c.y);
    let max_xy = e1.max(e2).max(e3);
    if max_xy > 0.0 { nz_abs / max_xy } else { 0.0 }
}

/// For each facet in `facets`, returns `true` when the facet is zero-area,
/// strictly vertical (`cos_z <= 1e-6`), or a steep facet (`cos_z < 0.15`)
/// proved to belong to a closed, readable vertical wall whose horizontal run
/// is strictly under [`SLIVER_MAX_RUN`] (0.02 mm). Non-finite facets fail
/// closed (`false`).
#[must_use]
pub(crate) fn vertical_wall_sliver_mask(facets: &[Triangle]) -> Vec<bool> {
    let mut skip = vec![false; facets.len()];
    let mut nodes: Vec<WallNode> = Vec::new();
    let mut non_wall: Vec<NonWall> = Vec::new();
    let mut has_steep = false;

    for (idx, t) in facets.iter().enumerate() {
        if !(t.a.is_finite() && t.b.is_finite() && t.c.is_finite()) {
            continue; // fail closed on non-finite vertices
        }
        let (ux, uy, uz) = (t.b.x - t.a.x, t.b.y - t.a.y, t.b.z - t.a.z);
        let (vx, vy, vz) = (t.c.x - t.a.x, t.c.y - t.a.y, t.c.z - t.a.z);
        let (nx, ny, nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
        let n_len = (nx * nx + ny * ny + nz * nz).sqrt();
        if !n_len.is_finite() {
            continue; // fail closed on overflowed normal length
        }
        if n_len == 0.0 {
            skip[idx] = true;
            continue;
        }
        let cos_z = nz.abs() / n_len;
        let verts = [vert_key(t.a), vert_key(t.b), vert_key(t.c)];
        let n3 = [nx / n_len, ny / n_len, nz / n_len];
        let is_vert = cos_z <= VERTICAL_COS_Z;
        if is_vert {
            skip[idx] = true;
        }
        let kind = if is_vert {
            Some(WallKind::Vertical)
        } else if cos_z < STEEP_COS_Z {
            has_steep = true;
            Some(WallKind::Steep)
        } else if cos_z < HORIZ_COS_Z && xy_altitude(t, nz.abs()) < SLIVER_MAX_RUN {
            Some(WallKind::FlatterSliver)
        } else {
            None
        };
        if let Some(kind) = kind {
            let n_xy = nx.hypot(ny);
            let z_lo = t.a.z.min(t.b.z).min(t.c.z);
            let z_hi = t.a.z.max(t.b.z).max(t.c.z);
            let dz = z_hi - z_lo;
            let width = if dz > 0.0 { n_xy / dz } else { 0.0 };
            if !(n_xy.is_finite() && n_xy > 0.0 && dz.is_finite() && dz > 0.0 && width.is_finite() && width > 0.0) {
                continue;
            }
            let h = [nx / n_xy, ny / n_xy];
            let nz_sign = if nz >= 0.0 { 1.0 } else { -1.0 };
            let u_up = if is_vert { [0.0, 0.0] } else { [-nz_sign * h[0], -nz_sign * h[1]] };
            let slope = if is_vert { 0.0 } else { nz.abs() / n_xy };
            nodes.push(WallNode { idx, kind, n3, h, u_up, slope, nz_sign, z_lo, z_hi, width, verts });
        } else {
            let is_horiz_sliver = cos_z >= HORIZ_COS_Z && xy_altitude(t, nz.abs()) < SLIVER_MAX_RUN;
            non_wall.push(NonWall { n3, cos_z, is_horiz_sliver, verts });
        }
    }
    if !has_steep {
        return skip;
    }

    let (adj, unreadable) = build_wall_graph(&nodes, &non_wall);
    let keep_same_lean = mark_same_lean_overhangs(&nodes, &adj, &unreadable);
    let keep_smooth = mark_smooth_wall_overhangs(&nodes, &adj, &unreadable);

    for (k, node) in nodes.iter().enumerate() {
        if node.kind == WallKind::Steep && !unreadable[k] && !keep_same_lean[k] && !keep_smooth[k] {
            skip[node.idx] = true;
        }
    }
    skip
}

fn build_wall_graph(nodes: &[WallNode], non_wall: &[NonWall]) -> (Vec<Vec<usize>>, Vec<bool>) {
    let n = nodes.len();
    let mut adj = vec![Vec::new(); n];
    let mut unreadable = vec![false; n];
    let mut edges: HashMap<(VKey, VKey), EdgeSlot> = HashMap::with_capacity(n * 2);

    for (k, node) in nodes.iter().enumerate() {
        let ku = k as u32;
        for j in 0..3 {
            let (a, b) = (node.verts[j], node.verts[(j + 1) % 3]);
            if a == b {
                unreadable[k] = true;
                continue;
            }
            let slot = edges.entry(edge_key(a, b)).or_insert(EdgeSlot {
                wall_a: NONE_NODE,
                wall_b: NONE_NODE,
                total_uses: 0,
            });
            slot.total_uses = slot.total_uses.saturating_add(1);
            if slot.wall_a == NONE_NODE {
                slot.wall_a = ku;
            } else if slot.wall_b == NONE_NODE {
                slot.wall_b = ku;
            } else {
                unreadable[k] = true;
            }
        }
    }

    // Track horizontal sliver chains so a 2-triangle horizontal micro-step can
    // bridge wall strips on its two opposite edges.
    let mut horiz_edges: HashMap<(VKey, VKey), Vec<usize>> = HashMap::new();
    let mut horiz_walls: Vec<Vec<usize>> = Vec::new();
    for nw in non_wall {
        let check_smooth = !nw.is_horiz_sliver && nw.cos_z >= STEEP_COS_Z && nw.cos_z < SMOOTH_SLOPE_MAX_COS_Z;
        let hid = if nw.is_horiz_sliver {
            let id = horiz_walls.len();
            horiz_walls.push(Vec::new());
            Some(id)
        } else {
            None
        };
        for j in 0..3 {
            let (a, b) = (nw.verts[j], nw.verts[(j + 1) % 3]);
            if a == b {
                continue;
            }
            let key = edge_key(a, b);
            if let Some(id) = hid {
                horiz_edges.entry(key).or_default().push(id);
            }
            if let Some(slot) = edges.get_mut(&key) {
                slot.total_uses = slot.total_uses.saturating_add(1);
                for u in [slot.wall_a, slot.wall_b] {
                    if u == NONE_NODE {
                        continue;
                    }
                    let k = u as usize;
                    if check_smooth && dot3(nodes[k].n3, nw.n3).abs() > SMOOTH_SLOPE_DOT {
                        unreadable[k] = true;
                    }
                    if let Some(id) = hid
                        && !horiz_walls[id].contains(&k)
                    {
                        horiz_walls[id].push(k);
                    }
                }
            }
        }
    }
    connect_horiz_sliver_bridges(&horiz_edges, &horiz_walls, &mut adj);

    for slot in edges.values() {
        let a = (slot.wall_a != NONE_NODE).then_some(slot.wall_a as usize);
        let b = (slot.wall_b != NONE_NODE).then_some(slot.wall_b as usize);
        if slot.total_uses != 2 {
            if let Some(ia) = a { unreadable[ia] = true; }
            if let Some(ib) = b { unreadable[ib] = true; }
        } else if let (Some(ia), Some(ib)) = (a, b)
            && ia != ib
        {
            adj[ia].push(ib);
            adj[ib].push(ia);
        }
    }
    (adj, unreadable)
}

fn connect_horiz_sliver_bridges(
    horiz_edges: &HashMap<(VKey, VKey), Vec<usize>>,
    horiz_walls: &[Vec<usize>],
    adj: &mut [Vec<usize>],
) {
    if horiz_walls.is_empty() {
        return;
    }
    let m = horiz_walls.len();
    let mut hadj = vec![Vec::new(); m];
    for inc in horiz_edges.values() {
        for i in 0..inc.len() {
            for &b in &inc[i + 1..] {
                hadj[inc[i]].push(b);
                hadj[b].push(inc[i]);
            }
        }
    }
    let mut vis = vec![false; m];
    let mut stack = Vec::new();
    let mut walls = Vec::new();
    for s in 0..m {
        if vis[s] || horiz_walls[s].is_empty() {
            continue;
        }
        vis[s] = true;
        stack.push(s);
        walls.clear();
        while let Some(u) = stack.pop() {
            for &w in &horiz_walls[u] {
                if !walls.contains(&w) { walls.push(w); }
            }
            for &v in &hadj[u] {
                if !vis[v] { vis[v] = true; stack.push(v); }
            }
        }
        if walls.len() >= 2 {
            for i in 0..walls.len() {
                for &b in &walls[i + 1..] {
                    adj[walls[i]].push(b);
                    adj[b].push(walls[i]);
                }
            }
        }
    }
}
