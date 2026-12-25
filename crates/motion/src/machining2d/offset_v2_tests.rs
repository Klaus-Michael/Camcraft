//! #4884: the V2 2D Offset cuts the rings of the V2 2D Pocket, keeps the
//! tool off the wall, and refuses in its own name.

use super::*;
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2};
use crate::links::Links;

fn params() -> PocketParams {
    PocketParams {
        tool_diameter: 6.0,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: 10.0,
        top_z: 0.0,
        bottom_z: -4.0,
        stepdown: 2.0,
        feed: 600.0,
        plunge_feed: 200.0,
        climb: true,
        // 2D Offset has no strategy: each value must give the rings.
        strategy: PocketStrategy::Zigzag,
        retract_z: None,
        entry: Entry3D::Helix,
        helix_radius: 1.5,
        optimal_load: 0.1,
        blend_turns: false,
        blend_radius: None,
        links: Links::PLANAR,
    }
}

fn circle(r: f64) -> Loop {
    let at = |i: i32| f64::from(i) * std::f64::consts::TAU / 128.0;
    Loop::new((0..128).map(at).map(|a| Point2::new(r * a.cos(), r * a.sin())).collect()).expect("loop")
}

fn round() -> Region {
    Region::new(vec![circle(15.0)]).expect("region")
}

#[test]
fn the_offset_cuts_the_rings_of_the_pocket_and_keeps_off_the_wall() {
    let relief = CornerRelief::default();
    let path = offset_v2(&params(), &round(), &relief).expect("plans");
    let rings = pocket_v2(&on_rings(&params()), &round(), &relief).expect("plans");
    assert_eq!(path.moves, rings.moves);
    let reach = path.moves.iter().filter(|m| m.feed.is_some()).map(|m| m.to.x.hypot(m.to.y)).fold(0.0_f64, f64::max);
    assert!(reach <= 12.0 + 1e-6, "the tool passes the wall: {reach}");
    assert!(reach > 11.9, "the wall is not finished: {reach}");
    let low = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert!((low + 4.0).abs() < 1e-9, "the floor: {low}");
}

#[test]
fn each_refusal_names_2d_offset_and_never_the_pocket() {
    let island = Region::new(vec![circle(15.0), circle(10.0)]).expect("region");
    let relief = CornerRelief::default();
    let cases = [
        (offset_v2(&params(), &island, &relief), "does not plan a"),
        (offset_v2(&PocketParams { climb: false, ..params() }, &round(), &relief), "conventional"),
        (offset_v2(&PocketParams { entry: Entry3D::Plunge, ..params() }, &round(), &relief), "by a helix only"),
        (offset_v2(&PocketParams { blend_turns: true, ..params() }, &round(), &relief), "blends"),
    ];
    for (got, want) in cases {
        let text = got.expect_err(want).to_string();
        assert!(text.contains(V2_OFFSET) && text.contains(want) && !text.contains(V2_POCKET), "{text}");
    }
    assert!(offset_v2_settings(&params(), &relief));
    assert!(!offset_v2_settings(&PocketParams { climb: false, ..params() }, &relief));
}
