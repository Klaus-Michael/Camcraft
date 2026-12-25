//! Box-vs-carried-stock sub-pitch boundary scan, split from
//! `carried_boundary_scan.rs` by the 400-line law (#1580, #7363).
//! Provenance: adaptive k-d bisection pairing continuous stock
//! classification against fixture box AABBs.

use super::super::carried_scan_work::{SCAN_WORK_BUDGET, ScanWork};
use super::super::carry::Body;
use super::super::carry_boundary::RegionStock;
use super::{HISTORY_BUDGET, choose_split_x, ordered_box, overlap, spent_reach, take_max};
use crate::fixture::{FIXTURE_HIT_TOL, FixtureBox};

const BOX_LEAF_EPS: f64 = 1e-3;

fn sample_box_tile(
    body: &Body,
    [x, y, z]: [(f64, f64); 3],
    tol: f64,
    conservative_err: bool,
    worst: &mut Option<f64>,
    work: &mut ScanWork,
) {
    if !work.pay_points(body, x, y, tol, 5) {
        return; // spent: the caller reads `work`, never this tile as clear
    }
    let (cx, cy) = ((x.0 + x.1) * 0.5, (y.0 + y.1) * 0.5);
    for (px, py) in [(cx, cy), (x.0, y.0), (x.1, y.0), (x.0, y.1), (x.1, y.1)] {
        match body.eroded_spans_at(px, py, tol) {
            Ok(spans) => {
                let d = overlap(&spans, z.0, z.1);
                if d > tol {
                    take_max(worst, d);
                }
            }
            Err(_) if conservative_err => {
                take_max(worst, z.1 - z.0);
                return;
            }
            Err(_) => {}
        }
    }
}

fn resolve_box_tile(
    body: &Body,
    bounds: [(f64, f64); 3],
    tol: f64,
    prefer_x: bool,
    budget: &mut u64,
    worst: &mut Option<f64>,
    work: &mut ScanWork,
) {
    let [x, y, z] = bounds;
    // The settled verdict (law of `carried_boundary_scan`).
    if worst.is_some_and(|w| w > tol) {
        return;
    }
    let span_z = z.1 - z.0;
    if !(span_z.is_finite() && span_z > tol)
        || worst.is_some_and(|w| span_z <= w)
        || !work.pay_region(body, x, y, tol)
    {
        return;
    }
    match body.classify_region(x, y, z, tol, tol, budget) {
        RegionStock::Empty => {}
        RegionStock::Unread(reach) => {
            if reach > tol {
                take_max(worst, reach);
            }
        }
        RegionStock::Full(spans) => {
            let d = overlap(&spans, z.0, z.1);
            if d > tol {
                take_max(worst, d);
            }
        }
        RegionStock::Mixed(max_reach, z_tight) => {
            if !(max_reach.is_finite() && max_reach > tol) || worst.is_some_and(|w| max_reach <= w)
            {
                return;
            }
            let z = (z.0.max(z_tight.0), z.1.min(z_tight.1));
            let at_leaf = x.1 - x.0 <= BOX_LEAF_EPS && y.1 - y.0 <= BOX_LEAF_EPS;
            sample_box_tile(body, [x, y, z], tol, at_leaf, worst, work);
            if at_leaf || worst.is_some_and(|w| w >= max_reach - 1e-12) {
                return;
            }
            if choose_split_x(x, y, BOX_LEAF_EPS, prefer_x) {
                let mid = (x.0 + x.1) * 0.5;
                resolve_box_tile(body, [(x.0, mid), y, z], tol, false, budget, worst, work);
                resolve_box_tile(body, [(mid, x.1), y, z], tol, false, budget, worst, work);
            } else {
                let mid = (y.0 + y.1) * 0.5;
                resolve_box_tile(body, [x, (y.0, mid), z], tol, true, budget, worst, work);
                resolve_box_tile(body, [x, (mid, y.1), z], tol, true, budget, worst, work);
            }
        }
    }
}

/// Refine a box-vs-carried-stock check over sub-pitch boundaries when
/// continuous history is retained. With its own [`SCAN_WORK_BUDGET`]; a
/// spent budget answers the box's whole reach into the stock (#7147).
/// Stops at the settled verdict (law of `carried_boundary_scan`).
#[must_use]
pub fn boundary_box_penetration(body: &Body, b: &FixtureBox, worst: Option<f64>) -> Option<f64> {
    let mut work = ScanWork::new(SCAN_WORK_BUDGET);
    let found = boundary_box_penetration_within(body, b, worst, &mut work);
    if work.spent() {
        spent_reach(body, b, found)
    } else {
        found
    }
}

/// [`boundary_box_penetration`] paid from `work`, shared by every scan of
/// one gate run (#7147). When `work` is spent the answer is NOT a verdict:
/// the caller reads [`ScanWork::spent`] and holds the post.
#[must_use]
pub fn boundary_box_penetration_within(
    body: &Body,
    b: &FixtureBox,
    mut worst: Option<f64>,
    work: &mut ScanWork,
) -> Option<f64> {
    let Some([bx, by, bz]) = ordered_box(b) else {
        return worst;
    };
    let Some((hlo, hhi)) = body.continuous_bounds() else {
        return worst;
    };
    let tol = FIXTURE_HIT_TOL;
    let z_keep = (hlo.z.max(bz.0), hhi.z.min(bz.1));
    let max_z = z_keep.1 - z_keep.0;
    if !(max_z.is_finite() && max_z > tol) || worst.is_some_and(|w| max_z <= w) {
        return worst;
    }
    let fx = if bx.1 - bx.0 > 2.0 * tol {
        (bx.0 + tol, bx.1 - tol)
    } else {
        ((bx.0 + bx.1) * 0.5, (bx.0 + bx.1) * 0.5)
    };
    let fy = if by.1 - by.0 > 2.0 * tol {
        (by.0 + tol, by.1 - tol)
    } else {
        ((by.0 + by.1) * 0.5, (by.0 + by.1) * 0.5)
    };
    let (qx0, qx1) = (fx.0.max(hlo.x + tol), fx.1.min(hhi.x - tol));
    let (qy0, qy1) = (fy.0.max(hlo.y + tol), fy.1.min(hhi.y - tol));
    if qx0 > qx1 || qy0 > qy1 {
        return worst;
    }
    let mut budget = HISTORY_BUDGET;
    resolve_box_tile(
        body,
        [(qx0, qx1), (qy0, qy1), z_keep],
        tol,
        qx1 - qx0 >= qy1 - qy0,
        &mut budget,
        &mut worst,
        work,
    );
    worst
}
