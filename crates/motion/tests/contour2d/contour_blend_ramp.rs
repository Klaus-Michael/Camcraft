//! #8330: 2D Contour that stays down between its levels with Blend turns
//! on. A level leaves stock in the inside corners that it rounds, so the
//! descent to the next level runs along the rounded path, not along the
//! sharp ring: no feed cuts deeper than one stepdown.
//!
//! Provenance: our own fixtures and a plain raster height map of the
//! stock (public milling handbooks); no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour, contour_link,
//! contour_stay_ramp).

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

const R: f64 = 3.0;
const TOP: f64 = 36.5;
const STEPDOWN: f64 = 4.0;
/// The height map: its half width and its cell (mm).
const HALF: f64 = 42.0;
const CELL: f64 = 0.25;
/// The rim that the measure leaves out: arcs are read as 0.005 mm chords.
const RIM: f64 = 0.02;

pub(super) fn ring(pts: &[(f64, f64)]) -> Loop {
    Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")
}

/// 60 x 60 with a 34 x 34 through hole: the ring in the hole has four
/// inside corners.
pub(super) fn frame() -> Region {
    let outer = ring(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 30.0), (-30.0, 30.0)]);
    let hole = ring(&[(-17.0, -17.0), (-17.0, 17.0), (17.0, 17.0), (17.0, -17.0)]);
    Region::new(vec![outer, hole]).expect("frame")
}

/// One ring with one inside corner.
pub(super) fn l_shape() -> Region {
    let l = ring(&[(-30.0, -30.0), (30.0, -30.0), (30.0, 0.0), (0.0, 0.0), (0.0, 30.0), (-30.0, 30.0)]);
    Region::new(vec![l]).expect("L shape")
}

pub(super) fn params(arm: Entry3D, blend_turns: bool, links: Links) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: TOP + 15.0,
        retract_z: TOP + 5.0,
        top_z: TOP,
        bottom_z: 26.0,
        stepdown: STEPDOWN,
        feed: 500.0,
        plunge_feed: 100.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: arm,
        helix_radius: 2.0,
        blend_turns,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

pub(super) fn keep_down(arm: Entry3D) -> Links {
    Links { level: Link::KeepDown, transition: Some(arm), ..Links::PLANAR }
}

/// The deepest axial engagement of a cutting move on the height map that
/// the moves before it left, and that move.
fn deepest_feed(t: &Toolpath) -> (f64, Option<Move>) {
    let n = (2.0 * HALF / CELL) as usize;
    let at = |i: usize| -HALF + (i as f64 + 0.5) * CELL;
    let first = |v: f64| (((v - R + HALF) / CELL).floor().max(0.0)) as usize;
    let end = |v: f64| ((((v + R + HALF) / CELL).ceil()).max(0.0) as usize).min(n);
    let mut height = vec![TOP; n * n];
    let mut worst = (0.0, None);
    for m in t.moves.iter().filter(|m| m.kind != MoveKind::Rapid) {
        let chords = m.chords(0.005);
        let len: f64 = chords.iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
        let mut run = 0.0;
        for (a, b) in chords {
            let l = (b.x - a.x).hypot(b.y - a.y);
            let k = (l / (CELL * 0.5)).ceil().max(1.0) as usize;
            for s in 0..=k {
                let u = s as f64 / k as f64;
                let (x, y) = (a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u);
                let f = if len > 0.0 { (run + l * u) / len } else { u };
                let z = m.from.z + (m.to.z - m.from.z) * f;
                for j in first(y)..end(y) {
                    for i in first(x)..end(x) {
                        let d = (at(i) - x).hypot(at(j) - y);
                        let h = &mut height[j * n + i];
                        if d > R || *h <= z {
                            continue;
                        }
                        if d <= R - RIM && *h - z > worst.0 {
                            worst = (*h - z, Some(*m));
                        }
                        *h = z;
                    }
                }
            }
            run += l;
        }
    }
    worst
}

pub(super) fn assert_one_stepdown(t: &Toolpath, case: &str) {
    let (deep, m) = deepest_feed(t);
    assert!(deep > 1.0, "{case}: the measure must see the cut ({deep:.3})");
    assert!(deep <= STEPDOWN + 1e-6, "{case}: a feed cuts {deep:.3} mm deep: {m:?}, notes {:?}", t.notes);
}

/// The feeds that descend, with their XY length.
fn descents(t: &Toolpath) -> Vec<(Move, f64)> {
    let feeds = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z - m.to.z > 1e-9);
    feeds.map(|m| (*m, m.chords(0.0005).iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum())).collect()
}

/// Retracts between the first and the last cut of one ring. The entry ramp
/// starts in the air just over the stock top: that is not a retract.
pub(super) fn lifts(t: &Toolpath) -> usize {
    let first = t.moves.iter().position(|m| m.kind == MoveKind::Feed).expect("a cut");
    let last = t.moves.iter().rposition(|m| m.kind == MoveKind::Feed).expect("a cut");
    t.moves[first..last].iter().filter(|m| m.to.z >= TOP + 5.0 - 1e-6).count()
}

#[test]
fn a_kept_down_descent_cuts_one_stepdown_with_and_without_blend_turns() {
    for (name, region) in [("frame", frame()), ("L shape", l_shape())] {
        for arm in [Entry3D::Ramp, Entry3D::Helix] {
            for (blend, climb) in [(true, true), (true, false), (false, true)] {
                let p = ContourParams { climb, ..params(arm, blend, keep_down(arm)) };
                let t = contour(&region, &p).expect("a legal contour");
                let case = format!("{name}, {arm:?}, blend {blend}, climb {climb}");
                assert!(t.is_chained() && t.all_finite(), "{case}");
                assert!(!t.notes.iter().any(|n| n.contains("no stay-down")), "{case}: it stays down: {:?}", t.notes);
                assert_one_stepdown(&t, &case);
                // The rounded corners of the ramp are arcs with a Z word.
                let helical = descents(&t).iter().filter(|(m, _)| m.arc.is_some() && m.to.z < TOP - STEPDOWN - 1e-6).count();
                assert_eq!(helical > 0, blend, "{case}: {helical} helical descents");
            }
        }
    }
}

#[test]
fn the_auto_level_link_cuts_one_stepdown_on_a_ring_with_an_inside_corner() {
    let approach = Approach { stay_down_closed: true, tool_flute: 30.0, ..Approach::DEFAULT };
    let t = contour(&l_shape(), &params(Entry3D::Ramp, true, Links { approach, ..Links::PLANAR })).expect("a legal contour");
    assert_eq!(lifts(&t), 0, "Auto stays down on one closed ring");
    assert_one_stepdown(&t, "L shape, Auto");
}

/// The rounded ring is shorter than the sharp one, so the ramp takes a lap
/// more where one lap of the sharp ring just holds the angle.
#[test]
fn the_ramp_on_the_rounded_ring_holds_the_ramp_angle() {
    let sharp: f64 = 4.0 * 28.0;
    let angle = (STEPDOWN / (sharp - 0.05)).atan().to_degrees();
    let links = Links { ramp_angle: angle, ..keep_down(Entry3D::Ramp) };
    let t = contour(&frame(), &params(Entry3D::Ramp, true, links)).expect("a legal contour");
    let hole = |m: &Move| m.to.x.abs() < 15.0 && m.to.y.abs() < 15.0 && m.from.z < TOP - STEPDOWN + 1e-6;
    let ramps: Vec<_> = descents(&t).into_iter().filter(|(m, _)| hole(m)).collect();
    assert!(!ramps.is_empty(), "the ring in the hole is ramped");
    for (m, len) in ramps {
        let deg = ((m.from.z - m.to.z) / len).atan().to_degrees();
        assert!(deg <= angle + 1e-3, "{deg:.4} deg over {angle:.4}: {m:?}");
    }
    assert_one_stepdown(&t, "frame, ramp angle");
}

/// With tabs the ring comes rounded to the ramp (#8471), so no corner of the
/// pass leaves its vertices. The laps still count on that shorter ring.
#[test]
fn the_ramp_on_a_tabbed_rounded_ring_holds_the_ramp_angle() {
    let sharp: f64 = 4.0 * 28.0;
    let angle = (STEPDOWN / (sharp - 0.05)).atan().to_degrees();
    let links = Links { ramp_angle: angle, ..keep_down(Entry3D::Ramp) };
    let p = ContourParams { tab_count: 2, tab_width: 4.0, tab_height: 1.0, ..params(Entry3D::Ramp, true, links) };
    let t = contour(&frame(), &p).expect("a legal contour");
    let hole = |m: &Move| m.to.x.abs() < 15.0 && m.to.y.abs() < 15.0 && m.from.z < TOP - STEPDOWN + 1e-6 && m.to.z > 28.5 - 1e-6;
    let ramps: Vec<_> = descents(&t).into_iter().filter(|(m, len)| hole(m) && *len > 1e-6).collect();
    assert!(!ramps.is_empty(), "the ring in the hole is ramped: {:?}", t.notes);
    for (m, len) in ramps {
        let deg = ((m.from.z - m.to.z) / len).atan().to_degrees();
        assert!(deg <= angle + 1e-3, "{deg:.4} deg over {angle:.4}: {m:?}");
    }
    assert_one_stepdown(&t, "frame, tabs, ramp angle");
}

/// Where the rounded ring needs more laps than the ramp may take, the level
/// lifts and enters from above, by name.
#[test]
fn a_rounded_ring_too_short_for_the_angle_lifts_by_name() {
    let angle = (STEPDOWN / (64.0 * 112.0 - 1.0)).atan().to_degrees();
    let links = Links { ramp_angle: angle, ..keep_down(Entry3D::Ramp) };
    let t = contour(&frame(), &params(Entry3D::Ramp, true, links)).expect("a legal contour");
    assert!(t.notes.iter().any(|n| n.contains("rounded corners is too short")), "{:?}", t.notes);
    assert!(t.is_chained() && t.all_finite());
    assert_one_stepdown(&t, "frame, 64 laps");
}
