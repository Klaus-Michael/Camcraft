//! Pins of the blade pick law (#3331 slice 3) on the groove kernels' own
//! paths over a grooved bar: no pick changes nothing, a pick in line with
//! the plunge lays one rapid and one feed, a pick whose move takes a side
//! of the blade through a groove wall is refused by name, and the stock to
//! leave stays. Provenance: our own tests; no vendor material.

use super::*;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::path_picks::PathPick;
use crate::turning::{groove_finish, groove_rough, GrooveFinishParams, GrooveRoughParams};

const TAU: f64 = std::f64::consts::TAU;
const WIDTH: f64 = 2.0;

/// Revolve a meridian polyline of (radius, z) about Z.
fn revolve_of(meridian: &[(f64, f64)]) -> Vec<Triangle> {
    let v = |j: usize, r: f64, z: f64| {
        let th = TAU * j as f64 / 16.0;
        Point3::new(r * th.cos(), r * th.sin(), z)
    };
    let mut out = Vec::new();
    for seg in meridian.windows(2) {
        let ((ra, za), (rb, zb)) = (seg[0], seg[1]);
        for j in 0..16 {
            let (a1, a2, b1, b2) = (v(j, ra, za), v(j + 1, ra, za), v(j, rb, zb), v(j + 1, rb, zb));
            if ra > 1e-12 {
                out.push(Triangle::new(a1, a2, b2));
            }
            if rb > 1e-12 {
                out.push(Triangle::new(a1, b2, b1));
            }
        }
    }
    out
}

/// A bar of radius 6, z -16..28, with a groove 3.2 wide to radius 4
/// between z -6.8 and z -3.6. The 2 mm blade plunges at z -5.8 and z -4.6.
fn grooved() -> Vec<Triangle> {
    revolve_of(&[(0.0, -16.0), (6.0, -16.0), (6.0, -6.8), (4.0, -6.8), (4.0, -3.6), (6.0, -3.6), (6.0, 28.0), (0.0, 28.0)])
}

/// The same bar; the groove's floor is radius 4.2 below z -5.7 and radius
/// 4 above it. The last plunge (band z -5.6..-3.6) stands on the r 4 floor.
fn stepped_floor() -> Vec<Triangle> {
    revolve_of(&[(0.0, -16.0), (6.0, -16.0), (6.0, -6.8), (4.2, -6.8), (4.2, -5.7), (4.0, -5.7), (4.0, -3.6), (6.0, -3.6), (6.0, 28.0), (0.0, 28.0)])
}

fn finish(facets: &[Triangle]) -> Toolpath {
    let p = GrooveFinishParams { tolerance: 0.05, clearance_z: 34.0, top_z: -3.6, bottom_z: -6.8, feed: 150.0, plunge_feed: 60.0, blade_width: WIDTH };
    groove_finish(facets, &p).expect("the groove finish")
}

fn rough(facets: &[Triangle], leave: f64) -> Toolpath {
    let p = GrooveRoughParams {
        tolerance: 0.05,
        clearance_z: 34.0,
        top_z: -3.6,
        bottom_z: -6.8,
        stepdown: 1.0,
        stock_to_leave: leave,
        feed: 150.0,
        plunge_feed: 60.0,
        blade_width: WIDTH,
    };
    groove_rough(facets, &p).expect("the groove rough")
}

fn law() -> BladePickLaw<'static> {
    BladePickLaw { kind: "Test Groove", width: WIDTH, leave: 0.0, tolerance: 0.05, window: (-3.6, -6.8) }
}

fn pick(z: f64, x: f64) -> PathPick {
    PathPick { xy: Point2::new(x, 0.0), z: Some(z) }
}

fn start(p: PathPick) -> PathPicks {
    PathPicks { start: vec![p], exit: Vec::new(), tabs: Vec::new() }
}

fn exit(p: PathPick) -> PathPicks {
    PathPicks { start: Vec::new(), exit: vec![p], tabs: Vec::new() }
}

fn zx(f: &Frame, q: Point3) -> (f64, f64) {
    let (s, r) = f.sr(q);
    (f.height_of(s), r)
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
}

fn refusal(facets: &[Triangle], path: Toolpath, p: &PathPicks, law: &BladePickLaw) -> String {
    match with_blade_picks(path, facets, None, p, law) {
        Err(GenError::Invalid(why)) => why,
        other => panic!("the pick must be refused: {:?}", other.map(|t| t.moves.len())),
    }
}

fn says(why: &str, words: &[&str]) {
    for w in std::iter::once(&"Test Groove").chain(words) {
        assert!(why.contains(w), "the refusal says \"{w}\": {why}");
    }
}

#[test]
fn no_pick_gives_the_blade_path_back_unchanged() {
    let facets = grooved();
    let plain = finish(&facets);
    // Not even the law's numbers are read: an old program cannot change.
    let dead = BladePickLaw { kind: "Test Groove", width: 0.0, leave: f64::NAN, tolerance: 0.0, window: (f64::NAN, f64::NAN) };
    let out = with_blade_picks(plain.clone(), &facets, None, &PathPicks::default(), &dead).expect("unchanged");
    assert_eq!(out.moves, plain.moves);
}

#[test]
fn a_start_pick_over_the_first_plunge_lays_one_rapid_and_one_feed() {
    let facets = grooved();
    let f = Frame::about(&facets).expect("a frame");
    let plain = finish(&facets);
    let out = with_blade_picks(plain.clone(), &facets, None, &start(pick(-5.8, 9.0)), &law()).expect("held");
    assert_eq!(out.moves.len(), plain.moves.len());
    let (rapid, feed) = (out.moves[0], out.moves[1]);
    assert!(rapid.kind == MoveKind::Rapid && rapid.feed.is_none() && near(zx(&f, rapid.to), (-5.8, 9.0)));
    assert_eq!(rapid.from, plain.moves[0].from, "the rapid leaves from the opening point");
    assert!(feed.kind == MoveKind::Feed && near(zx(&f, feed.from), (-5.8, 9.0)));
    assert!(near(zx(&f, feed.to), (-5.8, 4.0)), "the first plunge ends on the floor: {:?}", zx(&f, feed.to));
    assert_eq!((feed.to, feed.feed), (plain.moves[1].to, plain.moves[1].feed));
    assert_eq!(&out.moves[2..], &plain.moves[2..], "the rest is the kernel's path");
}

#[test]
fn an_exit_pick_over_the_last_plunge_lays_one_feed_and_one_rapid_home() {
    let facets = grooved();
    let f = Frame::about(&facets).expect("a frame");
    let plain = finish(&facets);
    let last = plain.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("a feed");
    let out = with_blade_picks(plain.clone(), &facets, None, &exit(pick(-4.6, 10.0)), &law()).expect("held");
    assert_eq!(&out.moves[..=last], &plain.moves[..=last], "the plunges are the kernel's");
    assert_eq!(out.moves.len(), last + 3);
    let (feed, rapid) = (out.moves[last + 1], out.moves[last + 2]);
    assert!(feed.kind == MoveKind::Feed && feed.from == plain.moves[last].to && near(zx(&f, feed.to), (-4.6, 10.0)));
    assert_eq!(feed.feed, Some(60.0), "at the plunge feed");
    assert!(rapid.kind == MoveKind::Rapid && rapid.feed.is_none() && rapid.from == feed.to);
    assert_eq!(Some(rapid.to), plain.moves.last().map(|m| m.to), "the program ends home as before");
}

/// The groove is 3.2 wide and the blade 2: a pick 0.5 off the plunge keeps
/// the two sides of the blade between the walls on the whole move.
#[test]
fn a_slanted_move_that_keeps_the_blade_between_the_walls_holds() {
    let facets = grooved();
    let both = PathPicks { start: vec![pick(-5.3, 9.0)], exit: vec![pick(-5.1, 9.0)], tabs: Vec::new() };
    with_blade_picks(finish(&facets), &facets, None, &both, &law()).expect("held");
}

/// The middle of the tip stays more than 1 mm off each wall on these moves:
/// a test of the middle only passes them. The side of the blade does not.
#[test]
fn a_move_that_takes_a_side_of_the_blade_through_a_wall_is_refused_by_name() {
    let facets = grooved();
    // The first plunge ends at (z -5.8, r 4). From z -4.0 the right side of
    // the blade is at z -3.0, past the wall at z -3.6.
    let why = refusal(&facets, finish(&facets), &start(pick(-4.0, 9.0)), &law());
    says(&why, &["start point", "to the first pass", "crosses the part", "blade", "2.000 mm wide"]);
    // The last plunge ends at (z -4.6, r 4). To z -6.0 the left side of the
    // blade is at z -7.0, past the wall at z -6.8.
    let why = refusal(&facets, finish(&facets), &exit(pick(-6.0, 9.0)), &law());
    says(&why, &["exit point", "from the last pass", "crosses the part", "blade"]);
    // A narrower blade on the same picks: its sides stay between the walls.
    let thin = BladePickLaw { width: 0.4, ..law() };
    let both = PathPicks { start: vec![pick(-4.0, 9.0)], exit: vec![pick(-6.0, 9.0)], tabs: Vec::new() };
    with_blade_picks(finish(&facets), &facets, None, &both, &thin).expect("the 0.4 mm blade holds the same picks");
}

/// The rough's last plunge ends at (z -4.6, r 4.25): the floor (r 4) and
/// the stock to leave. A move to z -5.0 takes the left side of the blade
/// to z -6.0, over the r 4.2 floor: clear of the part, but inside its stock
/// to leave.
#[test]
fn the_stock_to_leave_of_a_rough_stays_under_the_blade() {
    let facets = stepped_floor();
    let p = exit(pick(-5.0, 9.0));
    let leave = BladePickLaw { leave: 0.25, ..law() };
    let why = refusal(&facets, rough(&facets, 0.25), &p, &leave);
    says(&why, &["exit point", "crosses the part or its stock to leave"]);
    // In line with the plunge, the same rough holds its exit.
    with_blade_picks(rough(&facets, 0.25), &facets, None, &exit(pick(-4.6, 9.0)), &leave).expect("held");
    // The same path and pick under a law with no stock to leave: the r 4.2
    // floor is under the r 4.25 tip, so only the leave refuses the move.
    with_blade_picks(rough(&facets, 0.25), &facets, None, &p, &law()).expect("the part itself is clear");
}

#[test]
fn each_blade_law_refuses_by_name() {
    let facets = grooved();
    for (p, words) in [
        (start(pick(0.0, 3.0)), &["start point", "inside the stock", "half the blade width"][..]),
        // Past the free end (z 28) by less than half the width.
        (exit(pick(28.5, 3.0)), &["exit point", "inside the stock"]),
        (exit(pick(-20.0, 3.0)), &["exit point", "chuck side"]),
        (start(PathPick::xy(Point2::new(9.0, 0.0))), &["start point", "needs a Z"]),
        // In air past the free end: the move to the groove goes through the bar.
        (start(pick(30.0, 3.0)), &["start point", "to the first pass", "crosses the part"]),
    ] {
        says(&refusal(&facets, finish(&facets), &p, &law()), words);
    }
    let why = refusal(&facets, finish(&facets), &start(pick(-5.8, 9.0)), &BladePickLaw { width: 0.0, ..law() });
    assert!(why.contains("blade width"), "{why}");
}

#[test]
fn a_rapid_through_the_bar_is_refused_by_name() {
    let facets = grooved();
    let f = Frame::about(&facets).expect("a frame");
    // The program opens past the bar's free end, on the axis.
    let mut p = finish(&facets);
    p.moves[0].from = f.point(0.0, f.station_of(40.0));
    let why = refusal(&facets, p, &start(pick(-5.8, 9.0)), &law());
    says(&why, &["rapid to the start point", "crosses the stock"]);
}

/// A bar of radius 8 over the grooved part of radius 6 (#5310 review): the
/// rough's first plunge starts at the bar's radius and ends in its stock at
/// (z -5.8, r 7), above the part. A start pick 15 mm to the side climbs
/// enough and stays over the part, but its feed takes the side of the
/// blade through the stock outside the groove window: refused by name.
#[test]
fn a_feed_through_the_stock_outside_the_groove_is_refused_by_name() {
    let facets = grooved();
    let f = Frame::about(&facets).expect("a frame");
    let bar = revolve_of(&[(0.0, -16.0), (8.0, -16.0), (8.0, 28.0), (0.0, 28.0)]);
    let env = crate::turning::StockEnv { r_out: 8.0, clearance: 1.0, s_top: f.station_of(28.0), s_bot: f.station_of(-16.0) };
    let p = GrooveRoughParams {
        tolerance: 0.05,
        clearance_z: 34.0,
        top_z: -3.6,
        bottom_z: -6.8,
        stepdown: 1.0,
        stock_to_leave: 0.0,
        feed: 150.0,
        plunge_feed: 60.0,
        blade_width: WIDTH,
    };
    let path = crate::turning::groove_rough_in(&facets, &p, Some(env)).expect("the groove rough in the bar");
    let side = with_blade_picks(path.clone(), &facets, Some(&bar), &start(pick(9.2, 9.0)), &law());
    let Err(GenError::Invalid(why)) = side else {
        panic!("the side pick must be refused: {:?}", side.map(|t| t.moves.len()));
    };
    says(&why, &["start point", "through the stock outside the groove", "2.000 mm wide"]);
    // In line with the first plunge, the same rough holds its start.
    let first = path.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("a plunge");
    let (z, _) = zx(&f, first.to);
    with_blade_picks(path, &facets, Some(&bar), &start(pick(z, 9.0)), &law()).expect("in line with the plunge");
}

/// The exit arm reads the same window: a window narrower than the blade's
/// band on the last plunge (z -4.6 +- 1) refuses even a straight exit.
#[test]
fn an_exit_feed_outside_the_window_is_refused_by_name() {
    let facets = grooved();
    let narrow = BladePickLaw { window: (-3.9, -6.8), ..law() };
    let why = refusal(&facets, finish(&facets), &exit(pick(-4.6, 9.0)), &narrow);
    says(&why, &["exit point", "from the last pass", "through the stock outside the groove"]);
    with_blade_picks(finish(&facets), &facets, None, &exit(pick(-4.6, 9.0)), &law()).expect("the groove's own window");
}

/// A plain part of radius 6 (z -16..28) in a bar of radius 8, roughed in a
/// wide window z 5 to -15 (#5310 review, second BLOCKER). The first plunge
/// ends in the bar's stock, over the part. A start pick at (z 3, x 9)
/// climbs enough, stays over the part and keeps the band in the window,
/// but its feed runs about 17 mm along the axis through the bar: a side
/// cut with a grooving blade. Refused by name; in line, the rough holds.
#[test]
fn a_start_feed_that_drags_the_blade_sideways_through_the_bar_is_refused_by_name() {
    let facets = revolve_of(&[(0.0, -16.0), (6.0, -16.0), (6.0, 28.0), (0.0, 28.0)]);
    let f = Frame::about(&facets).expect("a frame");
    let bar = revolve_of(&[(0.0, -16.0), (8.0, -16.0), (8.0, 28.0), (0.0, 28.0)]);
    let env = crate::turning::StockEnv { r_out: 8.0, clearance: 1.0, s_top: f.station_of(28.0), s_bot: f.station_of(-16.0) };
    let wide = BladePickLaw { window: (5.0, -15.0), ..law() };
    for stepdown in [1.0, 2.0] {
        let p = GrooveRoughParams {
            tolerance: 0.05,
            clearance_z: 34.0,
            top_z: 5.0,
            bottom_z: -15.0,
            stepdown,
            stock_to_leave: 0.0,
            feed: 150.0,
            plunge_feed: 60.0,
            blade_width: WIDTH,
        };
        let path = crate::turning::groove_rough_in(&facets, &p, Some(env)).expect("the groove rough in the bar");
        let side = with_blade_picks(path.clone(), &facets, Some(&bar), &start(pick(3.0, 9.0)), &wide);
        let Err(GenError::Invalid(why)) = side else {
            panic!("the side pick must be refused at stepdown {stepdown}: {:?}", side.map(|t| t.moves.len()));
        };
        says(&why, &["start point", "drags the blade sideways through the stock"]);
        let first = path.moves.iter().find(|m| m.kind == MoveKind::Feed).expect("a plunge");
        let (z, _) = zx(&f, first.to);
        with_blade_picks(path.clone(), &facets, Some(&bar), &start(pick(z, 9.0)), &wide).expect("in line with the plunge");
        // Within the tolerance along the axis, the feed is still a plunge.
        with_blade_picks(path, &facets, Some(&bar), &start(pick(z + 0.04, 9.0)), &wide).expect("a slant inside the tolerance");
    }
}

/// The low side of the window reads the half width too: the last plunge's
/// band (z -4.6 +- 1) reaches z -5.6, past a window that ends at z -5.5,
/// while the plunge's middle stays well inside it.
#[test]
fn the_low_side_of_the_window_reads_the_half_width_of_the_blade() {
    let facets = grooved();
    let narrow = BladePickLaw { window: (-3.6, -5.5), ..law() };
    let why = refusal(&facets, finish(&facets), &exit(pick(-4.6, 9.0)), &narrow);
    says(&why, &["exit point", "from the last pass", "through the stock outside the groove"]);
}

#[test]
fn a_rapid_from_the_exit_pick_through_the_bar_is_refused_by_name() {
    let facets = grooved();
    let f = Frame::about(&facets).expect("a frame");
    // The program ends past the bar's free end, on the axis.
    let mut p = finish(&facets);
    let last = p.moves.len() - 1;
    p.moves[last].to = f.point(0.0, f.station_of(40.0));
    let why = refusal(&facets, p, &exit(pick(-4.6, 10.0)), &law());
    says(&why, &["rapid from the exit point", "crosses the stock"]);
}

/// A pick on the bar's radius, or less than the tolerance over it, has no
/// gap: the rapid would end on the stock (#5310 review).
#[test]
fn a_pick_needs_a_gap_of_the_tolerance_over_the_bar() {
    let facets = grooved();
    for x in [6.0, 6.04] {
        let why = refusal(&facets, finish(&facets), &start(pick(-5.8, x)), &law());
        says(&why, &["start point", "inside the stock", "tolerance"]);
    }
    with_blade_picks(finish(&facets), &facets, None, &start(pick(-5.8, 6.1)), &law()).expect("a gap over the tolerance");
}

/// A pick on the far side of the axis is refused, never folded over to the
/// path's side (#5310 review).
#[test]
fn a_pick_on_the_far_side_of_the_axis_is_refused_by_name() {
    let facets = grooved();
    let why = refusal(&facets, finish(&facets), &start(pick(-5.8, -9.0)), &law());
    says(&why, &["start point", "never folded over"]);
    let why = refusal(&facets, finish(&facets), &exit(pick(-4.6, -9.0)), &law());
    says(&why, &["exit point", "never folded over"]);
    // Out of the lathe's (Z, X) plane (a Y): it would be turned into the
    // plane at its radius, so it is refused too (#5310 review NIT).
    let off = PathPick { xy: Point2::new(9.0, 3.0), z: Some(-5.8) };
    let why = refusal(&facets, finish(&facets), &start(off), &law());
    says(&why, &["start point", "out of the lathe's (Z, X) plane", "never folded over"]);
    // A Y inside the tolerance is the plane.
    let near_plane = PathPick { xy: Point2::new(9.0, 0.04), z: Some(-5.8) };
    with_blade_picks(finish(&facets), &facets, None, &start(near_plane), &law()).expect("Y inside the tolerance");
}

#[test]
fn a_feed_runs_along_the_length_of_the_blade() {
    assert!(along((0.0, 9.0), (0.0, 4.0)), "straight out");
    assert!(along((0.5, 9.0), (0.0, 4.0)), "a slant that climbs");
    assert!(!along((1.0, 4.05), (0.0, 4.0)), "a drag along the floor");
    assert!(!along((0.0, 3.0), (0.0, 4.0)), "a pick inward of the cut");
    assert!(!along((0.0, 4.0), (0.0, 4.0)), "no move");
}
