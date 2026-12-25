//! Pins of the source-end start pick of an open run (#1473): the image
//! frame comes from the ride (the run's own line, or its offset), a start
//! that two ends both own is refused by name, and the image test holds at
//! machine-table coordinates far from the origin.

use super::*;
use super::super::contour_run_side::contour_open_run;
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::machining2d::{Lead, Side};
use crate::path_picks::PathPick;

fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 10.0,
        stock_to_leave: 0.0,
        clearance_z: 20.0,
        retract_z: 15.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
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

fn plunge(path: &Toolpath) -> Point2 {
    let m = path.moves.iter().find(|m| m.kind == MoveKind::Plunge).expect("plunge");
    Point2::new(m.to.x, m.to.y)
}

/// A U whose two ends stand `gap` mm apart, legs 20 mm long.
fn u_run(gap: f64) -> Vec<Point2> {
    vec![Point2::new(0.0, 0.0), Point2::new(0.0, -20.0), Point2::new(gap, -20.0), Point2::new(gap, 0.0)]
}

#[test]
fn a_centre_ride_takes_its_own_end_when_the_other_end_is_one_offset_away() {
    // 10 mm tool, ends 5 mm apart: the other end moved one radius along
    // its leg normal lands on this end. A centre ride reads no offset.
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let automatic = contour_open_run(&u_run(5.0), &p, &|_| Ok(None)).expect("centre ride");
        let start = plunge(&automatic);
        let run = u_run(5.0);
        let (natural, other) = if dist(start, run[0]) < 1e-9 { (run[0], run[3]) } else { (run[3], run[0]) };
        assert!(dist(start, natural) < 1e-9, "{start:?}");
        p.picks.start = vec![PathPick::xy(natural)];
        let picked = contour_open_run(&u_run(5.0), &p, &|_| Ok(None)).expect("the exact start of a centre ride");
        assert_eq!(picked.moves, automatic.moves);
        p.picks.start = vec![PathPick::xy(other)];
        let e = contour_open_run(&u_run(5.0), &p, &|_| Ok(None)).expect_err("the other end").to_string();
        assert!(e.contains("pick that end or clear the start point"), "{e}");
    }
}

#[test]
fn a_start_that_two_source_ends_both_own_is_refused() {
    // Ends 10 mm apart, offset 5 mm inward: the two ends' images meet at
    // (5, 0). The source end of that start is not proved.
    let source = u_run(10.0);
    let ride = vec![Point2::new(5.0, 0.0), Point2::new(5.0, -15.0), Point2::new(5.0, 0.0)];
    let mut p = params();
    for q in [source[0], source[3]] {
        p.picks.start = vec![PathPick::xy(q)];
        let e = source_start(&source, &ride, 5.0, &p).expect_err("two owners").to_string();
        assert!(e.contains("no proved source endpoint mapping"), "{e}");
    }
}

#[test]
fn a_source_pick_far_from_the_origin_is_taken() {
    // A part edge at Y = 999,999 mm: the cutter starts at Y = 1,000,004 mm.
    const Y: f64 = 999_999.0;
    let block = |_z: f64| -> Result<Option<Region>, GenError> {
        let l = Loop::new(vec![
            Point2::new(-20.0, Y - 40.0),
            Point2::new(20.0, Y - 40.0),
            Point2::new(20.0, Y),
            Point2::new(-20.0, Y),
        ])?;
        Ok(Some(Region::new(vec![l])?))
    };
    let run = [Point2::new(-20.0, Y), Point2::new(20.0, Y)];
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let automatic = contour_open_run(&run, &p, &block).expect("automatic");
        let start = plunge(&automatic);
        let natural = if (start.x - run[0].x).abs() < 1e-6 { run[0] } else { run[1] };
        p.picks.start = vec![PathPick::xy(natural)];
        let picked = contour_open_run(&run, &p, &block).expect("the natural source end far from the origin");
        assert_eq!(picked.moves, automatic.moves);
    }
}
