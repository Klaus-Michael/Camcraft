//! 2D Contour tabs ride over (#7117): on the tabbed level of a closed
//! Outside contour the pass lifts to the tab top at each tab, follows the
//! ring over the tab and comes down after it, on the same pass - no retract
//! above the tab top, no new lead-in and plunge for each tab, and each tab
//! is the asked width (its narrowest neck, the documented measure).
//!
//! Provenance: our own tests over the reporter's boss outline (#7117) and
//! general CAM tab practice; no vendor material consulted.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, contour_tab_ride, tab_bridge).

use std::f64::consts::{FRAC_PI_2, PI};

use crate::common;

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, TAB_RIDE_LIFT, contour};
use common::tab_neck::tab_necks;

const D: f64 = 6.35;
const W: f64 = 6.35;
const TAB_H: f64 = 1.27;
const BOTTOM: f64 = -10.16;
const TAB_TOP: f64 = BOTTOM + TAB_H;
/// The height of the ride over a tab: just above the cut tab top.
const RIDE: f64 = TAB_TOP + TAB_RIDE_LIFT;
const EPS: f64 = 1e-6;

/// The reporter's boss: 91.44 x 66.04 mm, R6.35 corners.
fn boss() -> Region {
    let (hx, hy, r) = (45.72, 33.02, 6.35);
    let mut pts = Vec::new();
    let corners = [(hx - r, hy - r, 0.0), (-(hx - r), hy - r, FRAC_PI_2), (-(hx - r), -(hy - r), PI), (hx - r, -(hy - r), 3.0 * FRAC_PI_2)];
    for (cx, cy, a0) in corners {
        for i in 0..=16 {
            let a = a0 + FRAC_PI_2 * (i as f64 / 16.0);
            pts.push(Point2::new(cx + r * a.cos(), cy + r * a.sin()));
        }
    }
    Region::new(vec![Loop::new(pts).expect("boss loop")]).expect("boss")
}

fn params(lead: Lead) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 5.0,
        top_z: 0.0,
        bottom_z: BOTTOM,
        stepdown: 2.54,
        feed: 1223.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead,
        tolerance: 0.01,
        tab_count: 2,
        tab_width: W,
        tab_height: TAB_H,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn leads() -> [Lead; 3] {
    [Lead::None, Lead::Arc { radius: 3.175 }, Lead::Linear { length: 3.175 }]
}

fn generate(lead: Lead) -> Toolpath {
    contour(&boss(), &params(lead)).expect("the tabbed boss contour generates")
}

/// The moves from the first arrival at the floor to the last move on it.
fn floor_span(t: &Toolpath) -> &[Move] {
    let first = t.moves.iter().position(|m| (m.to.z - BOTTOM).abs() < EPS).expect("the path reaches the floor");
    let last = t.moves.iter().rposition(|m| (m.from.z - BOTTOM).abs() < EPS && (m.to.z - BOTTOM).abs() < EPS).expect("the floor is cut");
    &t.moves[first..=last]
}

#[test]
fn the_tabbed_level_never_rises_above_the_tab_top() {
    for lead in leads() {
        let t = generate(lead);
        for m in floor_span(&t) {
            assert!(
                m.to.z <= RIDE + EPS && m.kind != MoveKind::Rapid,
                "{lead:?}: the floor pass leaves the tab top or rapids: {:?} {:?} -> {:?}",
                m.kind,
                m.from,
                m.to
            );
        }
    }
}

#[test]
fn the_tabbed_level_comes_down_once_after_each_tab() {
    // The level's entry, then one descent after each tab it rides over:
    // the two cuts of the level are linked over one tab, the other holds
    // the level's lead-in and lead-out. No lead-in and pecks for each tab.
    for lead in leads() {
        let t = generate(lead);
        let downs = floor_span(&t).iter().filter(|m| m.to.z < m.from.z - EPS).count();
        assert_eq!(downs, 2, "{lead:?}: the entry and one descent after the ridden tab");
    }
}

/// The distance from `q` to the moves that ride over a tab on the floor
/// pass.
fn to_ride(t: &Toolpath, q: Point2) -> f64 {
    let at_top = |m: &&Move| m.kind == MoveKind::Feed && (m.from.z - RIDE).abs() < EPS && (m.to.z - RIDE).abs() < EPS;
    let segs = floor_span(t).iter().filter(at_top).flat_map(|m| m.segments3(0.01));
    segs.map(|(a, b)| seg_dist(q, Point2::new(a.x, a.y), Point2::new(b.x, b.y))).fold(f64::INFINITY, f64::min)
}

fn seg_dist(q: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let s = if ll > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - (a.x + s * dx)).hypot(q.y - (a.y + s * dy))
}

#[test]
fn each_tab_is_at_least_the_asked_width_and_a_ridden_one_is_that_width() {
    // The width is the narrowest neck of the tab (#2480, `ring::tab_window`).
    // A ridden tab grows only where the ring turns, not for leads. The tab
    // that holds the level's leads keeps the growth that they need.
    for lead in leads() {
        let t = generate(lead);
        // A patch that joins nothing (width 0) is stock beside the kerf
        // that a lead of a level above swept, not a tab.
        let read = tab_necks(&boss(), &t, D, TAB_TOP, 0.1).expect("the neck meter reads the path");
        let necks: Vec<_> = read.into_iter().filter(|n| n.width > 0.0).collect();
        assert_eq!(necks.len(), 2, "{lead:?}: two tabs, got {necks:?}");
        let ridden: Vec<_> = necks.iter().filter(|n| to_ride(&t, n.at) <= D).collect();
        assert_eq!(ridden.len(), 1, "{lead:?}: one ridden tab, got {necks:?}");
        for n in &necks {
            assert!(n.width >= W - 0.3, "{lead:?}: the tab at ({:.2}, {:.2}) is {:.2} mm, asked {W}", n.at.x, n.at.y, n.width);
        }
        for n in ridden {
            assert!(n.width <= W + 0.5, "{lead:?}: the ridden tab at ({:.2}, {:.2}) is {:.2} mm, asked {W}", n.at.x, n.at.y, n.width);
        }
    }
}

