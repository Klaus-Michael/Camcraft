//! Unit pins of the Limit boundary's clip of a Contour's rings and runs.
//! Provenance: synthetic rectangles; our own law.

use super::*;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    Loop::new(vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)]).expect("loop")
}

fn region(loops: Vec<Loop>) -> Region {
    Region::new(loops).expect("region")
}

/// A 120 x 40 plate centred on the origin; the joint of its two setups
/// is x = 0.
fn plate() -> Region {
    region(vec![rect(-60.0, -20.0, 60.0, 20.0)])
}

#[test]
fn a_limit_over_half_the_plate_keeps_one_open_stretch_past_the_joint_by_the_overlap() {
    let limit = region(vec![rect(-80.0, -40.0, 3.0, 40.0)]);
    let c = confine_to_limit(&plate(), &[], &limit).expect("confined");
    assert!(c.rings.is_empty(), "the outline is cut open, not ridden whole");
    assert_eq!(c.opened, 1);
    assert_eq!(c.runs.len(), 1, "one stretch: {:?}", c.runs);
    let run = &c.runs[0];
    assert!(run.iter().all(|p| p.x <= 3.0 + ON_LIMIT + 1e-9), "nothing past the overlap: {run:?}");
    let ends = [run[0], run[run.len() - 1]];
    for e in ends {
        assert!((e.x - 3.0).abs() <= ON_LIMIT + 1e-9 && (e.y.abs() - 20.0).abs() < 1e-9, "each end on the boundary: {e:?}");
    }
    for corner in [Point2::new(-60.0, -20.0), Point2::new(-60.0, 20.0)] {
        assert!(run.contains(&corner), "the far corners are kept: {run:?}");
    }
    assert!(c.note.as_deref().is_some_and(|n| n.contains("cut open")), "{:?}", c.note);
}

#[test]
fn the_other_setup_keeps_the_other_half_and_the_overlaps_cross() {
    let a = confine_to_limit(&plate(), &[], &region(vec![rect(-80.0, -40.0, 3.0, 40.0)])).expect("a");
    let b = confine_to_limit(&plate(), &[], &region(vec![rect(-3.0, -40.0, 80.0, 40.0)])).expect("b");
    let max_a = a.runs[0].iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    let min_b = b.runs[0].iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    assert!((max_a - 3.0).abs() <= ON_LIMIT + 1e-9 && (min_b + 3.0).abs() <= ON_LIMIT + 1e-9, "{max_a} {min_b}");
    assert!(b.runs[0].iter().all(|p| p.x >= -3.0 - ON_LIMIT - 1e-9));
}

#[test]
fn a_limit_round_the_whole_outline_changes_nothing() {
    let rings = plate();
    let c = confine_to_limit(&rings, &[], &region(vec![rect(-100.0, -100.0, 100.0, 100.0)])).expect("whole");
    assert_eq!(c.rings, rings, "the very region, byte for byte");
    assert!(c.runs.is_empty() && c.opened == 0 && c.note.is_none());
}

#[test]
fn a_limit_away_from_the_outline_is_refused_by_name() {
    let e = confine_to_limit(&plate(), &[], &region(vec![rect(200.0, 200.0, 210.0, 210.0)])).expect_err("nothing inside");
    assert!(e.to_string().contains("holds none of the contour"), "{e}");
    let e = confine_to_limit(&plate(), &[], &Region::empty()).expect_err("no area");
    assert!(e.to_string().contains("encloses no area"), "{e}");
}

#[test]
fn a_hole_kept_whole_inside_an_outline_cut_open_is_refused() {
    let with_hole = region(vec![rect(-60.0, -20.0, 60.0, 20.0), rect(-40.0, -5.0, -30.0, 5.0)]);
    let e = confine_to_limit(&with_hole, &[], &region(vec![rect(-80.0, -40.0, 3.0, 40.0)])).expect_err("side flips");
    assert!(e.to_string().contains("material side would change"), "{e}");
}

#[test]
fn a_ring_wholly_inside_stays_a_ring_beside_one_cut_open() {
    let two = region(vec![rect(-60.0, -20.0, -10.0, 20.0), rect(10.0, -20.0, 60.0, 20.0)]);
    let c = confine_to_limit(&two, &[], &region(vec![rect(-80.0, -40.0, 30.0, 40.0)])).expect("confined");
    assert_eq!(c.rings.loops().len(), 1, "the left plate stays whole");
    assert!(c.rings.contains(Point2::new(-30.0, 0.0)) && !c.rings.contains(Point2::new(30.0, 0.0)));
    assert_eq!(c.runs.len(), 1, "the right plate gives one stretch");
    assert!(c.runs[0].iter().all(|p| p.x <= 30.0 + ON_LIMIT + 1e-9));
}

#[test]
fn an_open_run_is_trimmed_to_the_limit() {
    let run = vec![Point2::new(-50.0, 30.0), Point2::new(50.0, 30.0)];
    let c = confine_to_limit(&Region::empty(), std::slice::from_ref(&run), &region(vec![rect(-80.0, -40.0, 3.0, 40.0)]))
        .expect("trimmed");
    assert_eq!(c.runs.len(), 1, "{:?}", c.runs);
    let r = &c.runs[0];
    assert_eq!((r.len(), r[0]), (2, Point2::new(-50.0, 30.0)), "{r:?}");
    assert!((r[1].x - 3.0).abs() <= ON_LIMIT + 1e-9 && r[1].y == 30.0, "{r:?}");
    assert!(c.note.as_deref().is_some_and(|n| n.contains("trimmed")), "{:?}", c.note);
}

/// The kept stretch of a ring along its edge at height `y`, from `far` to
/// the joint at `joint` (within the Limit's growth).
fn keeps_edge(run: &[Point2], y: f64, far: f64, joint: f64) -> bool {
    let (lo, hi) = (far.min(joint), far.max(joint));
    run.windows(2).any(|w| {
        let on = (w[0].y - y).abs() < 1e-9 && (w[1].y - y).abs() < 1e-9;
        on && w[0].x.min(w[1].x) <= lo + ON_LIMIT + 1e-9 && w[0].x.max(w[1].x) >= hi - ON_LIMIT - 1e-9
    })
}

/// A Limit drawn to the plate's own width shares the plate's two long
/// edges: each setup keeps both of them on its side of the joint, not one
/// dropped by the clip's half-open rule on a shared edge.
#[test]
fn a_limit_on_the_plate_s_long_edges_keeps_both_of_them() {
    for (limit, far, joint) in [(rect(-80.0, -20.0, 3.0, 20.0), -60.0, 3.0), (rect(-3.0, -20.0, 80.0, 20.0), 60.0, -3.0)] {
        let c = confine_to_limit(&plate(), &[], &region(vec![limit])).expect("confined");
        assert_eq!((c.opened, c.runs.len()), (1, 1), "one stretch: {:?}", c.runs);
        let run = &c.runs[0];
        for y in [-20.0, 20.0] {
            assert!(run.contains(&Point2::new(far, y)), "the far corner ({far}, {y}) is kept: {run:?}");
            assert!(keeps_edge(run, y, far, joint), "the long edge y = {y} is kept from {far} to the joint: {run:?}");
        }
    }
}

/// A Limit that is the plate itself, or shares three of its edges, keeps
/// the plate whole: its outline lies on the Limit, not outside it.
#[test]
fn a_limit_on_the_whole_outline_keeps_the_ring_whole() {
    for limit in [rect(-60.0, -20.0, 60.0, 20.0), rect(-60.0, -20.0, 80.0, 20.0)] {
        let c = confine_to_limit(&plate(), &[], &region(vec![limit])).expect("whole");
        assert_eq!(c.rings, plate(), "the ring is ridden whole");
        assert!(c.runs.is_empty() && c.opened == 0 && c.note.is_none(), "{c:?}");
    }
}

/// An open run along the Limit's edge is kept, not dropped.
#[test]
fn an_open_run_on_the_limit_s_edge_is_kept() {
    let run = vec![Point2::new(-50.0, 20.0), Point2::new(0.0, 20.0)];
    let c = confine_to_limit(&Region::empty(), std::slice::from_ref(&run), &region(vec![rect(-80.0, -20.0, 3.0, 20.0)]))
        .expect("kept");
    assert_eq!(c.runs, vec![run]);
}
