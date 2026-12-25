//! Unit pin for `helix_cross_fallback`'s no-angle Ramp refusal (#5612, review
//! of #5742): the arm is reached on a hand-built level, since the public
//! pocket entries re-seat the pass start before this fallback is asked.
//!
//! Provenance: our own fixtures.

use super::super::descent::Lvl;
use super::super::levels::{Cert, Motion};
use super::{helix_cross_fallback, link_at_depth, substituted_dive_at};
use crate::approach::{CENTER_CUT_REFUSAL, RAMP_ENTRY_REFUSAL};
use crate::cl::{MoveKind, PathBuilder};
use crate::entry::Entry3D;
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::Point3;
use crate::links::{Approach, Links};

/// A no-angle (or `ramp_angle`) Ramp ladder whose ramp cannot fit (leg limit
/// 0.1), centre-cutting; the tool stands over the pass start `e`.
fn run(ramp_angle: f64) -> (Vec<crate::cl::Move>, Vec<String>, bool) {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 30.0), Point2::new(0.0, 30.0)];
    let Ok(region) = Loop::new(pts).and_then(|l| Region::new(vec![l])) else {
        panic!("region");
    };
    let cen = Cert::Region(&region);
    let e = Point2::new(5.0, 15.0);
    let passes = vec![vec![e, Point2::new(35.0, 15.0)]];
    let l = Lvl { cen: &cen, passes: &passes, pass: &passes[0], walk: None, mat_top: 0.0, lift_mat_top: 0.0 };
    let approach = Approach { ramp_max_len: 0.1, center_cutting: true, ramp_angle, ..Approach::DEFAULT };
    let m = Motion::new(25.0, Some(15.0), 500.0, 100.0)
        .with_links(Links { approach, ..Links::PLANAR }, 2.0)
        .with_entry(Entry3D::Ramp, 2.0)
        .with_solid_restart();
    let mut b = PathBuilder::new(Point3::new(e.x, e.y, 15.0));
    let cuts = helix_cross_fallback(&mut b, &l, e, -4.0, 0.0, 15.0, &m);
    (b.moves().to_vec(), b.notes().to_vec(), cuts.is_empty())
}

#[test]
fn a_no_angle_ramp_whose_helix_crosses_an_earlier_cut_is_refused_by_name() {
    let (moves, notes, no_cuts) = run(0.0);
    assert!(no_cuts, "no cut is planned: {notes:?}");
    assert!(moves.is_empty(), "no dive into solid: {moves:?}");
    assert!(
        notes.iter().any(|n| n.contains(RAMP_ENTRY_REFUSAL) && n.contains("crosses an earlier cut")),
        "the named refusal: {notes:?}"
    );
}

#[test]
fn a_set_ramp_angle_keeps_the_named_dive_at_that_arm() {
    // Control (#5730 tracks it): with an angle set the arm is not taken.
    let (moves, notes, _) = run(3.0);
    assert!(!notes.iter().any(|n| n.contains(RAMP_ENTRY_REFUSAL)), "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("any helix crosses an earlier cut")), "{notes:?}");
    assert!(!moves.is_empty(), "the dive is cut: {notes:?}");
}

#[test]
fn link_at_depth_allows_or_refuses_second_dive_by_stock_footprint() {
    let rect = |x0, y0, x1, y1| -> Region {
        let pts = vec![Point2::new(x0, y0), Point2::new(x1, y0), Point2::new(x1, y1), Point2::new(x0, y1)];
        Loop::new(pts).and_then(|l| Region::new(vec![l])).unwrap_or_else(|e| panic!("region: {e:?}"))
    };
    let cen_region = rect(0.0, 0.0, 40.0, 30.0);
    let cen = Cert::Region(&cen_region);
    let d = Point2::new(10.0, 15.0);
    // An obstacle pass crosses d -> e so link_at_depth takes the second dive at e.
    let e = Point2::new(35.0, 15.0);
    let passes = vec![vec![Point2::new(22.0, 2.0), Point2::new(22.0, 28.0)], vec![e, Point2::new(35.0, 25.0)]];
    let approach = Approach { center_cutting: false, ..Approach::DEFAULT };
    let make_motion = |footprint| {
        Motion::new(25.0, Some(15.0), 500.0, 100.0)
            .with_links(Links { approach, ..Links::PLANAR }, 1.0)
            .with_arc_radius(8.0) // tool radius = 4.0
            .with_stock_footprint(footprint)
    };

    // Stock ends at x = 30.0, so at e = (35.0, 15.0) the 4 mm disc [31, 39] is clear in air.
    let in_air = make_motion(Some(rect(0.0, 0.0, 30.0, 30.0)));
    let mut b_air = PathBuilder::new(Point3::new(d.x, d.y, -4.0));
    link_at_depth(&mut b_air, &cen, &passes, d, e, -4.0, 0.0, &in_air);
    assert!(
        !b_air.notes().iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)),
        "second dive in air past stock must not refuse: {:?}",
        b_air.notes()
    );
    assert!(
        b_air.moves().iter().any(|mv| mv.kind == MoveKind::Plunge && (mv.to.x - e.x).abs() < 1e-6 && (mv.to.z + 4.0).abs() < 1e-6),
        "expected plunge at second dive point e in air"
    );

    // Stock reaches x = 32.0 (overlaps disc [31, 39]) and no footprint: both refuse.
    for (label, m) in [
        ("overlapping stock", make_motion(Some(rect(0.0, 0.0, 32.0, 30.0)))),
        ("no stock footprint", make_motion(None)),
    ] {
        let mut b = PathBuilder::new(Point3::new(d.x, d.y, -4.0));
        link_at_depth(&mut b, &cen, &passes, d, e, -4.0, 0.0, &m);
        assert!(
            b.notes().iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL) && n.contains("the second dive at the pass start")),
            "{label}: expected second dive refusal: {:?}",
            b.notes()
        );
    }
}

#[test]
fn substituted_dive_at_lifts_vertically_before_traverse_and_skips_down_rapid_over_target() {
    let pts = vec![Point2::new(0.0, 0.0), Point2::new(40.0, 0.0), Point2::new(40.0, 30.0), Point2::new(0.0, 30.0)];
    let Ok(region) = Loop::new(pts).and_then(|l| Region::new(vec![l])) else {
        panic!("region");
    };
    let cen = Cert::Region(&region);
    let target = Point2::new(20.0, 15.0);
    let passes = vec![vec![target, Point2::new(35.0, 15.0)]];
    let l = Lvl { cen: &cen, passes: &passes, pass: &passes[0], walk: None, mat_top: 20.0, lift_mat_top: 20.0 };
    let approach = Approach { center_cutting: true, plunge_height: 0.5, ..Approach::DEFAULT };
    let m = Motion::new(35.0, Some(27.0), 500.0, 100.0).with_links(Links { approach, ..Links::PLANAR }, 2.0);

    // Below `tz` and away from `target`: must lift vertically to `tz` first before traversing in XY.
    let mut b_low = PathBuilder::new(Point3::new(10.0, 15.0, 10.0));
    substituted_dive_at(&mut b_low, &l, target, 15.0, &m, "test lift", 32.5, Some(target));
    let mv = b_low.moves();
    assert!(mv.len() >= 3, "expected lift, traverse, rapid_stop/plunge: {mv:?}");
    assert_eq!(mv[0].kind, MoveKind::Rapid);
    assert!((mv[0].to.x - 10.0).abs() < 1e-6 && (mv[0].to.y - 15.0).abs() < 1e-6 && (mv[0].to.z - 32.5).abs() < 1e-6, "first move must be vertical lift: {:?}", mv[0]);
    assert_eq!(mv[1].kind, MoveKind::Rapid);
    assert!((mv[1].to.x - 20.0).abs() < 1e-6 && (mv[1].to.y - 15.0).abs() < 1e-6 && (mv[1].to.z - 32.5).abs() < 1e-6, "second move must be horizontal traverse at tz: {:?}", mv[1]);

    // Already over `target` XY above `tz`: must not post an extra rapid down to `tz` before `feed_down`.
    let mut b_high = PathBuilder::new(Point3::new(target.x, target.y, 35.0));
    substituted_dive_at(&mut b_high, &l, target, 15.0, &m, "test over target", 27.0, Some(target));
    let rapids: Vec<_> = b_high.moves().iter().filter(|m| m.kind == MoveKind::Rapid).collect();
    assert!(
        rapids.iter().all(|m| (m.to.z - 27.0).abs() > 1e-6),
        "must not rapid down to tz=27.0 when already over target XY: {rapids:?}"
    );
    assert_eq!(rapids.len(), 1, "only feed_down rapid_to_feed_start expected: {rapids:?}");
    assert!((rapids[0].to.z - 20.5).abs() < 1e-6, "rapid_to_feed_start should drop directly to 20.5: {:?}", rapids[0]);
}
