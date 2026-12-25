//! Unit pins for the `pass_link` arm of #5784 (review of #6200): a second
//! pass of one level whose start is in uncut stock, with no certified area
//! (`links_cert == None`). A centre-cutting tool's dive there is named and
//! marked; a tool that is not centre-cutting is refused by name. The public
//! generators reach this arm only through the level descent first, so the
//! levels here are hand-built.
//!
//! Provenance: our own fixtures.

use super::super::levels::{Motion, run_level_walks};
use crate::approach::CENTER_CUT_REFUSAL;
use crate::cl::{PathBuilder, Toolpath};
use crate::entry::Entry3D;
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::{Approach, Links};

/// Two passes 30 mm apart on one level at Z -3 under a stock top at Z 0,
/// with a 10 mm tool and no certified area.
fn two_passes(entry: Entry3D, center_cutting: bool) -> Toolpath {
    let links = Links { approach: Approach { center_cutting, ..Approach::DEFAULT }, ..Links::PLANAR };
    let m = Motion::new(5.0, None, 500.0, 100.0)
        .with_entry(entry, 1.0)
        .with_arc_radius(10.0)
        .with_links(links, 1.0)
        .with_top(0.0);
    let passes = vec![
        vec![Point2::new(0.0, 0.0), Point2::new(20.0, 0.0)],
        vec![Point2::new(0.0, 30.0), Point2::new(20.0, 30.0)],
    ];
    let mut b = PathBuilder::approached(Point3::new(0.0, 0.0, 5.0));
    run_level_walks(&mut b, &passes, &[-3.0], &m, None, None, None);
    b.finish()
}

/// The notes that name the no-room dive at the second pass start.
fn second_start_dives(t: &Toolpath) -> usize {
    t.notes
        .iter()
        .filter(|n| n.contains("(0.000, 30.000)") && n.contains("no certified room for the selected entry"))
        .count()
}

#[test]
fn a_centre_cutting_dive_at_an_uncertified_pass_start_is_named_and_marked() {
    for entry in [Entry3D::Ramp, Entry3D::Helix] {
        let t = two_passes(entry, true);
        assert_eq!(second_start_dives(&t), 1, "{entry:?}: the pass-start dive is named: {:?}", t.notes);
        assert!(
            t.notes.iter().any(|n| n == super::super::STAND_IN_DIVE_NOTE),
            "{entry:?}: marked for the stand-in dive warning: {:?}",
            t.notes
        );
        assert!(
            !t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)),
            "{entry:?}: a centre-cutting tool is not refused: {:?}",
            t.notes
        );
    }
}

#[test]
fn a_selected_plunge_at_an_uncertified_pass_start_is_not_a_stand_in() {
    let t = two_passes(Entry3D::Plunge, true);
    assert_eq!(second_start_dives(&t), 0, "a selected Plunge is the asked entry: {:?}", t.notes);
    assert!(!t.notes.iter().any(|n| n == super::super::STAND_IN_DIVE_NOTE), "{:?}", t.notes);
}

#[test]
fn a_tool_that_is_not_centre_cutting_is_refused_at_an_uncertified_pass_start() {
    let t = two_passes(Entry3D::Ramp, false);
    assert!(
        t.notes.iter().any(|n| n.starts_with(CENTER_CUT_REFUSAL)
            && n.contains("the dive at the pass start (0.000, 30.000) has no certified room")),
        "the pass-start dive is refused by name: {:?}",
        t.notes
    );
    assert!(crate::approach::refusal(&t).is_some(), "the refusal reaches the op: {:?}", t.notes);
}

// #7576 (review): the ring law of a stay-down link at depth. The disk
// is the review's fixture in miniature: six rings at 4, 8, 12, 16, 20
// and 24 mm about the origin.

/// Six rings at 4..24 mm, stepover 4, about the origin.
fn six_rings() -> super::super::circular::circular_flat::CircularDisk {
    super::super::circular::circular_flat::CircularDisk {
        center: Point2::new(0.0, 0.0),
        radius: 24.0,
        climb: true,
        stepover: 4.0,
        inside_out: true,
        rings: 6,
    }
}

#[test]
fn the_ring_law_refuses_a_return_to_the_centre() {
    let disk = six_rings();
    // The review's shape: a feed from a ring's home at depth to the
    // centre. The point stands 23.70 mm out (|a| = 23.70), between the
    // 24 and the 20 rings: the chord to the centre starts outside the
    // 20 ring and ends inside it, so it straddles it - the BLOCKER's
    // move 37 refuses by name.
    let a = Point2::new(-20.525, -11.85);
    let s = Point2::new(0.0, 0.0);
    assert!(super::feed_meets_a_ring(a, s, &disk), "the radial return crosses the rings");
    // A point on the wall ring itself: its own ring exempts the
    // departure, the crossing of the inner rings is not exempt.
    let wall = Point2::new(24.0, 0.0);
    assert!(super::feed_meets_a_ring(wall, s, &disk), "the wall ring's home returns cross the rings");
}

#[test]
fn the_ring_law_passes_a_link_that_stays_in_one_band() {
    let disk = six_rings();
    // A wide chord between two ends outside every inner ring: at 120
    // degrees apart on the 23 mm radius its closest point is
    // 23*cos(60) = 11.5 - it dips inside the 12 ring, so the law
    // refuses it (the dip branch).
    let a = Point2::new(23.0, 0.0);
    let b = Point2::new(23.0 * 120.0f64.to_radians().cos(), 23.0 * 120.0f64.to_radians().sin());
    assert!(super::feed_meets_a_ring(a, b, &disk), "a wide chord dips inside the 12 ring");
    // A short chord between two nearby points of the 20 ring: closest
    // point 20*cos(5) = 19.92 - outside every inner ring. Both ends
    // stand on the 20 ring: the second contact of that ring sits at
    // the arriving end, and the banded window reads it as the link's
    // own arrival, not a crossing. Rounding cannot flip this verdict.
    let c = Point2::new(10.0f64.to_radians().cos() * 20.0, 10.0f64.to_radians().sin() * 20.0);
    assert!(!super::feed_meets_a_ring(a, c, &disk), "a short chord of one ring meets no other ring");
    // The Outside order's return: from the innermost ring's home (4 mm)
    // to the centre - inside the 4 ring's disc the whole way.
    let inner = Point2::new(4.0, 0.0);
    assert!(!super::feed_meets_a_ring(inner, Point2::new(0.0, 0.0), &disk), "the innermost ring's return stays in its disc");
}

#[test]
fn the_ring_law_refuses_a_tangent_and_a_vertex_hit() {
    let disk = six_rings();
    // A chord tangent to the 20 ring: it stands on the circle at (0,
    // 20), strictly between its ends. Both ends stand inside the 24
    // ring, so the first contact the law reads is the tangent itself:
    // the dip branch reads it at the band - an exact tangent must not
    // slip through.
    let a = Point2::new(-13.0, 20.0);
    let b = Point2::new(13.0, 20.0);
    assert!(super::feed_meets_a_ring(a, b, &disk), "the tangent chord stands on the 20 ring between its ends");
    // A chord through the origin between two wall points: its own ring
    // exempts both ends (the second contact sits at each end), and it
    // crosses the 20 ring properly on the way.
    let a = Point2::new(-24.0, 0.0);
    let b = Point2::new(24.0, 0.0);
    assert!(super::feed_meets_a_ring(a, b, &disk), "the diameter crosses every ring");
    // Both ends on the same ring, the chord of that ring: the only
    // contacts are the ends - the link leaves and arrives on its ring.
    // Its closest point, 16*cos(22.5) = 14.79, stays outside the 12
    // ring; the 16 ring's own contact at the ends is exempt.
    let a = Point2::new(16.0, 0.0);
    let b = Point2::new(16.0 * std::f64::consts::FRAC_1_SQRT_2, 16.0 * std::f64::consts::FRAC_1_SQRT_2);
    assert!(!super::feed_meets_a_ring(a, b, &disk), "a chord of one ring meets no other ring's circle between its ends");
}
