//! Unit pins for `adaptive_predrilled::seat` (#1449, fourth slice): which
//! proved hole seats the Adaptive plan, and the words for each one left
//! out. The posted path is pinned in `tests/holes/predrilled_adaptive.rs`.

use super::*;
use crate::approach::Approach;
use crate::geo2d::{Loop, Point2};
use crate::links::Links;

/// The cutter-centre area of a 40 x 30 pocket under a 6 mm tool.
fn center() -> Region {
    let pts = vec![Point2::new(3.0, 3.0), Point2::new(37.0, 3.0), Point2::new(37.0, 27.0), Point2::new(3.0, 27.0)];
    match Loop::new(pts).and_then(|l| Region::new(vec![l])) {
        Ok(r) => r,
        Err(e) => panic!("region: {e:?}"),
    }
}

fn pp(center_cutting: bool) -> PocketParams {
    PocketParams {
        blend_radius: None,
        tool_diameter: 6.0,
        stepover: 2.5,
        stock_to_leave: 0.0,
        clearance_z: 25.0,
        top_z: 0.0,
        bottom_z: -8.0,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        retract_z: Some(15.0),
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: false,
        links: Links { approach: Approach { predrilled: true, center_cutting, ..Approach::DEFAULT }, ..Links::PLANAR },
    }
}

fn seated(p: &PocketParams, holes: &[PreHole], start: PassStart) -> Result<EntryRoom, String> {
    match seat(&center(), p, holes, start) {
        Ok(r) => r,
        Err(e) => panic!("seat: {e:?}"),
    }
}

fn why(p: &PocketParams, holes: &[PreHole], start: PassStart) -> String {
    match seated(p, holes, start) {
        Ok(r) => panic!("seated at {:?}", r.seed),
        Err(why) => why,
    }
}

#[test]
fn the_seat_is_the_hole_centre_with_the_tools_own_disc_as_its_bore() {
    let at = Point2::new(12.0, 11.0);
    let room = match seated(&pp(true), &[PreHole { at, floor: -8.0 }], PassStart::Auto) {
        Ok(r) => r,
        Err(why) => panic!("not seated: {why}"),
    };
    assert_eq!(room.seed, at);
    // The plan counts on no helix bore: the hole proof covers the disc only.
    assert_eq!(room.helix_r, 0.0);
    // 8 mm to the nearest wall of the centre area (y = 3).
    assert!((room.clear - 8.0).abs() < 1e-3, "{}", room.clear);
}

#[test]
fn a_hole_exactly_at_the_last_level_serves_and_one_a_hair_above_does_not() {
    let at = Point2::new(12.0, 11.0);
    assert!(seated(&pp(true), &[PreHole { at, floor: -8.0 }], PassStart::Auto).is_ok());
    let w = why(&pp(true), &[PreHole { at, floor: -7.99 }], PassStart::Auto);
    assert!(w.contains("open only to Z -7.990, above the last level at Z -8.000"), "{w}");
}

#[test]
fn a_hole_on_or_beside_the_wall_of_the_centre_area_is_left_out() {
    for at in [Point2::new(3.0, 15.0), Point2::new(3.0 + WALL_ROOM * 0.5, 15.0), Point2::new(1.0, 15.0)] {
        let w = why(&pp(true), &[PreHole { at, floor: -9.0 }], PassStart::Auto);
        assert!(w.contains("no proved hole stands inside"), "{at:?}: {w}");
    }
}

#[test]
fn a_deep_hole_is_taken_over_a_roomier_shallow_one() {
    let shallow = PreHole { at: Point2::new(20.0, 15.0), floor: -5.0 };
    let deep = PreHole { at: Point2::new(8.0, 9.0), floor: -9.0 };
    let room = match seated(&pp(true), &[shallow, deep], PassStart::Auto) {
        Ok(r) => r,
        Err(why) => panic!("not seated: {why}"),
    };
    assert_eq!(room.seed, deep.at);
}

#[test]
fn a_forced_start_is_named_and_a_tool_that_is_not_centre_cutting_is_seated() {
    let holes = [PreHole { at: Point2::new(12.0, 11.0), floor: -9.0 }];
    assert!(why(&pp(true), &holes, PassStart::Outside).contains("Pass starts at Outside keeps its own start"));
    assert!(why(&pp(true), &holes, PassStart::Inside).contains("Pass starts at Inside keeps its own start"));
    // #1449: the proved hole opens the whole disc - the tool's centre
    // cuts nothing on the way down.
    let room = seated(&pp(false), &holes, PassStart::Auto).unwrap_or_else(|why| panic!("not seated: {why}"));
    assert_eq!(room.seed, holes[0].at);
}
