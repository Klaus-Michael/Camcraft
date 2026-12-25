//! #8330 and #8795 together: the ramp on the rounded ring and the feed back
//! to a stay-down arc, where one of them alone leaves a cut that is too
//! deep; the same descents beside a "Do not touch" item; and the named
//! stand-ins. No feed cuts deeper than one stepdown.
//!
//! Provenance: the test rows on PR #8337 and PR #8824, our own fixtures and
//! the height map of `contour_blend_ramp`; no vendor material consulted.
//!
//! Gate map: covers camcraft_motion::machining2d (contour_link,
//! contour_way_cut, contour_stay_ramp, contour_avoid_emit).

use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::Region;
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour, contour_avoid};

use super::contour_blend_arc::{arc_params, box_item};
use super::contour_blend_ramp::{assert_one_stepdown, frame, keep_down, l_shape, lifts, params, ring};

/// A through hole of `w` x `h` mm, cut inside.
fn hole(w: f64, h: f64) -> Region {
    let (x, y) = (w * 0.5, h * 0.5);
    Region::new(vec![ring(&[(-x, -y), (x, -y), (x, y), (-x, y)])]).expect("hole")
}

/// `p` with a tool that may not plunge, and a ramp at `angle` degrees.
fn no_plunge(mut p: ContourParams, angle: f64) -> ContourParams {
    p.links.approach.center_cutting = false;
    p.links.ramp_angle = angle;
    p
}

/// Row A, and the refusal of the "Do not touch" emitter: a ramp that needs
/// more than 64 laps lifts, by name, and the item far away changes nothing.
#[test]
fn a_refused_ramp_lifts_the_same_way_beside_a_do_not_touch_item() {
    let angle = (4.0_f64 / (64.0 * 112.0 - 1.0)).atan().to_degrees();
    let far = box_item([200.0, 0.0, 10.0], [204.0, 4.0, 30.0]);
    for lead in [Lead::None, Lead::Linear { length: 5.0 }] {
        for climb in [true, false] {
            let links = Links { ramp_angle: angle, ..keep_down(Entry3D::Ramp) };
            let p = ContourParams { lead, climb, ..params(Entry3D::Ramp, true, links) };
            let plain = contour(&frame(), &p).expect("a legal contour");
            let beside = contour_avoid(&frame(), &p, &far).expect("a legal contour");
            for (name, t) in [("plain", &plain), ("Do not touch", &beside)] {
                let case = format!("{name}, {lead:?}, climb {climb}");
                assert!(t.notes.iter().any(|n| n.contains("rounded corners is too short")), "{case}: {:?}", t.notes);
                assert!(t.is_chained() && t.all_finite(), "{case}");
                assert_one_stepdown(t, &case);
            }
            assert!(lifts(&plain) > 0, "{lead:?}, climb {climb}: the level lifts");
            assert_eq!(lifts(&beside), lifts(&plain), "{lead:?}, climb {climb}: the same retracts beside the item");
        }
    }
}

/// Row B: where the first arc is a ramp instead, the ramp leaves the corners
/// standing, and the next arc must not feed back through them.
#[test]
fn an_arc_after_a_ramp_on_the_rounded_ring_cuts_one_stepdown() {
    for angle in [1.0, 3.0, 20.0] {
        for (w, h) in [(12.0, 12.0), (14.0, 14.0), (12.0, 18.0)] {
            for bottom in [26.0, 24.5] {
                let p = no_plunge(arc_params(true, Lead::Arc { radius: 2.0 }, bottom), angle);
                let t = contour(&hole(w, h), &p).expect("a legal contour");
                assert_one_stepdown(&t, &format!("hole {w} x {h}, ramp {angle} deg, Bottom Z {bottom}"));
            }
        }
    }
}

/// Row B2: a hole with no room for the arc, and a tool that may not plunge:
/// the ramp that stands in runs on the rounded ring.
#[test]
fn the_ramp_that_stands_in_for_an_arc_cuts_one_stepdown() {
    let mut ramped = 0;
    for (w, h) in [(8.0, 8.0), (8.0, 14.0), (10.0, 10.0), (12.0, 12.0), (18.0, 24.0)] {
        for lead in [Lead::None, Lead::Arc { radius: 1.5 }] {
            let p = no_plunge(arc_params(true, lead, 28.5), 20.0);
            let t = contour(&hole(w, h), &p).expect("a legal contour");
            assert_one_stepdown(&t, &format!("hole {w} x {h}, {lead:?}"));
            ramped += usize::from(t.notes.iter().any(|n| n.contains("ramped along the ring instead")));
        }
    }
    assert!(ramped > 0, "the rows reach the ramp that stands in");
}

/// Row C: an item near the inside corner that Blend turns rounds, with its
/// top at each level and between two of them.
#[test]
fn a_ramp_beside_an_item_near_the_rounded_corner_cuts_one_stepdown() {
    for gap in [5.5, 8.0, 12.0] {
        for top in [27.0, 30.0, 32.5, 36.0] {
            for climb in [true, false] {
                let at = 3.0 + gap * 0.5_f64.sqrt();
                let item = box_item([at, at, 10.0], [at + 4.0, at + 4.0, top]);
                let p = ContourParams { climb, side: Side::Outside, ..params(Entry3D::Ramp, true, keep_down(Entry3D::Ramp)) };
                let t = contour_avoid(&l_shape(), &p, &item).expect("a legal contour");
                assert_one_stepdown(&t, &format!("item at {gap} mm, top Z {top}, climb {climb}"));
            }
        }
    }
}

/// A star whose thin last level has no arc with a cut chord: the stand-in
/// takes over, and the note names the uncut stock.
#[test]
fn the_stand_in_for_an_arc_names_the_uncut_stock() {
    let pts: Vec<(f64, f64)> = (0..10)
        .map(|i| {
            let (r, a) = (if i % 2 == 0 { 20.0 } else { 11.0 }, f64::from(i) * 36.0_f64.to_radians());
            (r * a.cos(), r * a.sin())
        })
        .collect();
    let star = Region::new(vec![ring(&pts)]).expect("star");
    for (plunges, stand_in) in [(true, "plunged on the ring there"), (false, "ramped along the ring instead")] {
        let mut p = arc_params(true, Lead::Linear { length: 1.5 }, 25.4);
        p.links.approach.center_cutting = plunges;
        let t = contour(&star, &p).expect("a legal contour");
        assert!(
            t.notes.iter().any(|n| n.contains("left more than one stepdown of stock on the arc's lead chord") && n.contains(stand_in)),
            "{stand_in}: {:?}",
            t.notes
        );
        assert_one_stepdown(&t, stand_in);
    }
}
