//! 2D Contour tab height against the cut depth (#5978): a tab taller than
//! top minus bottom is refused by name, so no tab hop can rise above the
//! clearance plane. A tab that fits in the cut keeps its path.
//! Provenance: our own tab law (`contour_params`); no vendor material.
//!
//! Gate map (M4.4): covers camcraft_motion::machining2d (contour, contour_params).

use camcraft_motion::cl::Toolpath;
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const SIDE: f64 = 40.0;

fn square() -> Region {
    let pts = [(0.0, 0.0), (SIDE, 0.0), (SIDE, SIDE), (0.0, SIDE)];
    Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()]).unwrap()
}

/// Top 0, clearance 10, 2 tabs: the issue's values, with the depth and the
/// tab height open.
fn params(bottom_z: f64, tab_height: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 0.1,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z,
        stepdown: 2.5,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 2,
        tab_width: 5.0,
        tab_height,
        entry: Entry3D::Plunge,
        helix_radius: 0.05,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn highest(t: &Toolpath) -> f64 {
    t.moves.iter().flat_map(|m| [m.from.z, m.to.z]).fold(f64::NEG_INFINITY, f64::max)
}

fn refusal(p: &ContourParams) -> String {
    contour(&square(), p).map(|t| highest(&t)).expect_err("a path was made").to_string()
}

/// The issue's input: top 0, bottom 0, 2 tabs of 14.7, clearance 10. The
/// path rose to z 14.7 before.
#[test]
fn the_issue_input_is_refused_by_name() {
    let why = refusal(&params(0.0, 14.7));
    assert!(why.contains("tab height 14.7 mm is more than the cut depth 0 mm"), "{why}");
}

#[test]
fn a_tab_taller_than_a_real_depth_is_refused_by_name() {
    for tab in [5.001, 14.7] {
        let why = refusal(&params(-5.0, tab));
        assert!(why.contains(&format!("tab height {tab} mm is more than the cut depth 5 mm")), "{why}");
    }
}

/// A tab as tall as the cut is legal, and rounding in top minus bottom
/// (0.3 - 0.1 is under 0.2) does not refuse it.
#[test]
fn a_tab_as_tall_as_the_cut_is_cut() {
    contour(&square(), &params(-5.0, 5.0)).unwrap();
    let mut p = params(0.1, 0.2);
    p.top_z = 0.3;
    contour(&square(), &p).unwrap();
}

/// With no tabs the tab height is not read.
#[test]
fn a_tab_height_without_tabs_is_not_read() {
    let mut p = params(-5.0, 14.7);
    p.tab_count = 0;
    contour(&square(), &p).unwrap();
}

#[test]
fn no_tabbed_path_rises_above_the_clearance_plane() {
    for clearance in [0.0, 3.0, 10.0] {
        for retract in [0.0, 2.0, 50.0] {
            for tab in [0.5, 2.0, 5.0] {
                let mut p = params(-5.0, tab);
                p.clearance_z = clearance;
                p.retract_z = retract;
                let t = contour(&square(), &p).unwrap();
                assert!(
                    highest(&t) <= clearance,
                    "z {} above clearance {clearance} (retract {retract}, tab {tab})",
                    highest(&t)
                );
            }
        }
    }
}

/// A tab inside the cut keeps its path: the same planes, with the hops at
/// the retract plane and a whole ring at the tab top.
#[test]
fn a_tab_inside_the_cut_keeps_its_planes() {
    let t = contour(&square(), &params(-5.0, 2.0)).unwrap();
    let mut zs: Vec<f64> = t.moves.iter().flat_map(|m| [m.from.z, m.to.z]).collect();
    zs.sort_by(|a, b| b.total_cmp(a));
    zs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // #7117: the ride over the tab stands just above the tab top.
    assert_eq!(zs, [10.0, 2.0, -2.5, -3.0 + camcraft_motion::machining2d::TAB_RIDE_LIFT, -3.0, -5.0]);
}
