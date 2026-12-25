//! Pins of the way law (#8795): which straight feeds the levels above cut.
//! Provenance: our own fixtures; no vendor material consulted.

use super::*;
use crate::entry::Entry3D;
use crate::geometry::Point3;
use crate::links::Links;
use crate::machining2d::{Lead, Side};

/// D6 tool, Top Z 36.5, stepdown 4: the second level is Z 28.5, and the
/// level above it Z 32.5.
fn params() -> ContourParams {
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: 36.5,
        bottom_z: 20.5,
        stepdown: 4.0,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: Entry3D::Ramp,
        helix_radius: 2.0,
        blend_turns: true,
        blend_radius: None,
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

fn feed(a: (f64, f64), b: (f64, f64), z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(a.0, a.1, z), Point3::new(b.0, b.1, z), Some(500.0))
}

fn cut(moves: &[Move], a: (f64, f64), e: (f64, f64), z: f64) -> bool {
    way_cut(&params(), moves, Point2::new(a.0, a.1), Point2::new(e.0, e.1), z)
}

#[test]
fn the_first_level_needs_no_earlier_cut() {
    assert!(cut(&[], (0.0, 0.0), (5.0, 0.0), 32.5));
    assert!(!cut(&[], (0.0, 0.0), (5.0, 0.0), 28.5), "the second level with nothing cut above");
}

#[test]
fn a_way_on_the_line_of_a_longer_cut_is_cut() {
    let ring = [feed((-10.0, 0.0), (20.0, 0.0), 32.5)];
    assert!(cut(&ring, (0.0, 0.0), (5.0, 0.0), 28.5));
    assert!(cut(&ring, (5.0, 0.0), (0.0, 0.0), 28.5), "in the other direction");
    // The same on a line that floats do not hold exactly, and in two pieces.
    let (c, s) = 0.3_f64.sin_cos();
    let at = |t: f64| (7.1 + t * s, -3.3 + t * c);
    assert!(cut(&[feed(at(-9.0), at(2.3), 32.5), feed(at(2.3), at(9.0), 32.5)], at(0.1), at(4.9), 28.5));
}

#[test]
fn a_way_past_the_end_of_the_cut_is_not_cut() {
    let ring = [feed((-10.0, 0.0), (3.0, 0.0), 32.5)];
    assert!(cut(&ring, (0.0, 0.0), (3.0, 0.0), 28.5));
    assert!(!cut(&ring, (0.0, 0.0), (3.5, 0.0), 28.5), "0.5 mm into the uncut corner");
    // A gap between two cuts leaves a web.
    let web = [feed((-10.0, 0.0), (0.0, 0.0), 32.5), feed((9.0, 0.0), (20.0, 0.0), 32.5)];
    assert!(!cut(&web, (-1.0, 0.0), (10.0, 0.0), 28.5));
}

#[test]
fn only_a_cut_at_most_one_stepdown_above_counts() {
    let (a, e) = ((0.0, 0.0), (5.0, 0.0));
    assert!(!cut(&[feed((-10.0, 0.0), (20.0, 0.0), 36.5)], a, e, 28.5), "two stepdowns above");
    let rapid = Move::new(MoveKind::Rapid, Point3::new(-10.0, 0.0, 32.5), Point3::new(20.0, 0.0, 32.5), None);
    assert!(!cut(&[rapid], a, e, 28.5), "a rapid cuts nothing");
    let sloped = Move::new(MoveKind::Feed, Point3::new(-10.0, 0.0, 32.5), Point3::new(20.0, 0.0, 36.5), Some(500.0));
    assert!(!cut(&[sloped], a, e, 28.5), "a sloped cut left a wedge");
    assert!(!cut(&[feed((-10.0, 1.0), (20.0, 1.0), 32.5)], a, e, 28.5), "a cut 1 mm beside the way");
    assert!(!cut(&[feed((2.0, -10.0), (2.0, 10.0), 32.5)], a, e, 28.5), "a cut across the way");
}

#[test]
fn a_way_through_a_cleared_field_is_cut() {
    // Rows 2 mm apart: no row is on the way, each tool disc of it is open.
    let rows: Vec<Move> = (-5..=5).map(|j| feed((-10.0, f64::from(j) * 2.0), (15.0, f64::from(j) * 2.0), 32.5)).collect();
    assert!(cut(&rows, (0.0, -1.0), (5.0, 1.0), 28.5));
    assert!(!cut(&rows, (0.0, 0.0), (20.0, 1.0), 28.5), "the way leaves the field");
}

#[test]
fn an_input_that_is_not_finite_is_not_cut() {
    let ring = [feed((-10.0, 0.0), (20.0, 0.0), 32.5)];
    assert!(!cut(&ring, (f64::NAN, 0.0), (5.0, 0.0), 28.5));
    assert!(!cut(&ring, (0.0, 0.0), (5.0, 0.0), f64::NAN));
}
