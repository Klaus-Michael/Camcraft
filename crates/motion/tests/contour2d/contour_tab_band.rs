//! Whole-model 2D Contour tabs across a band boundary (#2562): each band of
//! a whole-model contour (#2460) places tab windows on its own ring. A band
//! boundary inside the tab height (a shoulder that grows the outline less
//! than one tool diameter, so the two rings' kerfs overlap) must not cut the
//! tab short: the upper band's ring cuts the tabbed levels above the
//! shoulder, and where its kerf crosses the lower ring's tab the tab is cut.
//! Measured from the posted feed moves: for each core point of a tab window
//! of the outermost (holding) ring at the bottom, the lowest level whose pass
//! comes within the tool radius of it.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, contour_whole, tab_bridge).
//!
//! Provenance: our own extruded manifold test mesh; no vendor material.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_whole_bodies};
use camcraft_motion::path_picks::{PathPick, PathPicks};

const D: f64 = 6.0;
const R: f64 = D / 2.0;
const BOTTOM: f64 = -8.0;
const SHOULDER: f64 = -7.0;

type Rect = [(f64, f64); 4];

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Rect {
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

fn region(r: &Rect) -> Region {
    Region::new(vec![Loop::new(r.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

fn walls(f: &mut Vec<Triangle>, r: &Rect, z0: f64, z1: f64) {
    for k in 0..4 {
        let (a, b) = (r[k], r[(k + 1) % 4]);
        let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
        f.push(Triangle::new(p(a, z0), p(b, z0), p(b, z1)));
        f.push(Triangle::new(p(a, z0), p(b, z1), p(a, z1)));
    }
}

/// A block `upper` from the shoulder up to Z 0 on a plate `lower` from the
/// bottom to the shoulder; `lower` holds `upper` strictly inside it.
fn shoulder_part(upper: &Rect, lower: &Rect) -> Vec<Triangle> {
    let mut f = Vec::new();
    let p = |q: (f64, f64), z: f64| Point3::new(q.0, q.1, z);
    f.push(Triangle::new(p(upper[0], 0.0), p(upper[1], 0.0), p(upper[2], 0.0)));
    f.push(Triangle::new(p(upper[0], 0.0), p(upper[2], 0.0), p(upper[3], 0.0)));
    walls(&mut f, upper, SHOULDER, 0.0);
    for k in 0..4 {
        let n = (k + 1) % 4;
        f.push(Triangle::new(p(lower[k], SHOULDER), p(lower[n], SHOULDER), p(upper[n], SHOULDER)));
        f.push(Triangle::new(p(lower[k], SHOULDER), p(upper[n], SHOULDER), p(upper[k], SHOULDER)));
    }
    walls(&mut f, lower, BOTTOM, SHOULDER);
    f.push(Triangle::new(p(lower[0], BOTTOM), p(lower[2], BOTTOM), p(lower[1], BOTTOM)));
    f.push(Triangle::new(p(lower[0], BOTTOM), p(lower[3], BOTTOM), p(lower[2], BOTTOM)));
    f
}

fn params(tab_height: f64) -> ContourParams {
    ContourParams {
        tool_diameter: D,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: BOTTOM,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 3,
        tab_width: 5.0,
        tab_height,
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

fn seg_dist(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let ll = dx * dx + dy * dy;
    let t = if ll > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / ll).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - (a.x + t * dx)).hypot(p.y - (a.y + t * dy))
}

/// Each feed move that stays at one height: its height and its chords.
fn passes(t: &Toolpath) -> Vec<(f64, Vec<(Point2, Point2)>)> {
    t.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-12)
        .map(|m| (m.to.z, m.chords(0.001)))
        .collect()
}

/// The nearest pass at `z` to `q`.
fn near_at(ps: &[(f64, Vec<(Point2, Point2)>)], q: Point2, z: f64) -> f64 {
    ps.iter()
        .filter(|(pz, _)| (pz - z).abs() < 1e-9)
        .flat_map(|(_, ch)| ch.iter().map(move |&(a, b)| seg_dist(q, a, b)))
        .fold(f64::INFINITY, f64::min)
}

/// The tab heights over the straight sides of the ring around `lower` (the
/// holding ring at the bottom): at each point of that ring that no bottom
/// pass comes within the tool radius of (a tab's core), the lowest level
/// whose pass does, less the bottom.
fn tab_heights(t: &Toolpath, lower: &Rect) -> Vec<(Point2, f64)> {
    let ps = passes(t);
    let mut zs: Vec<f64> = ps.iter().map(|(z, _)| *z).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let (x0, y0, x1, y1) = (lower[0].0, lower[0].1, lower[2].0, lower[2].1);
    let mut out = Vec::new();
    for k in 0..=400 {
        let f = f64::from(k) / 400.0;
        let (sx, sy) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
        for q in [Point2::new(sx, y0 - R), Point2::new(x1 + R, sy), Point2::new(sx, y1 + R), Point2::new(x0 - R, sy)] {
            if near_at(&ps, q, BOTTOM) < R - 1e-6 {
                continue;
            }
            let top = zs.iter().copied().rfind(|&z| near_at(&ps, q, z) < R - 1e-6);
            out.push((q, top.map_or(f64::INFINITY, |z| z - BOTTOM)));
        }
    }
    out
}

fn assert_full_tabs(upper: &Rect, lower: &Rect, tab_height: f64, p: &ContourParams) -> Toolpath {
    let t = contour_whole_bodies(&region(upper), &shoulder_part(upper, lower), &[], p).unwrap();
    let hs = tab_heights(&t, lower);
    assert!(hs.len() >= 6, "the holding ring has tab cores at the bottom: {hs:?}\n{:?}", t.notes);
    let short: Vec<_> = hs.iter().filter(|(_, h)| (h - tab_height).abs() > 1e-9).collect();
    assert!(short.is_empty(), "tabs shorter than {tab_height}: {short:?}\nnotes {:?}", t.notes);
    t
}

/// The part of the first pin: a 40 x 20 block on a plate that grows
/// 1 mm on three sides and 4 mm on +X, both under the tool diameter.
fn first() -> (Rect, Rect) {
    (rect(0.0, 0.0, 40.0, 20.0), rect(-1.0, -1.0, 44.0, 21.0))
}

#[test]
fn a_band_boundary_inside_the_tab_height_keeps_the_tab_height() {
    // On main the block's ring cut the tabbed levels above the shoulder
    // through the plate ring's tab near (20, -4): that tab was 1 mm tall.
    let (u, l) = first();
    let t = assert_full_tabs(&u, &l, 2.5, &params(2.5));
    assert!(!t.notes.iter().any(|n| n.starts_with("tabs:")), "the windows line up with no note: {:?}", t.notes);
}

#[test]
fn a_uniform_shoulder_inside_the_tab_height_keeps_the_tab_height() {
    assert_full_tabs(&rect(0.0, 0.0, 40.0, 20.0), &rect(-1.0, -1.0, 41.0, 21.0), 2.5, &params(2.5));
}

#[test]
fn arc_leads_keep_off_the_tab_of_the_band_below() {
    // The lead arcs at the new keep ends swing toward the tab: they keep
    // off it too.
    let (u, l) = first();
    assert_full_tabs(&u, &l, 2.5, &ContourParams { lead: Lead::Arc { radius: 2.0 }, ..params(2.5) });
}

#[test]
fn a_shoulder_wider_than_the_tool_keeps_the_tab_height() {
    // The rings are a tool diameter and more apart: nothing to line up.
    let (u, l) = (rect(0.0, 0.0, 40.0, 20.0), rect(-7.0, -7.0, 47.0, 27.0));
    let t = assert_full_tabs(&u, &l, 2.5, &params(2.5));
    assert!(!t.notes.iter().any(|n| n.starts_with("tabs:")), "{:?}", t.notes);
}

#[test]
fn a_loop_that_cannot_keep_off_the_tabs_below_stands_whole_by_name() {
    // A 12 x 12 block, four tabs: the windows the block's ring needs
    // around the plate's tabs cover all of it. It cuts nothing at the
    // tabbed levels, says so, and the plate's tabs keep their height.
    let (u, l) = (rect(0.0, 0.0, 12.0, 12.0), rect(-1.0, -1.0, 13.0, 13.0));
    let t = assert_full_tabs(&u, &l, 2.5, &ContourParams { tab_count: 4, ..params(2.5) });
    assert!(
        t.notes.iter().any(|n| n.starts_with("tabs: 4 tabs of 5.000 mm - every cut of this loop at the tabbed levels runs into the tab of the band below")),
        "{:?}",
        t.notes
    );
}

#[test]
fn a_start_point_beside_a_tab_below_is_moved_by_name() {
    // The pick on the block's ring is beside the plate's tab near (20, -4).
    let (u, l) = first();
    let pick = PathPicks { start: vec![PathPick::xy(Point2::new(20.5, -3.0))], exit: Vec::new(), tabs: Vec::new() };
    let t = assert_full_tabs(&u, &l, 2.5, &ContourParams { picks: pick, ..params(2.5) });
    assert!(
        t.notes.iter().any(|n| n.starts_with("tabs: the start point (20.500, -3.000) is beside a tab of the band below")),
        "{:?}",
        t.notes
    );
}
