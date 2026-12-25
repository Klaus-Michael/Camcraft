//! Pins of the open-run air side (#1777): an open edge of a part is cut
//! one tool radius off it on the side without material, and a run with
//! no clear air side is refused by name.

use super::*;
use super::super::contour_chain::contour_along_chain;
use crate::cl::MoveKind;
use crate::geo2d::Loop;
use crate::machining2d::{Lead, Side};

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
        blend_turns: false, blend_radius: None,
        links: crate::links::Links::PLANAR,
        picks: crate::path_picks::PathPicks::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)])
        .expect("rect")
}

/// A 40 x 40 block centred at the origin, the same at every height.
fn block(_z: f64) -> Result<Option<Region>, GenError> {
    Ok(Some(Region::new(vec![rect(-20.0, -20.0, 20.0, 20.0)])?))
}

fn north() -> Vec<Point2> {
    vec![Point2::new(-20.0, 20.0), Point2::new(20.0, 20.0)]
}

fn feeds(path: &Toolpath) -> Vec<crate::geometry::Point3> {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| m.to).collect()
}

fn plunges(path: &Toolpath) -> Vec<crate::geometry::Point3> {
    path.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to).collect()
}

#[test]
fn an_open_chain_accepts_a_start_pick_at_its_natural_end() {
    let run = [Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)];
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let automatic = contour_along_chain(&run, &p).expect("automatic chain");
        let start = if climb { run[0] } else { run[1] };
        p.picks.start = vec![crate::path_picks::PathPick::xy(start)];
        let picked = contour_along_chain(&run, &p).expect("natural end is a valid start");
        assert_eq!(picked.moves, automatic.moves, "pick preserves the natural cut and climb");
    }
}

#[test]
fn a_natural_end_pick_keeps_the_lead_on_every_level() {
    let run = [Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)];
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        p.lead = Lead::Perpendicular { length: 3.0 };
        let automatic = contour_along_chain(&run, &p).expect("automatic lead");
        let start = if climb { run[0] } else { run[1] };
        p.picks.start = vec![crate::path_picks::PathPick::xy(start)];
        let picked = contour_along_chain(&run, &p).expect("picked lead");
        assert_eq!(picked.moves, automatic.moves);
        for z in p.levels().expect("levels") {
            assert!(picked.moves.iter().any(|m| m.kind == MoveKind::Feed
                && m.to.x == start.x && m.to.y == start.y && m.to.z == z
                && (m.from.x != start.x || m.from.y != start.y)), "lead lands at {start:?}, z={z}");
        }
    }
}

#[test]
fn an_open_chain_refuses_starts_other_than_its_exact_natural_end() {
    let run = [Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)];
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let (start, wrong_end) = if climb { (run[0], run[1]) } else { (run[1], run[0]) };
        for q in [wrong_end, Point2::new(10.0, 0.0), Point2::new(start.x, 1e-12)] {
            p.picks.start = vec![crate::path_picks::PathPick::xy(q)];
            let e = contour_along_chain(&run, &p).expect_err("must not reverse or project");
            let msg = e.to_string();
            assert!(msg.contains("start point") && msg.contains("endpoint chosen by climb"), "{msg}");
        }
        p.picks.start = vec![crate::path_picks::PathPick::xy(start)];
        p.picks.exit = vec![crate::path_picks::PathPick::xy(wrong_end)];
        let e = contour_along_chain(&run, &p).expect_err("exit mapping remains unsupported");
        assert!(e.to_string().contains("exit point"), "{e}");
    }
}

#[test]
fn an_offset_part_run_takes_a_start_pick_on_its_natural_source_end() {
    for climb in [true, false] {
        let mut p = params();
        p.climb = climb;
        let automatic = contour_open_run(&north(), &p, &block).expect("offset run");
        let cutter = plunges(&automatic)[0];
        // The natural end is the source end that the cutter start stands beside.
        let ends = north();
        let (natural, other) = if (cutter.x - ends[0].x).abs() < 1e-6 { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        assert!((cutter.x - natural.x).abs() < 1e-6 && (cutter.y - natural.y - 5.0).abs() < 1e-6, "{cutter:?}");
        p.picks.start = vec![crate::path_picks::PathPick::xy(natural)];
        let picked = contour_open_run(&north(), &p, &block).expect("the natural source end is a proved start");
        assert_eq!(picked.moves, automatic.moves, "the pick keeps the natural cut and climb");
        assert!(picked.notes.iter().any(|n| n.starts_with("start point") && n.contains("5.000 mm")), "{:?}", picked.notes);
        for q in [other, Point2::new(0.0, 20.0), Point2::new(cutter.x, cutter.y)] {
            p.picks.start = vec![crate::path_picks::PathPick::xy(q)];
            let e = contour_open_run(&north(), &p, &block).expect_err("no reverse, no projection, no cutter frame");
            let msg = e.to_string();
            assert!(msg.contains("start point") && msg.contains("pick that end or clear the start point"), "{msg}");
        }
    }
    // No material beside the run: the tool centre rides the line, and the
    // source end is the cutter start itself.
    let mut p = params();
    let automatic = contour_open_run(&north(), &p, &|_| Ok(None)).expect("centre ride");
    p.picks.start = vec![crate::path_picks::PathPick::xy(north()[0])];
    let picked = contour_open_run(&north(), &p, &|_| Ok(None)).expect("the run's own end");
    assert_eq!(picked.moves, automatic.moves);
    p.picks.start = vec![crate::path_picks::PathPick::xy(north()[1])];
    let e = contour_open_run(&north(), &p, &|_| Ok(None)).expect_err("the other end");
    assert!(e.to_string().contains("pick that end or clear the start point"), "{e}");
}

#[test]
fn an_open_edge_is_cut_one_radius_off_on_its_air_side() {
    for run in [north(), north().into_iter().rev().collect()] {
        let path = contour_open_run(&run, &params(), &block).expect("air side");
        let f = feeds(&path);
        assert!(!f.is_empty());
        // The tool centre stands 5 mm north of the edge, never on it.
        assert!(f.iter().all(|q| (q.y - 25.0).abs() < 1e-3), "{f:?}");
        // Climb: the block (south) stays on the right - travel runs +x,
        // every level dives at the west end and leaves at the east end.
        let dives = plunges(&path);
        assert!(!dives.is_empty());
        assert!(dives.iter().all(|q| (q.x + 20.0).abs() < 1e-3 && (q.y - 25.0).abs() < 1e-3), "{dives:?}");
        assert!(f.iter().any(|q| (q.x - 20.0).abs() < 1e-3));
        assert!(path.notes.iter().any(|n| n.contains("air side")), "{:?}", path.notes);
    }
}

#[test]
fn stock_to_leave_moves_the_tool_further_off() {
    let mut p = params();
    p.stock_to_leave = 0.5;
    let path = contour_open_run(&north(), &p, &block).expect("air side");
    assert!(feeds(&path).iter().all(|q| (q.y - 25.5).abs() < 1e-3));
}

#[test]
fn conventional_travels_the_air_side_the_other_way() {
    let mut p = params();
    p.climb = false;
    let path = contour_open_run(&north(), &p, &block).expect("air side");
    let f = feeds(&path);
    assert!(f.iter().all(|q| (q.y - 25.0).abs() < 1e-3));
    let dives = plunges(&path);
    assert!(dives.iter().all(|q| (q.x - 20.0).abs() < 1e-3), "conventional dives at the east end: {dives:?}");
}

#[test]
fn a_run_with_material_on_both_sides_is_refused() {
    let mid = vec![Point2::new(-20.0, 0.0), Point2::new(20.0, 0.0)];
    let e = contour_open_run(&mid, &params(), &block).expect_err("both sides");
    assert!(e.to_string().contains("on both sides"), "{e}");
}

#[test]
fn a_run_whose_sides_change_between_levels_is_refused() {
    // Above Z 5 the block lies south of the edge, below it north.
    let flips = |z: f64| -> Result<Option<Region>, GenError> {
        let l = if z > 5.0 { rect(-20.0, -20.0, 20.0, 20.0) } else { rect(-20.0, 20.0, 20.0, 60.0) };
        Ok(Some(Region::new(vec![l])?))
    };
    let mut p = params();
    p.stepdown = 2.0;
    let e = contour_open_run(&north(), &p, &flips).expect_err("sides disagree");
    assert!(e.to_string().contains("air side is not clear"), "{e}");
}

#[test]
fn a_run_that_ends_at_a_wall_is_refused() {
    // A wall rises past the east end of the edge: the tool beside the
    // edge would cut into it.
    let walled = |_z: f64| -> Result<Option<Region>, GenError> {
        Ok(Some(Region::new(vec![rect(-20.0, -20.0, 20.0, 20.0)])?.union(&Region::new(vec![rect(20.0, 20.0, 30.0, 40.0)])?)?))
    };
    let e = contour_open_run(&north(), &params(), &walled).expect_err("wall at the end");
    assert!(e.to_string().contains("cuts the part"), "{e}");
}

#[test]
fn a_run_without_material_beside_it_that_ends_at_a_wall_is_refused() {
    let run = [Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)];
    let notched = |z: f64| -> Result<Option<Region>, GenError> {
        if !(10.0..20.0).contains(&z) {
            return Ok(None);
        }
        let part = Loop::new(vec![
            Point2::new(20.0, 0.0),
            Point2::new(40.0, 0.0),
            Point2::new(40.0, 30.0),
            Point2::new(0.0, 30.0),
            Point2::new(0.0, 15.0),
            Point2::new(20.0, 15.0),
        ])?;
        Ok(Some(Region::new(vec![part])?))
    };
    let p = ContourParams {
        tool_diameter: 8.0,
        clearance_z: 30.0,
        retract_z: 25.0,
        top_z: 20.0,
        bottom_z: 10.0,
        ..params()
    };
    let err = contour_open_run(&run, &p, &notched).expect_err("wall at the end of the centerline");
    assert!(err.to_string().contains("the run ends at a wall"), "{err}");
}

#[test]
fn a_run_with_no_material_beside_it_rides_its_line() {
    let none = |_z: f64| -> Result<Option<Region>, GenError> { Ok(None) };
    let path = contour_open_run(&north(), &params(), &none).expect("air");
    assert!(feeds(&path).iter().all(|q| (q.y - 20.0).abs() < 1e-9));
    assert!(path.notes.iter().any(|n| n.contains("no part material")), "{:?}", path.notes);
}

#[test]
fn a_run_clear_of_nonempty_part_sections_rides_its_line() {
    let distant = |_z: f64| -> Result<Option<Region>, GenError> {
        Ok(Some(Region::new(vec![rect(-20.0, -20.0, 20.0, 10.0)])?))
    };
    let path = contour_open_run(&north(), &params(), &distant).expect("clear at both ends");
    let f = feeds(&path);
    assert!(!f.is_empty());
    assert!(f.iter().all(|q| (q.y - 20.0).abs() < 1e-9), "{f:?}");
}

#[test]
fn a_degenerate_run_is_refused_not_ridden() {
    let one = vec![Point2::new(1.0, 1.0), Point2::new(1.0, 1.0)];
    assert!(contour_open_run(&one, &params(), &block).is_err());
    let nan = vec![Point2::new(f64::NAN, 1.0), Point2::new(1.0, 1.0)];
    assert!(contour_open_run(&nan, &params(), &block).is_err());
}

// #2494: the offset pins of #2277 / #2487 (inside corners, a bridged mouth)
// sit in their own file, the 400-line law.
#[path = "contour_run_side_offset_tests.rs"]
mod offset;
