//! #7882: the parts of the stated-tab law that a whole contour reaches only
//! by a rare shape - two tabs whose windows grew into one, a ring fitted
//! alone - read on a plain ring.

use super::*;
use crate::path_picks::{PathPick, PathPicks};

fn ring() -> Ring {
    Ring::new(vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 40.0), Point2::new(0.0, 40.0)])
}

fn params(at: &[(f64, f64)]) -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -6.0,
        stepdown: 3.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: super::super::contour_params::Side::Outside,
        lead: super::super::contour_params::Lead::None,
        tolerance: 0.01,
        tab_count: at.len() as u32,
        tab_width: 4.0,
        tab_height: 1.0,
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: PathPicks { start: Vec::new(), exit: Vec::new(), tabs: at.iter().map(|&(x, y)| PathPick::xy(Point2::new(x, y))).collect() },
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn two_tabs_in_one_grown_window_are_named() {
    // One window from 5 to 25 holds both anchors: the keep is the rest.
    let why = merged(&ring(), &[(25.0, 165.0)], &[(0, 10.0), (1, 20.0)]).expect("named");
    assert!(why.contains("tab 1 and tab 2 grow into one tab"), "{why}");
    // Two windows, one anchor each: nothing to name.
    assert_eq!(merged(&ring(), &[(15.0, 18.0), (25.0, 165.0)], &[(0, 10.0), (1, 20.0)]), None);
}

#[test]
fn each_position_goes_to_its_nearest_ring_within_reach() {
    let inner = Ring::new(vec![Point2::new(10.0, 10.0), Point2::new(30.0, 10.0), Point2::new(30.0, 30.0), Point2::new(10.0, 30.0)]);
    let p = params(&[(20.0, 1.0), (20.0, 11.0), (20.0, 20.0)]);
    let at = assign(&[ring(), inner], &p);
    assert_eq!(at[0], vec![(0, 20.0)]);
    assert_eq!(at[1].len(), 1);
    assert_eq!(at[1][0].0, 1);
    // (20, 20) is 10 mm from the inner ring, past the reach: on no ring.
    assert!(reach(&p) < 10.0);
}

#[test]
fn a_ring_fitted_alone_with_stated_tabs_stands_whole_under_the_tab_top() {
    // `fit_tabs` is the count law; with stated positions it is reached only
    // outside a band fit, and keeps nothing rather than guess.
    let p = params(&[(20.0, 0.0)]);
    let region = crate::geo2d::Region::new(vec![crate::geo2d::Loop::new(ring().pts.clone()).unwrap()]).unwrap();
    let legal = Legal { region: &region, inside: false, air_left: Some(true) };
    let fit = fit_tabs(&ring(), &p, false, &legal);
    assert!(fit.keeps.is_empty());
    assert!(fit.notes[0].contains("fitted with every ring of the band"), "{:?}", fit.notes);
}
