//! #8471: with tabs and Blend turns the ramp between two levels keeps its
//! angle. The rounded ring is shorter than the ring that was drawn, so laps
//! that were counted on the drawn ring made the ramp too steep.
//!
//! Gate map (#8471): covers camcraft_motion::machining2d (tab_round, contour_link).
//! Provenance: found in the review of PR #8487; our own test, no vendor material.

use camcraft_motion::approach::Approach;
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

use super::contour_tab_lead_depth::{R, STEPDOWN, TOP, deepest, params};

fn square(at: f64, size: f64) -> Vec<Point2> {
    [(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)].iter().map(|&(x, y)| Point2::new(at + x, at + y)).collect()
}

fn region(loops: Vec<Vec<Point2>>) -> Region {
    Region::new(loops.into_iter().map(|l| Loop::new(l).unwrap()).collect()).unwrap()
}

/// A protected block far from the part: the "Do not touch" emitter runs and
/// has nothing to keep clear of.
fn far() -> AvoidSpec {
    let tri = Triangle::new(Point3::new(200.0, 200.0, 0.0), Point3::new(210.0, 200.0, 0.0), Point3::new(200.0, 210.0, 10.0));
    let cutter = Cutter::flat(&ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 30.0, holder_radius: 14.0, holder_len: 20.0 });
    AvoidSpec { items: vec![AvoidItem { label: "far block".into(), tris: vec![tri], edges: vec![] }], cutter, clearance: 1.0 }
}

/// The steepest feed that goes down in the stock and also moves in XY, in
/// degrees, and how many such feeds there are.
fn steepest(t: &Toolpath) -> (f64, usize) {
    let down = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z <= TOP + 1e-9 && m.to.z < m.from.z - 1e-9);
    let slopes: Vec<f64> = down
        .map(|m| (m.from.z - m.to.z, m.segments3(0.001).iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum::<f64>()))
        .filter(|&(_, run)| run > 1e-6)
        .map(|(dz, run)| dz.atan2(run).to_degrees())
        .collect();
    (slopes.iter().copied().fold(0.0, f64::max), slopes.len())
}

/// The angle that `laps` laps of a square ring with the side `side` just hold.
fn angle(side: f64, laps: f64) -> f64 {
    STEPDOWN.atan2(4.0 * side * laps).to_degrees() * 1.0001
}

fn blended(entry: Entry3D, transition: Option<Entry3D>, deg: f64) -> ContourParams {
    let approach = Approach { tool_flute: 25.0, ramp_angle: deg, ..Approach::DEFAULT };
    let links = Links { level: Link::KeepDown, transition, ramp_angle: deg, approach, ..Links::PLANAR };
    ContourParams { blend_turns: true, entry, links, tab_count: 2, tab_height: 1.0, lead: Lead::None, ..params() }
}

#[test]
fn each_ramp_on_a_rounded_ring_holds_the_ramp_angle() {
    // The shape, its side, and the side of the ring that the center walks.
    let shapes = [
        ("frame", region(vec![square(0.0, 60.0), square(13.0, 34.0).into_iter().rev().collect()]), Side::Outside, 28.0),
        ("plate", region(vec![square(0.0, 60.0)]), Side::Inside, 54.0),
        ("small pocket", region(vec![square(0.0, 20.0)]), Side::Inside, 14.0),
    ];
    // Between the levels: only a ramp has an angle to hold. (A tool that is
    // not center cutting ramps there too, but each tab refuses it by name.)
    let arms = [
        ("ramp", Entry3D::Ramp, None),
        ("plunge, then ramp", Entry3D::Plunge, Some(Entry3D::Ramp)),
        ("helix", Entry3D::Ramp, Some(Entry3D::Helix)),
        ("arc", Entry3D::Ramp, Some(Entry3D::Arc)),
    ];
    let far = far();
    let (mut bad, mut cut, mut ramps) = (Vec::new(), 0, 0);
    for (name, region, side, ring) in &shapes {
        for (arm, entry, transition) in arms {
            for laps in [1.0, 2.0] {
                for radius in [None, Some(1.0)] {
                    for (climb, lead) in [(true, Lead::None), (false, Lead::Linear { length: 5.0 })] {
                        let deg = angle(*ring, laps);
                        let p = ContourParams { side: *side, climb, lead, blend_radius: radius, ..blended(entry, transition, deg) };
                        for (emitter, t) in [("usual", contour(region, &p)), ("Do not touch", contour_avoid(region, &p, &far))] {
                            let t = t.unwrap_or_else(|e| panic!("{name}, {arm}, {emitter}: {e:?}"));
                            let (steep, n) = steepest(&t);
                            let ramp = !matches!(transition, Some(Entry3D::Helix | Entry3D::Arc));
                            (cut, ramps) = (cut + 1, ramps + if ramp { n } else { 0 });
                            let (deep, _) = deepest(&t);
                            if ramp && steep > deg + 1e-6 || deep > STEPDOWN + 1e-6 {
                                bad.push(format!("{name}, {arm}, {laps} laps, radius {radius:?}, climb {climb}, {emitter}: {steep:.4} deg at a limit of {deg:.4}, {deep:.3} mm deep"));
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(ramps >= 1000, "the paths ramp: {ramps} feeds");
    assert!(bad.is_empty(), "{} of {cut}\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn a_rounded_ring_that_is_too_short_for_the_ramp_retracts_and_says_so() {
    // 64 laps are the most that a ramp takes. The drawn ring just holds the
    // angle with them, the rounded one does not.
    let deg = angle(14.0, 64.0);
    let pocket = region(vec![square(0.0, 20.0)]);
    let short = |p: &ContourParams| {
        let t = contour(&pocket, p).expect("the small pocket");
        (t.notes.iter().any(|n| n.contains("no stay-down ramp") && n.contains("too short")), steepest(&t).0)
    };
    let p = blended(Entry3D::Plunge, Some(Entry3D::Ramp), deg);
    assert!(!short(&ContourParams { blend_turns: false, ..p.clone() }).0, "the drawn ring holds the ramp");
    let (said, steep) = short(&p);
    assert!(said, "the refusal has its name");
    assert!(steep <= deg + 1e-6, "{steep:.4} deg at a limit of {deg:.4}");
}
