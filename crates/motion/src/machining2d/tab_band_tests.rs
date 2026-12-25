//! Pins of `tab_band` (#2562) that the whole-model suite cannot reach: a
//! ring whose cuts do not keep off a tab below within the rounds of growth.

use super::*;
use crate::geo2d::Region;
use crate::machining2d::contour::prepare_band;
use crate::machining2d::contour_params::Lead;
use crate::machining3d::Entry3D;

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: 2.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 1.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        // A linear lead runs on along the ring's own line, back into the
        // window: the first window is never wide enough.
        lead: Lead::Linear { length: 5.0 },
        tolerance: 0.01,
        tab_count: 1,
        tab_width: 5.0,
        tab_height: 2.5,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// The ring around a 40 x 20 block (its bottom side at Y -3), a whole
/// keep, and a tab core below it at Y -4 (one 2 mm wider band below).
fn setup(p: &ContourParams) -> (PreparedBand, Vec<Vec<Point2>>) {
    let pts = [(0.0, 0.0), (40.0, 0.0), (40.0, 20.0), (0.0, 20.0)];
    let block = Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("region");
    let band = prepare_band(&block, p).expect("band");
    (band, vec![vec![Point2::new(18.0, -4.0), Point2::new(23.0, -4.0)]])
}

#[test]
fn a_ring_that_never_keeps_off_stands_whole_by_name() {
    let p = params();
    let (band, cores) = setup(&p);
    let legal = legal_of(&band, &p);
    let ring = &seated(&band.loops, None, &p, &legal)[0];
    let mut fit = TabFit { keeps: vec![(0.0, ring.len)], notes: Vec::new() };
    keep_off_in(ring, &mut fit, &cores, false, &p, &legal, 1);
    assert!(fit.keeps.is_empty(), "{:?}", fit.keeps);
    assert!(
        fit.notes.iter().any(|n| n.starts_with("tabs: 1 tabs of 5.000 mm - this loop's cuts cannot keep a tool diameter off the tab of the band below near (")),
        "{:?}",
        fit.notes
    );
}

#[test]
fn the_windows_grow_until_the_leads_keep_off() {
    let p = params();
    let (band, cores) = setup(&p);
    let legal = legal_of(&band, &p);
    let ring = &seated(&band.loops, None, &p, &legal)[0];
    let mut fit = TabFit { keeps: vec![(0.0, ring.len)], notes: Vec::new() };
    keep_off(ring, &mut fit, &cores, false, &p, &legal);
    assert!(fit.notes.is_empty(), "{:?}", fit.notes);
    let gap = nearest(ring, &fit.keeps, &cores, &p, &legal).expect("cuts");
    assert!(gap.0 >= p.tool_diameter - SLACK, "{gap:?} {:?}", fit.keeps);
    // One round is not enough here: the first window's leads reach in.
    let mut first = TabFit { keeps: vec![(0.0, ring.len)], notes: Vec::new() };
    let forced = near_cores(ring, &cores, p.tool_diameter);
    first.keeps = ring.keeps_from_windows(&forced);
    let g0 = nearest(ring, &first.keeps, &cores, &p, &legal).expect("cuts");
    assert!(g0.0 < p.tool_diameter - SLACK, "the first window already keeps off: {g0:?}");
}
