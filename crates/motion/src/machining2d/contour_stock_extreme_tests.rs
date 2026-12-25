//! Pin of #5979: a very large but accepted stock to leave on a small region
//! returns in bounded time. Generation refuses a stock to leave past
//! `MAX_STOCK_TO_LEAVE_MM` before it offsets.
//!
//! Provenance: our own regression for a fuzz finding; no outside source.

use crate::geo2d::{Loop, Point2, Region};
use crate::machining2d::{contour, ContourParams, Lead, Side, MAX_STOCK_TO_LEAVE_MM};

fn params(stock_to_leave: f64) -> ContourParams {
    ContourParams {
        tool_diameter: 0.1,
        stock_to_leave,
        clearance_z: 20.0,
        retract_z: 15.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.001,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: crate::entry::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: crate::path_picks::PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn small_square() -> Region {
    let l = Loop::new(vec![
        Point2::new(0.0, 0.0),
        Point2::new(0.25, 0.0),
        Point2::new(0.25, 0.25),
        Point2::new(0.0, 0.25),
    ]);
    l.and_then(|l| Region::new(vec![l])).expect("square")
}

#[test]
fn a_stock_to_leave_past_the_bound_is_refused_before_generation() {
    let region = small_square();
    let t = std::time::Instant::now();
    let err = contour(&region, &params(1.0e9)).expect_err("1e9 must refuse, not hang");
    assert!(t.elapsed() < std::time::Duration::from_secs(5), "took {:?}", t.elapsed());
    let msg = err.to_string();
    assert!(msg.contains("stock_to_leave must be at most 1000 mm"), "{msg}");
}

#[test]
fn a_large_accepted_stock_to_leave_returns_in_bounded_time() {
    let region = small_square();
    let p = params(MAX_STOCK_TO_LEAVE_MM);
    let t = std::time::Instant::now();
    let _ = contour(&region, &p); // Ok or a clean Err; it must return.
    assert!(t.elapsed() < std::time::Duration::from_secs(5), "took {:?}", t.elapsed());
}
