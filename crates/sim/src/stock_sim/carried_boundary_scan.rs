//! Sub-pitch carried-stock workholding checks over continuous history (#1580).
//! Provenance: adaptive spatial subdivision (k-d bisection) pairing continuous stock
//! classification against box AABBs and closed fixture meshes.
//!
//! **The settled verdict** (box and mesh scan alike): a scan stops once one
//! region holds steel past the contact tolerance. The depth reported is then
//! the deepest the column reads proved (the `worst` the scan is seeded with),
//! or, when the columns found none, the first exact region past the
//! tolerance. Pass or fail never changes.

#[path = "carried_boundary_scan_box.rs"]
mod box_scan;
pub use box_scan::{boundary_box_penetration, boundary_box_penetration_within};

use super::carried_scan_work::{SCAN_WORK_BUDGET, ScanWork};
use super::carry::Body;
use super::carry_boundary::RegionStock;
use crate::fixture::FixtureBox;
use crate::fixture_mesh::{BoxSteel, FixtureMesh};

const MESH_LEAF_EPS: f64 = 2e-3;
const LOCAL_TRI_CAP: usize = 256;
const HISTORY_BUDGET: u64 = 50_000_000;

fn overlap(spans: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    spans.iter().map(|&(a, b)| (b.min(hi) - a.max(lo)).max(0.0)).sum()
}

fn spans_overlap(stock: &[(f64, f64)], steel: &[(f64, f64)], z: (f64, f64)) -> f64 {
    stock
        .iter()
        .map(|&(lo, hi)| {
            let (a, b) = (lo.max(z.0), hi.min(z.1));
            if b > a { overlap(steel, a, b) } else { 0.0 }
        })
        .sum()
}

fn take_max(worst: &mut Option<f64>, d: f64) {
    if d.is_finite() {
        *worst = Some(worst.map_or(d, |w| w.max(d)));
    }
}

fn ordered_box(b: &FixtureBox) -> Option<[(f64, f64); 3]> {
    let x = (b.min.x.min(b.max.x), b.min.x.max(b.max.x));
    let y = (b.min.y.min(b.max.y), b.min.y.max(b.max.y));
    let z = (b.min.z.min(b.max.z), b.min.z.max(b.max.z));
    [x.0, x.1, y.0, y.1, z.0, z.1].iter().all(|v| v.is_finite()).then_some([x, y, z])
}

fn choose_split_x(x: (f64, f64), y: (f64, f64), eps: f64, prefer_x: bool) -> bool {
    let (dx, dy) = (x.1 - x.0, y.1 - y.0);
    if prefer_x && dx > eps {
        true
    } else if !prefer_x && dy > eps {
        false
    } else {
        dx >= dy
    }
}

struct MeshQuery<'a> {
    body: &'a Body,
    mesh: &'a FixtureMesh,
    tris: Option<&'a [usize]>,
    tol: f64,
}

impl<'a> MeshQuery<'a> {
    fn judge_box(&self, bounds: [(f64, f64); 3], reach: f64, budget: &mut u64, worst: &mut Option<f64>) {
        match self.mesh.steel_in_axis_box(self.tris, bounds, 2, self.tol, budget) {
            BoxSteel::Clear => {}
            BoxSteel::Boundary(d) | BoxSteel::WhollyInside(d) => {
                take_max(worst, d.min(reach).max(f64::MIN_POSITIVE));
            }
            BoxSteel::Unread => take_max(worst, reach),
        }
    }

    fn check_full(&self, bounds: [(f64, f64); 3], spans: &[(f64, f64)], inside: bool, budget: &mut u64, worst: &mut Option<f64>) {
        let [x, y, z] = bounds;
        for &(lo, hi) in spans {
            let (zlo, zhi) = (lo.max(z.0), hi.min(z.1));
            let reach = zhi - zlo;
            if !(reach.is_finite() && reach > self.tol) || worst.is_some_and(|w| reach <= w) {
                continue;
            }
            if inside {
                take_max(worst, reach);
            } else {
                self.judge_box([x, y, (zlo, zhi)], reach, budget, worst);
            }
        }
    }

    fn leaf(&self, bounds: [(f64, f64); 3], inside: bool, max_reach: f64, budget: &mut u64, worst: &mut Option<f64>, work: &mut ScanWork) {
        let [x, y, z] = bounds;
        if !work.pay_points(self.body, x, y, self.tol, 5) {
            return; // spent: the caller reads `work`
        }
        let (cx, cy) = ((x.0 + x.1) * 0.5, (y.0 + y.1) * 0.5);
        for (px, py) in [(cx, cy), (x.0, y.0), (x.1, y.0), (x.0, y.1), (x.1, y.1)] {
            let Ok(stock) = self.body.eroded_spans_at(px, py, self.tol) else {
                take_max(worst, max_reach);
                return;
            };
            if stock.is_empty() {
                continue;
            }
            let d = if inside {
                overlap(&stock, z.0, z.1)
            } else {
                let steel = match self.tris {
                    Some(list) => self.mesh.steel_on_line_local(list, px, py, budget),
                    None => self.mesh.steel_on_line(px, py, budget),
                };
                let Some(steel) = steel else {
                    take_max(worst, max_reach);
                    return;
                };
                spans_overlap(&stock, &steel, z)
            };
            if d > self.tol {
                take_max(worst, d);
            }
        }
    }

    fn resolve(&self, bounds: [(f64, f64); 3], inside: bool, prefer_x: bool, budget: &mut u64, worst: &mut Option<f64>, work: &mut ScanWork) {
        let [x, y, z] = bounds;
        // The settled verdict (module law).
        if worst.is_some_and(|w| w > self.tol) {
            return;
        }
        let span_z = z.1 - z.0;
        if !(span_z.is_finite() && span_z > self.tol) || worst.is_some_and(|w| span_z <= w) || !work.pay_region(self.body, x, y, self.tol) {
            return;
        }
        // Each region may read the stock's mesh up to HISTORY_BUDGET facets;
        // what it reads is paid from the shared work too (#7147).
        let mut cls_budget = HISTORY_BUDGET;
        let region = self.body.classify_region(x, y, z, self.tol, self.tol, &mut cls_budget);
        if !work.pay(HISTORY_BUDGET - cls_budget) {
            return;
        }
        match region {
            RegionStock::Empty => {}
            RegionStock::Unread(reach) => {
                if reach > self.tol && !worst.is_some_and(|w| reach <= w) {
                    if inside {
                        take_max(worst, reach);
                    } else {
                        self.judge_box([x, y, z], reach, budget, worst);
                    }
                }
            }
            RegionStock::Full(spans) => self.check_full([x, y, z], &spans, inside, budget, worst),
            RegionStock::Mixed(max_reach, z_tight) => {
                if !(max_reach.is_finite() && max_reach > self.tol) || worst.is_some_and(|w| max_reach <= w) {
                    return;
                }
                let z = (z.0.max(z_tight.0), z.1.min(z_tight.1));
                let (inside_next, guided) = if inside {
                    (true, None)
                } else {
                    let (steel, [hx, hy]) = self.mesh.steel_in_axis_box_uv(self.tris, [x, y, z], 2, self.tol, budget);
                    match steel {
                        BoxSteel::Clear => return,
                        BoxSteel::Unread => {
                            take_max(worst, max_reach);
                            return;
                        }
                        BoxSteel::Boundary(d) => {
                            if d <= self.tol || worst.is_some_and(|w| d <= w) {
                                return;
                            }
                            let plane = |span: (f64, f64), hit: (f64, f64)| -> Option<f64> {
                                const GUARD: f64 = 1e-4;
                                const STEP: f64 = 1e-6;
                                if hit.0 - span.0 > GUARD && span.1 - hit.0 > GUARD {
                                    Some(hit.0 - STEP)
                                } else if hit.1 - span.0 > GUARD && span.1 - hit.1 > GUARD {
                                    Some(hit.1 + STEP)
                                } else {
                                    None
                                }
                            };
                            let split = plane(x, hx).map(|m| (true, m)).or_else(|| plane(y, hy).map(|m| (false, m)));
                            (false, split)
                        }
                        BoxSteel::WhollyInside(d) => {
                            if d <= self.tol || worst.is_some_and(|w| d <= w) {
                                return;
                            }
                            (true, None)
                        }
                    }
                };
                if x.1 - x.0 <= MESH_LEAF_EPS && y.1 - y.0 <= MESH_LEAF_EPS {
                    self.leaf([x, y, z], inside_next, max_reach, budget, worst, work);
                    return;
                }
                if !inside_next && self.tris.is_none() && x.1 - x.0 <= 2.0 && y.1 - y.0 <= 2.0 && *budget > LOCAL_TRI_CAP as u64 * 4 {
                    let Some(tris_opt) = self.mesh.collect_tris_in_xy(x, y, 1e-3, LOCAL_TRI_CAP, budget) else {
                        take_max(worst, max_reach);
                        return;
                    };
                    if let Some(list) = tris_opt {
                        if list.is_empty() {
                            return;
                        }
                        MeshQuery { tris: Some(&list), ..*self }.resolve([x, y, z], inside_next, prefer_x, budget, worst, work);
                        return;
                    }
                }
                let (split_x, mid) = match guided {
                    Some((sx, m)) => (sx, m),
                    None => {
                        let sx = choose_split_x(x, y, MESH_LEAF_EPS, prefer_x);
                        let m = if sx { (x.0 + x.1) * 0.5 } else { (y.0 + y.1) * 0.5 };
                        (sx, m)
                    }
                };
                if split_x {
                    self.resolve([(x.0, mid), y, z], inside_next, false, budget, worst, work);
                    if !worst.is_some_and(|w| w >= max_reach - 1e-12) {
                        self.resolve([(mid, x.1), y, z], inside_next, false, budget, worst, work);
                    }
                } else {
                    self.resolve([x, (y.0, mid), z], inside_next, true, budget, worst, work);
                    if !worst.is_some_and(|w| w >= max_reach - 1e-12) {
                        self.resolve([x, (mid, y.1), z], inside_next, true, budget, worst, work);
                    }
                }
            }
        }
    }
}

/// Resolve sub-pitch side-face and step contact between `mesh` (with world
/// AABB `b`) and `body` when continuous history is retained. With its own
/// [`SCAN_WORK_BUDGET`]; a spent budget answers the box's whole reach.
/// Stops at the settled verdict (module law).
#[must_use]
pub fn boundary_mesh_penetration(
    body: &Body,
    b: &FixtureBox,
    mesh: &FixtureMesh,
    tol: f64,
    budget: &mut u64,
    worst: Option<f64>,
) -> Option<f64> {
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let found = boundary_mesh_penetration_within(body, b, mesh, tol, budget, worst, &mut work);
    if work.spent() { spent_reach(body, b, found) } else { found }
}

/// [`boundary_mesh_penetration`] paid from `work`, shared by every scan of
/// one gate run (#7147). When `work` is spent the answer is NOT a verdict:
/// the caller reads [`ScanWork::spent`] and holds the post.
#[must_use]
pub fn boundary_mesh_penetration_within(
    body: &Body,
    b: &FixtureBox,
    mesh: &FixtureMesh,
    tol: f64,
    budget: &mut u64,
    mut worst: Option<f64>,
    work: &mut ScanWork,
) -> Option<f64> {
    let Some([bx, by, bz]) = ordered_box(b) else { return worst };
    let Some((hlo, hhi)) = body.continuous_bounds() else { return worst };
    let z_keep = (hlo.z.max(bz.0), hhi.z.min(bz.1));
    let max_z = z_keep.1 - z_keep.0;
    if !(max_z.is_finite() && max_z > tol) || worst.is_some_and(|w| max_z <= w) {
        return worst;
    }
    let (qx0, qx1) = (bx.0.max(hlo.x + tol), bx.1.min(hhi.x - tol));
    let (qy0, qy1) = (by.0.max(hlo.y + tol), by.1.min(hhi.y - tol));
    if qx0 >= qx1 || qy0 >= qy1 {
        return worst;
    }
    MeshQuery { body, mesh, tris: None, tol }.resolve([(qx0, qx1), (qy0, qy1), z_keep], false, qx1 - qx0 >= qy1 - qy0, budget, &mut worst, work);
    worst
}

/// The answer of a scan that spent its work: the box's whole reach into
/// the stock's height (never less than what was found), so a caller
/// without a [`ScanWork`] of its own still reads a hit, never "clear".
fn spent_reach(body: &Body, b: &FixtureBox, found: Option<f64>) -> Option<f64> {
    let reach = ordered_box(b)
        .zip(body.continuous_bounds())
        .map(|([_, _, bz], (lo, hi))| hi.z.min(bz.1) - lo.z.max(bz.0))
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(f64::MIN_POSITIVE);
    Some(found.map_or(reach, |f| f.max(reach)))
}
