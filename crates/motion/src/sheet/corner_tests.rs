//! The corner loops' and the contour overcut's laws (#4584): the
//! triangle and the arc loop's geometry, which corners take one, the
//! kerf's clearance of the part and of a neighbour part, the overcut's
//! length on each sheet cut, and each refusal by name.
//!
//! Provenance: our own tests over our own fixtures.

use super::{ContourFinish, CornerLoops, LoopShape, Voice};
use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::{Loop, Point2, Region};
use crate::laser::{laser_profile, LaserParams};
use crate::path_picks::{PathPick, PathPicks};
use crate::plasma::{plasma_profile, plasma_profile_picked, PlasmaParams};
use crate::waterjet::{waterjet_profile, JetTabs, LeadShape, OpenSide, WaterjetParams};

fn poly(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap()
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    poly(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

fn loops_of(size: f64, min_angle: f64, shape: LoopShape) -> ContourFinish {
    ContourFinish { corner_loops: Some(CornerLoops { min_angle, size, shape }), overcut: 0.0 }
}

/// A 2 mm kerf, no leads: the lit moves are the contour's ride alone.
fn jet(finish: ContourFinish) -> WaterjetParams {
    WaterjetParams {
        kerf: 2.0,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 0.0,
        lead_out: 0.0,
        open_side: OpenSide::Center,
        tabs: None,
        pierce_time: 1.0,
        abrasive_delay: 0.0,
        linearize: None,
        feed: 300.0,
        clearance_z: 10.0,
        cut_z: 0.0,
        model_excess: 0.0,
        voice: Voice::WATERJET,
        finish,
        leads: Default::default(),
    }
}

fn torch(finish: ContourFinish) -> PlasmaParams {
    PlasmaParams {
        kerf: 2.0,
        control_comp: false,
        reversed: false,
        lead_in: 0.0,
        lead_out: 0.0,
        small_hole_dia: 32.0,
        small_hole_feed: 0.65,
        overburn: 1.0,
        thickness: 6.0,
        feed: Some(2500.0),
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

fn cut(loops: &[Loop], p: &WaterjetParams) -> Result<Toolpath, String> {
    let part = Region::new(loops.to_vec()).unwrap();
    waterjet_profile(loops, &[], &part, p).map_err(|e| e.to_string())
}

fn square() -> Vec<Loop> {
    vec![rect(0.0, 0.0, 100.0, 100.0)]
}

fn feeds(path: &Toolpath) -> Vec<Point2> {
    path.moves.iter().filter(|m| m.kind == MoveKind::Feed).map(|m| Point2::new(m.to.x, m.to.y)).collect()
}

fn lit_len(path: &Toolpath) -> f64 {
    path.moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed)
        .flat_map(|m| m.chords(0.0005))
        .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
        .sum()
}

/// The feed ends after the first one that stands on `at`.
fn after(path: &Toolpath, at: (f64, f64)) -> Vec<Point2> {
    let f = feeds(path);
    let i = f.iter().position(|q| (q.x - at.0).hypot(q.y - at.1) < 1e-6).unwrap_or_else(|| panic!("no feed ends on {at:?}: {f:?}"));
    f[i + 1..].to_vec()
}

fn near(q: Point2, at: (f64, f64)) -> bool {
    (q.x - at.0).hypot(q.y - at.1) < 1e-6
}

/// How far `q` stands outside the 100 mm square (0 inside it).
fn off_square(q: Point2) -> f64 {
    let dx = (-q.x).max(q.x - 100.0).max(0.0);
    let dy = (-q.y).max(q.y - 100.0).max(0.0);
    dx.hypot(dy)
}

fn loop_count(path: &Toolpath, contour: &str) -> usize {
    let key = format!("{contour} takes ");
    path.notes
        .iter()
        .find_map(|n| n.split(&key).nth(1).filter(|_| n.contains("corner loop(s)")))
        .and_then(|rest| rest.split(' ').next()?.parse().ok())
        .unwrap_or(0)
}

#[test]
fn a_triangle_loop_runs_past_the_corner_and_back_in_the_scrap() {
    let path = cut(&square(), &jet(loops_of(5.0, 60.0, LoopShape::Triangle))).unwrap();
    // The outline runs clockwise: along the top edge to the right, then
    // down the right edge. The offset edges meet at (101, 101).
    let next = after(&path, (101.0, 101.0));
    assert!(near(next[0], (106.0, 101.0)), "5 mm straight on past the corner: {:?}", &next[..3]);
    assert!(near(next[1], (101.0, 106.0)), "straight across the scrap: {:?}", &next[..3]);
    assert!(near(next[2], (101.0, 101.0)), "back onto the next edge at the corner: {:?}", &next[..3]);
    assert!(next[3].x == 101.0 && next[3].y < 101.0, "then down the right edge, straight: {:?}", next[3]);
    assert_eq!(loop_count(&path, "contour C0"), 4, "{:?}", path.notes);
    // No round join is left: no arc is cut about a part corner.
    assert!(path.moves.iter().all(|m| m.arc.is_none()), "a triangle loop lays no arc");
    // Kerf clearance: every lit point keeps the kerf radius off the part.
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        for (a, b) in m.chords(0.005) {
            assert!(off_square(a) > 0.97 && off_square(b) > 0.97, "the kerf reaches the part at {a:?} / {b:?}");
        }
    }
}

#[test]
fn a_reversed_cut_a_sliver_and_a_start_on_a_corner_are_read_right() {
    // Reversed: the outline runs counter-clockwise, along the bottom
    // edge to the right, then up the right edge.
    let rev = WaterjetParams { reversed: true, ..jet(loops_of(5.0, 60.0, LoopShape::Triangle)) };
    let path = cut(&square(), &rev).unwrap();
    let next = after(&path, (101.0, -1.0));
    assert!(near(next[0], (106.0, -1.0)) && near(next[1], (101.0, -6.0)) && near(next[2], (101.0, -1.0)), "{:?}", &next[..3]);
    assert_eq!(loop_count(&path, "contour C0"), 4);
    // A sliver: its tip turns the cut by about 175 degrees, past what a
    // loop is laid at. The two other corners take theirs.
    let sliver = vec![poly(&[(0.0, 0.0), (100.0, 0.0), (0.0, 8.0)])];
    let path = cut(&sliver, &jet(loops_of(2.0, 60.0, LoopShape::Triangle))).unwrap();
    assert_eq!(loop_count(&path, "contour C0"), 2, "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("takes no corner loop at X100.000 Y0.000 - the corner turns 175.4 degrees")), "{:?}", path.notes);
    // A plasma start pick on a corner: that corner keeps its round join.
    let part = Region::new(square()).unwrap();
    let picks = PathPicks { start: vec![PathPick::xy(Point2::new(100.0, 100.0))], exit: Vec::new(), tabs: Vec::new() };
    let path = plasma_profile_picked(&square(), &[], &part, &torch(loops_of(5.0, 60.0, LoopShape::Triangle)), &picks).unwrap();
    assert_eq!(loop_count(&path, "contour C0"), 3, "{:?}", path.notes);
    assert!(path.notes.iter().any(|n| n.contains("takes no corner loop at X100.000 Y100.000 - the cut starts on that corner")), "{:?}", path.notes);
}

#[test]
fn an_arc_loop_turns_on_one_circle_that_touches_both_edges() {
    let path = cut(&square(), &jet(loops_of(5.0, 60.0, LoopShape::Arc))).unwrap();
    let i = path.moves.iter().position(|m| m.kind == MoveKind::Feed && near(Point2::new(m.to.x, m.to.y), (106.0, 101.0))).expect("the run-out");
    let (first, second, back) = (&path.moves[i + 1], &path.moves[i + 2], &path.moves[i + 3]);
    for m in [first, second] {
        let arc = m.arc.as_ref().expect("the loop is an arc");
        assert!(near(arc.center, (106.0, 106.0)), "the circle touches both offset edges 5 mm out: {:?}", arc.center);
        assert!(arc.ccw, "a clockwise corner takes a counter-clockwise loop");
    }
    assert!(near(Point2::new(first.to.x, first.to.y), (106.0 + 5.0 * 0.5f64.sqrt(), 106.0 + 5.0 * 0.5f64.sqrt())), "{:?}", first.to);
    assert!(near(Point2::new(second.to.x, second.to.y), (101.0, 106.0)), "{:?}", second.to);
    assert!(back.arc.is_none() && near(Point2::new(back.to.x, back.to.y), (101.0, 101.0)), "{:?}", back.to);
    for m in path.moves.iter().filter(|m| m.kind == MoveKind::Feed) {
        for (a, _) in m.chords(0.005) {
            assert!(off_square(a) > 0.97, "the kerf reaches the part at {a:?}");
        }
    }
    assert!(path.notes.iter().any(|n| n.contains("4 corner loop(s) in the scrap (arc")), "{:?}", path.notes);
}

#[test]
fn the_loop_note_reports_the_true_reach_from_the_offset_edge_intersection() {
    let chamfered = vec![poly(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (80.0, 100.0), (0.0, 100.0)])];
    for (contours, shape, angle, reach) in [
        (square(), LoopShape::Triangle, 60.0, "5.000"),
        (square(), LoopShape::Arc, 60.0, "12.071"),
        (chamfered, LoopShape::Arc, 45.0, "25.137"),
    ] {
        let path = cut(&contours, &jet(loops_of(5.0, angle, shape))).unwrap();
        let expected = format!("maximum reach {reach} mm from the offset-edge intersection");
        assert!(path.notes.iter().any(|note| note.contains(&expected)), "{shape:?}: {:?}", path.notes);
    }
}

#[test]
fn only_outside_corners_at_or_past_the_minimum_angle_take_a_loop() {
    // A chamfered plate: three 90 degree corners and two of 45 degrees.
    let chamfered = vec![poly(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (80.0, 100.0), (0.0, 100.0)])];
    let at = |min| loop_count(&cut(&chamfered, &jet(loops_of(5.0, min, LoopShape::Triangle))).unwrap(), "contour C0");
    assert_eq!((at(60.0), at(45.0), at(100.0)), (3, 5, 0));
    // An L: five outside corners and one inside corner, which takes none.
    let ell = vec![poly(&[(0.0, 0.0), (100.0, 0.0), (100.0, 40.0), (40.0, 40.0), (40.0, 100.0), (0.0, 100.0)])];
    assert_eq!(loop_count(&cut(&ell, &jet(loops_of(5.0, 60.0, LoopShape::Triangle))).unwrap(), "contour C0"), 5);
    // A square hole's corners are inside corners of the part.
    let holed = vec![rect(0.0, 0.0, 100.0, 100.0), rect(30.0, 30.0, 70.0, 70.0)];
    let path = cut(&holed, &jet(loops_of(5.0, 60.0, LoopShape::Triangle))).unwrap();
    assert_eq!((loop_count(&path, "contour C0"), loop_count(&path, "contour C1")), (0, 4), "{:?}", path.notes);
    // No loops asked: the plain ride, with its round joins.
    let plain = cut(&square(), &jet(ContourFinish::default())).unwrap();
    assert!(feeds(&plain).iter().all(|q| !near(*q, (101.0, 101.0))) && loop_count(&plain, "contour C0") == 0);
}

#[test]
fn a_loop_beside_a_neighbour_part_is_shortened_then_refused_by_name() {
    let p = jet(loops_of(5.0, 60.0, LoopShape::Triangle));
    // 6 mm of scrap between the parts: the kerf may come to x < 105.025.
    let roomy = vec![rect(0.0, 0.0, 100.0, 100.0), rect(106.0, -50.0, 206.0, 150.0)];
    let path = cut(&roomy, &p).unwrap();
    assert!(
        path.notes.iter().any(|n| n.contains("corner loop at X100.000 Y100.000 shortened to 2.500 mm - the stated 5.000 mm found no room in the scrap")),
        "{:?}",
        path.notes
    );
    let next = after(&path, (101.0, 101.0));
    assert!(near(next[0], (103.5, 101.0)), "the shortened loop: {:?}", next[0]);
    // 2.2 mm between the parts: the two kerfs pass, no loop does.
    let tight = vec![rect(0.0, 0.0, 100.0, 100.0), rect(102.2, -50.0, 202.2, 150.0)];
    assert!(cut(&tight, &jet(ContourFinish::default())).is_ok(), "the plain cuts pass each other");
    let why = cut(&tight, &p).unwrap_err();
    assert!(why.contains("waterjet profile: contour C") && why.contains("the corner loop at X100.000 Y") && why.contains("finds no room in the scrap, even shortened to 0.625 mm"), "{why}");
    assert!(why.contains("neighbour part") && why.contains("turn the corner loops off"), "{why}");
}

#[test]
fn the_overcut_runs_past_the_start_of_each_closed_contour() {
    let over = ContourFinish { corner_loops: None, overcut: 4.0 };
    // Waterjet, and the laser that rides it.
    let (plain, cut4) = (cut(&square(), &jet(ContourFinish::default())).unwrap(), cut(&square(), &jet(over)).unwrap());
    assert!((lit_len(&cut4) - lit_len(&plain) - 4.0).abs() < 1e-6, "{} / {}", lit_len(&cut4), lit_len(&plain));
    let (start, end) = (feeds(&plain).last().copied().unwrap(), feeds(&cut4).last().copied().unwrap());
    assert!(((end.x - start.x).hypot(end.y - start.y) - 4.0).abs() < 1e-6, "the jet goes off 4 mm past the start: {start:?} -> {end:?}");
    assert!(cut4.notes.iter().any(|n| n.contains("contour C0 is cut on 4.000 mm past its start (overcut)")), "{:?}", cut4.notes);
    let part = Region::new(square()).unwrap();
    let beam = |finish| LaserParams {
        kerf: 2.0,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 0.0,
        lead_out: 0.0,
        open_side: OpenSide::Center,
        tabs: None,
        power: 80.0,
        pierce_time: 0.3,
        linearize: None,
        feed: 1500.0,
        clearance_z: 5.0,
        cut_z: 0.0,
        model_excess: 0.0,
        finish,
        leads: Default::default(),
    };
    let lit = |finish| laser_profile(&square(), &[], &part, &beam(finish)).unwrap();
    assert!((lit_len(&lit(over)) - lit_len(&lit(ContourFinish::default())) - 4.0).abs() < 1e-6);
    let looped = lit(loops_of(5.0, 60.0, LoopShape::Arc));
    assert!(looped.notes.iter().any(|n| n.starts_with("laser: contour C0 takes 4 corner loop(s)")), "{:?}", looped.notes);
    // Plasma: the outline and the big hole take the overcut; the small
    // hole keeps its own overburn.
    let circle = |cx: f64, r: f64| {
        Loop::new((0..96).map(|k| std::f64::consts::TAU * f64::from(k) / 96.0).map(|t| Point2::new(cx + r * t.cos(), 50.0 + r * t.sin())).collect()).unwrap()
    };
    let plate = vec![rect(0.0, 0.0, 100.0, 100.0), circle(30.0, 20.0), circle(80.0, 5.0)];
    let part = Region::new(plate.clone()).unwrap();
    let burn = |finish| plasma_profile(&plate, &[], &part, &torch(finish)).unwrap();
    let (plain, cut4) = (burn(ContourFinish::default()), burn(over));
    assert!((lit_len(&cut4) - lit_len(&plain) - 8.0).abs() < 1e-6, "{} / {}", lit_len(&cut4), lit_len(&plain));
    assert_eq!(cut4.notes.iter().filter(|n| n.contains("(overcut)")).count(), 2, "{:?}", cut4.notes);
    assert_eq!(loop_count(&burn(loops_of(5.0, 60.0, LoopShape::Triangle)), "contour C2"), 4);
}

#[test]
fn a_plasma_exit_pick_inside_the_overcut_is_refused_by_name() {
    let (plate, over) = (square(), ContourFinish { corner_loops: None, overcut: 20.0 });
    let part = Region::new(plate.clone()).unwrap();
    let pick = |x: f64, y: f64| vec![PathPick::xy(Point2::new(x, y))];
    // The outline runs clockwise: from (50, 100) along the top to the right.
    let picked = |exit: (f64, f64)| {
        let picks = PathPicks { start: pick(50.0, 100.0), exit: pick(exit.0, exit.1), tabs: Vec::new() };
        plasma_profile_picked(&plate, &[], &part, &torch(over), &picks).map_err(|e| e.to_string())
    };
    let why = picked((60.0, 100.0)).unwrap_err();
    assert!(why.contains("exit point") && why.contains("inside its 20.000 mm overcut"), "{why}");
    assert!(picked((80.0, 100.0)).is_ok(), "an exit past the overcut is the cut's end");
}

#[test]
fn the_door_refuses_each_bad_number_and_the_control_offset_by_name() {
    let bad = |finish: ContourFinish, control: bool| {
        let p = WaterjetParams { control_comp: control, lead_in: 3.0, lead_out: 3.0, lead_shape: LeadShape::Straight, ..jet(finish) };
        cut(&square(), &p).unwrap_err()
    };
    let over = |overcut| ContourFinish { corner_loops: None, overcut };
    assert!(bad(over(-1.0), false).contains("waterjet profile: the overcut must be zero or more (it is -1)"));
    assert!(bad(over(f64::NAN), false).contains("the overcut must be zero or more"));
    for angle in [0.0, 180.0, f64::NAN] {
        assert!(bad(loops_of(5.0, angle, LoopShape::Arc), false).contains("minimum corner angle of the corner loops must lie between 0 and 180 degrees"));
    }
    for size in [0.0, -2.0, f64::INFINITY] {
        assert!(bad(loops_of(size, 60.0, LoopShape::Arc), false).contains("the corner loop size must be a positive number"));
    }
    for finish in [over(2.0), loops_of(5.0, 60.0, LoopShape::Triangle)] {
        assert!(bad(finish, true).contains("turn control compensation (G41/G42) off"), "{}", bad(finish, true));
    }
    assert!(bad(over(1000.0), false).contains("contour C0 walks 406.273 mm all round, shorter than its 1000.000 mm overcut"), "{}", bad(over(1000.0), false));
    let why = plasma_profile(&square(), &[], &Region::new(square()).unwrap(), &torch(over(-1.0))).unwrap_err().to_string();
    assert!(why.contains("plasma profile: the overcut must be zero or more"), "{why}");
}

#[test]
fn a_tabbed_contour_takes_no_loop_and_no_overcut_and_says_so() {
    let tabs = Some(JetTabs { count: 1, width: 6.0, at: vec![Point2::new(50.0, 0.0)], auto: None, overrides: Vec::new(), suppress: Vec::new(), start_offset: 0.0 });
    let finish = ContourFinish { overcut: 4.0, ..loops_of(5.0, 60.0, LoopShape::Triangle) };
    let (plain, asked) = (cut(&square(), &WaterjetParams { tabs: tabs.clone(), ..jet(ContourFinish::default()) }).unwrap(), cut(&square(), &WaterjetParams { tabs, ..jet(finish) }).unwrap());
    assert!((lit_len(&plain) - lit_len(&asked)).abs() < 1e-9, "the tabbed cut is the plain tabbed cut");
    assert!(asked.notes.iter().any(|n| n.contains("contour C0 (tabbed) takes no corner loops and no overcut")), "{:?}", asked.notes);
    assert!(plain.notes.iter().all(|n| !n.contains("corner loops")), "{:?}", plain.notes);
}

#[test]
fn a_finite_loop_size_that_overflows_the_geometry_is_refused_by_name() {
    // #5068 pre-review: 1.5e308 is finite and passes the door, but the
    // arc's centre and midpoint, or the triangle's run across, overflow.
    for shape in [LoopShape::Arc, LoopShape::Triangle] {
        for size in [1.5e308, f64::MAX] {
            let why = cut(&square(), &jet(loops_of(size, 60.0, shape))).map(|p| p.moves.len()).unwrap_err();
            assert!(why.contains("waterjet profile: contour C0: the corner loop at X") && why.contains("gives no finite geometry"), "{shape:?} {size:e}: {why}");
            assert!(why.contains("lower the corner loop size"), "{why}");
        }
    }
    // A large finite size is too long to test for room at the 0.25 mm
    // step, even halved: it is refused by name, never cut (#5068 review).
    let why = cut(&square(), &jet(loops_of(1.0e6, 60.0, LoopShape::Arc))).unwrap_err();
    assert!(why.contains("is too long to test for room, even shortened to 125000.000 mm"), "{why}");
}

#[test]
fn a_loop_too_long_to_sample_densely_is_never_called_clear() {
    // #5068 review, probe (a): a 2 mm disc on the first leg of the
    // top-right loop, half way between two samples of a leg that was
    // sampled 4096 times. The capped test missed it and the kerf went
    // 1 mm into the disc. Now the loop is too long to test: refused.
    let gap = 1.0e5 / 4096.0;
    let cx = 101.0 + gap * 2000.0 + gap * 0.5;
    let disc = Loop::new((0..96).map(|k| std::f64::consts::TAU * f64::from(k) / 96.0).map(|t| Point2::new(cx + t.cos(), 101.0 + t.sin())).collect()).unwrap();
    let plate = vec![rect(0.0, 0.0, 100.0, 100.0), disc];
    for shape in [LoopShape::Triangle, LoopShape::Arc] {
        let why = cut(&plate, &jet(loops_of(1.0e5, 60.0, shape))).map(|p| p.moves.len()).unwrap_err();
        assert!(why.contains("the corner loop at X") && why.contains("is too long to test for room"), "{shape:?}: {why}");
        assert!(why.contains("lower the corner loop size or raise the minimum corner angle"), "{why}");
    }
    // A long size that halves to a leg short enough to sample is cut,
    // shortened, with its note: 2000 mm -> 1000 -> 500 (the triangle's
    // run across, 707 mm, is the longest piece then).
    let path = cut(&square(), &jet(loops_of(2000.0, 60.0, LoopShape::Triangle))).unwrap();
    assert!(path.notes.iter().any(|n| n.contains("shortened to 500.000 mm - the stated 2000.000 mm is too long to test for room")), "{:?}", path.notes);
}

#[test]
fn an_arc_loop_too_long_to_sample_is_shortened_and_never_called_clear() {
    // #5068 review: a 300 mm arc loop turns 270 degrees on a 300 mm
    // circle, 1414 mm of arc: more than 4096 samples at the 0.25 mm
    // step, while its straight legs sample well. It is too long to test
    // and is halved, never cut as stated.
    let path = cut(&square(), &jet(loops_of(300.0, 60.0, LoopShape::Arc))).unwrap();
    assert!(path.notes.iter().any(|n| n.contains("shortened to 150.000 mm - the stated 300.000 mm is too long to test for room")), "{:?}", path.notes);
    assert!(path.moves.iter().filter_map(|m| m.arc.as_ref()).all(|arc| !near(arc.center, (401.0, 401.0))), "the stated 300 mm loop is not cut");
}

#[test]
fn a_neighbour_on_the_ride_onto_the_loop_refuses_the_loop_by_name() {
    // #5068 review: a 30 degree tip at (100, 100). The ride leaves the
    // kerf ring at (100, 101) and runs 3.732 mm on to where the offset
    // edges meet, (103.732, 101), before the loop starts. A small
    // neighbour stands 0.6 mm off the middle of that run: clear of the
    // plain cut and of the loop itself at each size, but the kerf of the
    // ride onto the loop would reach it.
    let tip = poly(&[(0.0, 100.0), (100.0, 100.0), (100.0 - 100.0 * 30f64.to_radians().cos(), 50.0)]);
    let (cx, cy, rad) = (101.866, 101.9, 0.3);
    let disc = Loop::new((0..12).map(|k| std::f64::consts::TAU * f64::from(k) / 12.0).map(|t| Point2::new(cx + rad * t.cos(), cy + rad * t.sin())).collect()).unwrap();
    let plate = vec![tip, disc];
    assert!(cut(&plate, &jet(ContourFinish::default())).is_ok(), "the plain cuts pass each other");
    for shape in [LoopShape::Triangle, LoopShape::Arc] {
        let why = cut(&plate, &jet(loops_of(5.0, 60.0, shape))).map(|p| p.notes).unwrap_err();
        assert!(why.contains("contour C0: the corner loop at X100.000 Y100.000 finds no room in the scrap, even shortened to 0.625 mm"), "{shape:?}: {why}");
    }
    // Without the neighbour the same tip takes its loop, full size.
    let alone = cut(&plate[..1], &jet(loops_of(5.0, 60.0, LoopShape::Triangle))).unwrap();
    assert_eq!(loop_count(&alone, "contour C0"), 3, "{:?}", alone.notes);
    assert!(alone.notes.iter().all(|n| !n.contains("shortened")), "{:?}", alone.notes);
    assert!(feeds(&alone).iter().any(|q| (q.x - (100.0 + 75f64.to_radians().tan() + 5.0)).hypot(q.y - 101.0) < 1e-6), "the loop's run-out past the tip");
}

#[test]
fn a_loop_that_overlaps_the_loop_before_it_is_dropped_by_name() {
    use super::corner::{disjoint, Cut};
    let at = |a: f64, b: f64, x: f64| Cut { a, b, x: Point2::new(x, 0.0), pieces: Vec::new() };
    // Out of walk order on purpose: the guard sorts them first.
    let cuts = vec![at(6.0, 8.0, 3.0), at(1.0, 3.0, 1.0), at(2.5, 4.0, 2.0), at(3.0, 5.0, 2.5)];
    let mut notes = Vec::new();
    let kept: Vec<(f64, f64)> = disjoint(cuts, &mut notes, "waterjet", "contour C0").iter().map(|c| (c.a, c.b)).collect();
    // 2.5..4 starts inside 1..3 and is dropped; 3..5 starts where 1..3 ends.
    assert_eq!(kept, vec![(1.0, 3.0), (3.0, 5.0), (6.0, 8.0)]);
    assert_eq!(notes, vec!["waterjet: contour C0 takes no corner loop at X2.000 Y0.000 - it would overlap the loop before it".to_string()]);
}

#[test]
fn a_fine_kerf_loop_never_passes_over_a_thin_neighbour_between_two_samples() {
    // #5450 (audit probe of #5068): a 0.2 mm kerf, a 10 mm triangle loop
    // and a neighbour part 0.06 mm across on the loop's leg at Y100.1,
    // half way between two 0.25 mm samples. The kerf ran 0.1 mm over it.
    let (cx, cy, rad) = (105.225, 100.1, 0.03);
    let disc = Loop::new((0..12).map(|k| std::f64::consts::TAU * f64::from(k) / 12.0).map(|t| Point2::new(cx + rad * t.cos(), cy + rad * t.sin())).collect()).unwrap();
    let plate = vec![rect(0.0, 0.0, 100.0, 100.0), disc];
    for reversed in [false, true] {
        let p = WaterjetParams { kerf: 0.2, reversed, ..jet(loops_of(10.0, 60.0, LoopShape::Triangle)) };
        let path = cut(&plate, &p).unwrap();
        assert!(
            path.notes.iter().any(|n| n.contains("corner loop at X100.000 Y100.000 shortened to 5.000 mm - the stated 10.000 mm found no room in the scrap")),
            "reversed {reversed}: {:?}",
            path.notes
        );
        // The lit kerf centre stays a kerf radius (0.1) off the
        // neighbour, less the 0.025 mm kerf tolerance. The neighbour's
        // own cut (its chords near the disc) is left out.
        let least = path
            .moves
            .iter()
            .filter(|m| m.kind == MoveKind::Feed)
            .flat_map(|m| m.chords(0.0005))
            .filter(|(a, b)| (a.x - cx).hypot(a.y - cy) > 1.0 && (b.x - cx).hypot(b.y - cy) > 1.0 || (a.y - cy).abs() < 1e-6 && (b.y - cy).abs() < 1e-6)
            .map(|(a, b)| {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let dd = dx * dx + dy * dy;
                let t = if dd > 0.0 { (((cx - a.x) * dx + (cy - a.y) * dy) / dd).clamp(0.0, 1.0) } else { 0.0 };
                (a.x + t * dx - cx).hypot(a.y + t * dy - cy) - rad
            })
            .fold(f64::INFINITY, f64::min);
        assert!(least >= 0.1 - 0.025 - 1e-6, "reversed {reversed}: least kerf-centre clearance {least:.4} mm");
    }
}
