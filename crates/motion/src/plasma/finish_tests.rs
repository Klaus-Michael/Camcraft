//! The corner loops and the overcut of a plasma cut (#4584) where they
//! meet the seat of #4586 and the path rules of #4583: a corner start
//! with loops and an overcut, the exit pick inside the overcut on each
//! start, the corner rule over a looped corner and over the overcut,
//! and each unsafe pair at the door, by name.
//!
//! Provenance: our own tests over our own fixtures.

use super::*;
use crate::sheet::ContourFinish;
use crate::cl::Toolpath;
use crate::path_picks::PathPick;
use crate::sheet::{CornerLoops, LoopShape};

const FEED: f64 = 2500.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn params(finish: ContourFinish) -> PlasmaParams {
    PlasmaParams {
        kerf: 2.0,
        control_comp: false,
        reversed: false,
        lead_in: 4.0,
        lead_out: 3.0,
        small_hole_dia: SMALL_HOLE_DIA,
        small_hole_feed: SMALL_HOLE_FEED,
        overburn: 2.0,
        thickness: 6.0,
        feed: Some(FEED),
        clearance_z: 10.0,
        cut_z: 0.0,
        pierce_height: None,
        cut_height: None,
        pierce_delay: None,
        model_excess: 0.0,
        file_tolerance: false,
        rules: Default::default(),
        tabs: None,
        leads: Default::default(),
        finish,
    }
}

fn finish(overcut: f64) -> ContourFinish {
    ContourFinish { corner_loops: Some(CornerLoops { min_angle: 60.0, size: 3.0, shape: LoopShape::Triangle }), overcut }
}

fn corner_start(p: PlasmaParams) -> PlasmaParams {
    PlasmaParams { leads: LeadPlan { corner_start: true, ..Default::default() }, ..p }
}

/// A 100 x 60 part with no hole: four outside corners of 90 degrees.
fn slab() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0)];
    (loops.clone(), Region::new(loops).unwrap())
}

fn cut(p: &PlasmaParams, picks: &PathPicks) -> Result<Toolpath, String> {
    let (loops, part) = slab();
    plasma_profile_picked(&loops, &[], &part, p, picks).map_err(|e| e.to_string())
}

fn exit_at(q: Point2) -> PathPicks {
    PathPicks { start: Vec::new(), exit: vec![PathPick::xy(q)], tabs: Vec::new() }
}

fn xy(p: crate::geometry::Point3) -> Point2 {
    Point2::new(p.x, p.y)
}

/// The start on the ring of the first torch span (the lead-in is its
/// first lit move), and the unit direction of its first ride move.
fn start_of(path: &Toolpath) -> (Point2, Point2) {
    let t = &path.plasma.as_ref().unwrap().torches[0];
    let s = xy(path.moves[t.on].to);
    let next = xy(path.moves[t.on + 1].to);
    let l = (next.x - s.x).hypot(next.y - s.y);
    (s, Point2::new((next.x - s.x) / l, (next.y - s.y) / l))
}

fn has(path: &Toolpath, words: &str) -> bool {
    path.notes.iter().any(|n| n.contains(words))
}

#[test]
fn a_corner_start_takes_its_corner_plain_and_loops_the_other_corners_then_the_overcut() {
    let plain = cut(&corner_start(params(ContourFinish::default())), &PathPicks::default()).unwrap();
    let looped = cut(&corner_start(params(finish(4.0))), &PathPicks::default()).unwrap();
    for path in [&plain, &looped] {
        assert!(has(path, "starts at its outside corner"), "{:?}", path.notes);
    }
    // The finish does not move the corner start.
    let (pierce_plain, pierce_looped) = (plain.plasma.as_ref().unwrap().torches[0].on, looped.plasma.as_ref().unwrap().torches[0].on);
    assert_eq!(xy(plain.moves[pierce_plain - 1].to), xy(looped.moves[pierce_looped - 1].to), "the same pierce");
    // The start corner takes no loop - it is said - and the three others do.
    assert!(has(&looped, "takes no corner loop at") && has(&looped, "the cut starts on that corner"), "{:?}", looped.notes);
    assert!(has(&looped, "contour C0 takes 3 corner loop(s) in the scrap"), "{:?}", looped.notes);
    assert!(has(&looped, "contour C0 is cut on 4.000 mm past its start (overcut)"), "{:?}", looped.notes);
}

#[test]
fn an_exit_inside_the_overcut_is_refused_on_the_automatic_start_and_on_a_corner_start() {
    for seat in [params as fn(ContourFinish) -> PlasmaParams, |f| corner_start(params(f))] {
        let (s, t) = start_of(&cut(&seat(ContourFinish::default()), &PathPicks::default()).unwrap());
        let near = Point2::new(s.x + 0.5 * t.x, s.y + 0.5 * t.y);
        let why = cut(&seat(finish(4.0)), &exit_at(near)).unwrap_err();
        assert!(why.contains("past the start of contour C0, inside its 4.000 mm overcut - move the exit point farther along the cut"), "{why}");
        // With no overcut the same exit holds: the refusal is the overcut's.
        assert!(cut(&seat(ContourFinish::default()), &exit_at(near)).is_ok());
        // Past the overcut the exit holds, and the run-on is said.
        let far = Point2::new(s.x + 8.0 * t.x, s.y + 8.0 * t.y);
        let ok = cut(&seat(finish(4.0)), &exit_at(far)).unwrap();
        assert!(has(&ok, "mm past its start to the exit point"), "{:?}", ok.notes);
    }
}

#[test]
fn the_corner_rule_holds_over_a_looped_corner_and_over_the_overcut_past_it() {
    // The start 2 mm before the corner at (0, 0) (outer contours run
    // clockwise: the bottom edge right to left), and an overcut of 6 mm
    // that rides on past that corner on the plain ring.
    let rules = PathRules { corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: true, dwell: None }), ..Default::default() };
    let p = PlasmaParams { rules, ..params(finish(6.0)) };
    let picks = PathPicks { start: vec![PathPick::xy(Point2::new(2.0, -1.0))], exit: Vec::new(), tabs: Vec::new() };
    let path = cut(&p, &picks).unwrap();
    assert!(has(&path, "contour C0 takes 4 corner loop(s) in the scrap"), "{:?}", path.notes);
    let t = &path.plasma.as_ref().unwrap().torches[0];
    let corners = [Point2::new(0.0, 0.0), Point2::new(100.0, 0.0), Point2::new(100.0, 60.0), Point2::new(0.0, 60.0)];
    let mid = |m: &crate::cl::Move| Point2::new((m.from.x + m.to.x) * 0.5, (m.from.y + m.to.y) * 0.5);
    let near = |q: Point2, v: Point2| (q.x - v.x).hypot(q.y - v.y);
    let mut at_corner = 0;
    for m in &path.moves[t.on..=t.off] {
        let q = mid(m);
        if corners.iter().any(|v| near(q, *v) <= 1.2) {
            // Each pass at a corner: the ride onto and off each loop, and
            // the overcut over the round join at (0, 0).
            at_corner += 1;
            assert_eq!(m.feed, Some(0.5 * FEED), "a move at a corner {:?} -> {:?} is not slowed", m.from, m.to);
        } else if corners.iter().all(|v| near(q, *v) > 8.0) {
            assert_eq!(m.feed, Some(FEED), "a move far from each corner {:?} -> {:?} is slowed", m.from, m.to);
        }
    }
    // The overcut's join at (0, 0) is cut: moves within the kerf radius.
    let on_join = path.moves[t.on..=t.off].iter().filter(|m| near(mid(m), corners[0]) <= 1.0 + 1e-6).count();
    assert!(on_join >= 1 && at_corner >= 9, "{on_join} move(s) on the join, {at_corner} at the corners");
    assert!(has(&path, "path rules - 4 corner(s) found"), "{:?}", path.notes);
}

#[test]
fn each_unsafe_pair_is_refused_at_the_door_by_name() {
    let (loops, part) = slab();
    let refuse = |p: &PlasmaParams| plasma_profile(&loops, &[], &part, p).unwrap_err().to_string();
    let comp = |p: PlasmaParams| PlasmaParams { control_comp: true, ..p };
    let rules = PathRules { corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: false, dwell: None }), ..Default::default() };
    let finish_comp = "corner loops and the overcut are cut on the computer's kerf offset";
    let rules_comp = "path rules and action points need the computer's kerf offset";
    // The finish under G41/G42.
    assert!(refuse(&comp(params(finish(2.0)))).contains(finish_comp));
    assert!(refuse(&comp(params(ContourFinish { overcut: 2.0, corner_loops: None }))).contains(finish_comp));
    // The path rules under G41/G42, with the finish plain: main's words.
    assert!(refuse(&comp(PlasmaParams { rules: rules.clone(), ..params(ContourFinish::default()) })).contains(rules_comp));
    // Both under G41/G42: refused, the finish first.
    assert!(refuse(&comp(PlasmaParams { rules: rules.clone(), ..params(finish(2.0)) })).contains(finish_comp));
    // The finish's own numbers, beside the rules.
    let bad = PlasmaParams { rules, ..params(ContourFinish { overcut: -1.0, corner_loops: None }) };
    assert!(refuse(&bad).contains("the overcut must be zero or more"));
}

#[test]
fn a_tabbed_plasma_contour_takes_no_loop_and_no_overcut_and_says_so() {
    let tabs = Some(SheetTabs { count: 1, width: 6.0, at: vec![Point2::new(50.0, 0.0)], auto: None, overrides: Vec::new(), suppress: Vec::new(), start_offset: 0.0 });
    let plain = cut(&PlasmaParams { tabs: tabs.clone(), ..params(ContourFinish::default()) }, &PathPicks::default()).unwrap();
    let asked = cut(&PlasmaParams { tabs, ..params(finish(4.0)) }, &PathPicks::default()).unwrap();
    assert_eq!(plain.moves, asked.moves, "the tabbed cut is the plain tabbed cut");
    assert!(has(&asked, "contour C0 (tabbed) takes no corner loops and no overcut"), "{:?}", asked.notes);
    assert!(!has(&plain, "corner loops"), "{:?}", plain.notes);
}

#[test]
fn a_corner_dwell_over_a_looped_corner_is_refused_by_name() {
    // #5053: a corner loop leaves no one point to stand still at.
    let dwell = CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock: false, dwell: Some(0.5) };
    let p = PlasmaParams { rules: PathRules { corner: Some(dwell.clone()), ..Default::default() }, ..params(finish(0.0)) };
    let why = cut(&p, &PathPicks::default()).unwrap_err();
    assert!(why.contains("corner dwell has no point to stand at"), "{why}");
    let plain = PlasmaParams { rules: PathRules { corner: Some(dwell), ..Default::default() }, ..params(ContourFinish::default()) };
    assert_eq!(cut(&plain, &PathPicks::default()).unwrap().plasma.unwrap().dwells.len(), 4, "no loop, a dwell at each corner");
}
