//! The path rules and action points of the waterjet and laser profiles
//! (#5052): the corner slowdown and an action point's slowed stretch on
//! both kinds, the THC lock, a named signal and G41/G42 refused by name,
//! and the path with no rule left exactly as it was.

use super::*;
use crate::cl::{Move, MoveKind, Toolpath};
use crate::laser::{laser_profile, laser_profile_ruled, LaserParams};
use crate::sheet::rules::{ActionPoint, CornerRule};

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).unwrap()
}

fn circle(cx: f64, cy: f64, r: f64) -> Loop {
    Loop::new(
        (0..96)
            .map(|k| {
                let t = std::f64::consts::TAU * f64::from(k) / 96.0;
                Point2::new(cx + r * t.cos(), cy + r * t.sin())
            })
            .collect(),
    )
    .unwrap()
}

const FEED: f64 = 300.0;
const BEAM_FEED: f64 = 1500.0;
const CORNERS: [(f64, f64); 4] = [(0.0, 0.0), (100.0, 0.0), (100.0, 60.0), (0.0, 60.0)];

fn jet() -> WaterjetParams {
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
        feed: FEED,
        clearance_z: 10.0,
        cut_z: 0.0,
        model_excess: 0.0,
        voice: Voice::WATERJET,
        finish: Default::default(),
        leads: Default::default(),
    }
}

fn beam() -> LaserParams {
    LaserParams {
        kerf: 0.2,
        control_comp: false,
        reversed: false,
        lead_shape: LeadShape::Arc,
        lead_in: 2.0,
        lead_out: 1.0,
        open_side: OpenSide::Center,
        tabs: None,
        power: 80.0,
        pierce_time: 0.3,
        linearize: None,
        feed: BEAM_FEED,
        clearance_z: 5.0,
        cut_z: 0.0,
        model_excess: 0.0,
        finish: Default::default(),
        leads: Default::default(),
    }
}

/// A 100 x 60 plate with a O40 hole: its outline has four 90 degree
/// corners, the hole none.
fn plate() -> (Vec<Loop>, Region) {
    let loops = vec![rect(0.0, 0.0, 100.0, 60.0), circle(30.0, 30.0, 20.0)];
    let part = Region::new(loops.clone()).unwrap();
    (loops, part)
}

fn jet_cut(rules: &PathRules) -> Result<Toolpath, GenError> {
    let (loops, part) = plate();
    waterjet_profile_ruled(&loops, &[], &part, &jet(), rules)
}

fn beam_cut(rules: &PathRules) -> Result<Toolpath, GenError> {
    let (loops, part) = plate();
    laser_profile_ruled(&loops, &[], &part, &beam(), rules)
}

fn corner_rule(thc_lock: bool) -> PathRules {
    PathRules { corner: Some(CornerRule { angle: 100.0, feed: 0.5, before: 2.0, after: 2.0, thc_lock, dwell: None }), ..PathRules::default() }
}

/// An action point on the left edge of the outline, 5 mm long.
fn action(feed: f64, thc_lock: bool, signal: Option<&str>) -> PathRules {
    PathRules {
        actions: vec![ActionPoint { at: Point2::new(0.0, 30.0), length: 5.0, feed, thc_lock, signal: signal.map(Into::into) }],
        ..PathRules::default()
    }
}

fn lit(path: &Toolpath) -> Vec<&Move> {
    path.moves.iter().filter(|m| m.kind != MoveKind::Rapid).collect()
}

fn at_feed(path: &Toolpath, f: f64) -> Vec<&Move> {
    lit(path).into_iter().filter(|m| m.feed.is_some_and(|g| (g - f).abs() < 1e-9)).collect()
}

fn near_corner(m: &Move) -> bool {
    CORNERS.iter().any(|&(x, y)| (m.to.x - x).hypot(m.to.y - y) <= 3.0)
}

fn line_len(ms: &[&Move]) -> f64 {
    ms.iter().map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum()
}

/// The corner rule slows the cut around each corner of the outline, and
/// nowhere else; every lit move keeps one of the two feeds.
fn assert_corners_slowed(path: &Toolpath, feed: f64, short: &str) {
    let slow = at_feed(path, feed * 0.5);
    assert!(!slow.is_empty(), "no slowed move: {:?}", path.notes);
    assert!(slow.iter().all(|m| near_corner(m)), "a slowed move far from every corner");
    for (x, y) in CORNERS {
        assert!(slow.iter().any(|m| (m.to.x - x).hypot(m.to.y - y) <= 3.0), "corner ({x}, {y}) is not slowed");
    }
    assert_eq!(slow.len() + at_feed(path, feed).len(), lit(path).len(), "a lit move at another feed");
    let said = format!("{short}: path rules - 4 corner(s) found");
    assert!(path.notes.iter().any(|n| n.starts_with(&said)), "{:?}", path.notes);
    assert!(!path.notes.iter().any(|n| n.contains("THC")), "no THC words on a cut with no THC: {:?}", path.notes);
}

/// The action point slows 5 mm of the outline's left edge, from the
/// point nearest the pick.
fn assert_action_slowed(path: &Toolpath, feed: f64, kerf: f64) {
    let slow = at_feed(path, feed * 0.3);
    assert!((line_len(&slow) - 5.0).abs() < 0.01, "slowed length {}", line_len(&slow));
    assert!(slow.iter().all(|m| (m.to.x + kerf * 0.5).abs() < 1e-6), "the slowed stretch rides the left edge");
    let first = slow.first().expect("a slowed move");
    assert!((first.from.y - 30.0).abs() < 0.01, "it starts at the pick: {:?}", first.from);
}

#[test]
fn waterjet_corner_rule_slows_the_feed_at_each_corner() {
    let path = jet_cut(&corner_rule(false)).unwrap();
    assert_corners_slowed(&path, FEED, "waterjet");
}

#[test]
fn waterjet_action_point_slows_its_stretch() {
    let path = jet_cut(&action(0.3, false, None)).unwrap();
    assert_action_slowed(&path, FEED, 1.0);
    assert!(path.notes.iter().any(|n| n.starts_with("waterjet: action point A1 lies on contour C1")), "{:?}", path.notes);
}

#[test]
fn laser_corner_rule_and_action_point_slow_the_beam() {
    let path = beam_cut(&corner_rule(false)).unwrap();
    assert_corners_slowed(&path, BEAM_FEED, "laser");
    let path = beam_cut(&action(0.3, false, None)).unwrap();
    assert_action_slowed(&path, BEAM_FEED, 0.2);
    assert!(path.notes.iter().any(|n| n.starts_with("laser: action point A1")), "{:?}", path.notes);
}

#[test]
fn a_thc_lock_is_refused_by_name_on_waterjet_and_laser() {
    let small = PathRules { small_hole_thc_lock: true, ..PathRules::default() };
    for (rules, rule) in [(corner_rule(true), "corner rule"), (small, "small-hole rule"), (action(1.0, true, None), "action point A1")] {
        let why = jet_cut(&rules).unwrap_err().to_string();
        assert!(why.contains("waterjet profile: path rules:") && why.contains(rule) && why.contains("THC"), "{why}");
        let why = beam_cut(&rules).unwrap_err().to_string();
        assert!(why.contains("laser profile: path rules:") && why.contains(rule) && why.contains("THC"), "{why}");
    }
}

#[test]
fn a_named_signal_is_refused_by_name_until_the_jet_has_a_record() {
    let rules = action(1.0, false, Some("MARK"));
    let why = jet_cut(&rules).unwrap_err().to_string();
    assert!(why.contains("waterjet profile: path rules:") && why.contains("signal MARK"), "{why}");
    let why = beam_cut(&rules).unwrap_err().to_string();
    assert!(why.contains("laser profile: path rules:") && why.contains("signal MARK"), "{why}");
}

/// #5053: the plasma's corner dwell has no record on the jet or the beam:
/// refused by name, never dropped.
#[test]
fn a_corner_dwell_is_refused_by_name_on_waterjet_and_laser() {
    let mut rules = corner_rule(false);
    if let Some(c) = rules.corner.as_mut() {
        c.dwell = Some(0.5);
    }
    let why = jet_cut(&rules).unwrap_err().to_string();
    assert!(why.contains("waterjet profile: path rules:") && why.contains("corner dwell"), "{why}");
    let why = beam_cut(&rules).unwrap_err().to_string();
    assert!(why.contains("laser profile: path rules:") && why.contains("corner dwell"), "{why}");
}

#[test]
fn control_compensation_refuses_the_rules_by_name() {
    let (loops, part) = plate();
    let p = WaterjetParams { control_comp: true, lead_shape: LeadShape::Straight, ..jet() };
    let why = waterjet_profile_ruled(&loops, &[], &part, &p, &corner_rule(false)).unwrap_err().to_string();
    assert!(why.contains("waterjet profile: path rules:") && why.contains("G41/G42"), "{why}");
    assert!(waterjet_profile_ruled(&loops, &[], &part, &p, &PathRules::default()).is_ok(), "no rule, no refusal");
}

#[test]
fn no_rule_leaves_the_jet_path_unchanged() {
    let (loops, part) = plate();
    let none = PathRules::default();
    assert_eq!(waterjet_profile_ruled(&loops, &[], &part, &jet(), &none).unwrap(), waterjet_profile(&loops, &[], &part, &jet()).unwrap());
    assert_eq!(laser_profile_ruled(&loops, &[], &part, &beam(), &none).unwrap(), laser_profile(&loops, &[], &part, &beam()).unwrap());
    assert_eq!(at_feed(&jet_cut(&none).unwrap(), FEED).len(), lit(&jet_cut(&none).unwrap()).len(), "every lit move at the cut feed");
}
