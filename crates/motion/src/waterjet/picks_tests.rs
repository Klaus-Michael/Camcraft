//! The waterjet cut under the user's start and exit picks (#3983): a
//! start pick beside the corner and edge starts, the tight-hole rule, an
//! open run, and the laser's voice. The holed-plate cases and the tabs are
//! pinned through the application (`start_exit_shared/waterjet.rs`); a
//! cut with no pick is pinned byte for byte by `compat_fixtures`.
//!
//! Provenance: our own fixtures.

use super::*;
use crate::cl::{MoveKind, Toolpath};
use crate::path_picks::{PathPick, PathPicks};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64, n: u32) -> Loop {
    Loop::new((0..n).map(|k| {
        let t = std::f64::consts::TAU * f64::from(k) / f64::from(n);
        Point2::new(cx + r * t.cos(), cy + r * t.sin())
    }).collect()).unwrap()
}

/// A 1 mm kerf, 3 mm arc lead-in and 2 mm lead-out, cut at Z0.
fn params() -> WaterjetParams {
    WaterjetParams {
        kerf: 1.0,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 3.0,
        lead_out: 2.0,
        open_side: OpenSide::Center,
        tabs: None,
        pierce_time: 1.5,
        abrasive_delay: 0.5,
        linearize: None,
        feed: 300.0,
        clearance_z: 10.0,
        cut_z: 0.0,
        model_excess: 0.0,
        voice: crate::sheet::Voice::WATERJET,
        finish: Default::default(),
        leads: Default::default(),
    }
}

fn start(x: f64, y: f64) -> PathPicks {
    PathPicks { start: vec![PathPick::xy(Point2::new(x, y))], exit: Vec::new(), tabs: Vec::new() }
}

fn exit(x: f64, y: f64) -> PathPicks {
    PathPicks { start: Vec::new(), exit: vec![PathPick::xy(Point2::new(x, y))], tabs: Vec::new() }
}

/// A 100 x 60 slab, no hole.
fn slab() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0)];
    let part = Region::new(loops.clone()).unwrap();
    (loops, part)
}

fn refusal(r: Result<Toolpath, GenError>) -> String {
    r.expect_err("refused by name").to_string()
}

fn near(q: crate::geometry::Point3, x: f64, y: f64) -> bool {
    (q.x - x).abs() < 1e-6 && (q.y - y).abs() < 1e-6
}

/// The first lit move: its start is the pierce.
fn first_lit(path: &Toolpath) -> usize {
    path.moves.iter().position(|m| m.kind != MoveKind::Rapid).expect("a lit move")
}

#[test]
fn a_start_pick_wins_over_the_corner_start() {
    let (loops, part) = slab();
    let p = WaterjetParams { leads: LeadPlan { corner_start: true, ..Default::default() }, ..params() };
    let path = waterjet_profile_picked(&loops, &[], &part, &p, &start(50.0, 0.0), None).unwrap();
    let on = first_lit(&path);
    let landing = path.moves[on..].iter().position(|m| near(m.to, 50.0, -0.5)).expect("the cut reaches the pick") + on;
    assert!(path.moves[on..landing].iter().all(|m| m.to.y < -0.5 + 1e-9), "the lead-in stays in the scrap below the slab");
    assert!(path.notes.iter().any(|n| n.contains("starts at the start point (50.000, 0.000)")), "{:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.contains("outside corner")), "the corner start is not used: {:?}", path.notes);
}

#[test]
fn an_edge_start_leads_in_from_off_the_plate_to_the_start_pick() {
    let (loops, part) = slab();
    let plate = Region::new(vec![rect(-10.0, -15.0, 150.0, 100.0)]).unwrap();
    let p = WaterjetParams { leads: LeadPlan { edge_start: true, ..Default::default() }, ..params() };
    let path = waterjet_profile_picked(&loops, &[], &part, &p, &start(0.0, 40.0), Some(&plate)).unwrap();
    let on = first_lit(&path);
    let (pierce, s) = (path.moves[on].from, path.moves[on].to);
    assert!(near(s, -0.5, 40.0), "the straight lead-in lands on the pick: {s:?}");
    assert!(near(pierce, -10.5, 40.0), "the pierce stands off the plate: {pierce:?}");
    // A start pick on the far side of a part from every plate edge: refused by name.
    let framed = Region::new(vec![rect(0.0, 0.0, 100.0, 100.0), rect(20.0, 20.0, 80.0, 80.0), rect(40.0, 40.0, 60.0, 60.0)]).unwrap();
    let island = vec![rect(40.0, 40.0, 60.0, 60.0)];
    let why = refusal(waterjet_profile_picked(&island, &[], &framed, &p, &start(50.0, 40.0), Some(&plate)));
    assert!(why.contains("start point (50.000, 40.000): the edge start of contour C0 finds no clear straight path"), "{why}");
}

/// A Ø2.4 hole with a 40 mm lead-in: no lead has room even shortened, so
/// with no pick it is pierced at its centre (`compat_fixtures`). A pick
/// asks for a pierce at the lead-in's start or a jet off at the
/// lead-out's end: neither is there, so each is refused by name.
#[test]
fn a_pick_on_a_tight_hole_is_refused_by_name() {
    let loops = vec![rect(0.0, 0.0, 60.0, 40.0), circle(30.0, 20.0, 1.2, 48)];
    let part = Region::new(loops.clone()).unwrap();
    let p = WaterjetParams { lead_in: 40.0, lead_out: 4.0, ..params() };
    let auto = waterjet_profile_picked(&loops, &[], &part, &p, &PathPicks::default(), None).unwrap();
    assert!(auto.notes.iter().any(|n| n.contains("is a tight hole")), "{:?}", auto.notes);
    let why = refusal(waterjet_profile_picked(&loops, &[], &part, &p, &start(31.2, 20.0), None));
    assert!(why.contains("start point (31.200, 20.000): the lead-in of contour C0 finds no room"), "{why}");
    let why = refusal(waterjet_profile_picked(&loops, &[], &part, &p, &exit(31.2, 20.0), None));
    assert!(why.contains("exit point (31.200, 20.000): contour C0 is a tight hole"), "{why}");
}

#[test]
fn a_pick_with_open_runs_only_and_a_pick_in_the_laser_voice_are_refused_by_name() {
    let run = vec![vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0)]];
    let why = refusal(waterjet_profile_picked(&[], &run, &Region::empty(), &params(), &start(10.0, 0.0), None));
    assert!(why.contains("waterjet profile: start point (10.000, 0.000): a start point is taken on a closed contour only"), "{why}");
    // The shared assignment speaks in the voice of the cut that reads it.
    let (loops, part) = slab();
    let beam = WaterjetParams { voice: crate::sheet::Voice::LASER, ..params() };
    let why = refusal(waterjet_profile_picked(&loops, &[], &part, &beam, &start(50.0, 30.0), None));
    assert!(why.contains("laser profile: start point (50.000, 30.000) is"), "{why}");
}
