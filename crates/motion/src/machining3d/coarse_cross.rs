//! The coarse leg under a rest leg's entries and links (#7122). The rest
//! leg of a 3-D pocket is planned on a path of its own, so its clearance
//! checks see no feed of the coarse leg that runs before it in the same
//! program; the verifier reads the joined path and holds the post where a
//! ramp of the one crosses a ramp of the other at one depth. This asks
//! the generators' pair law of the joined moves (`verify::crossed_pairs`).
//! The verifier reports by `verify_crossed_pairs`, which also takes two
//! joints a hair apart as a touch (#7035). Thus this is a little the
//! stricter: it can turn away a feed that the verifier would accept.
//!
//! Cost: past the band test, each question reads the whole coarse leg.
//! It is asked of a pass restart and of a proved keep-down link only.
//!
//! Provenance: this crate's crossing law (`verify::crossed_pairs`) read
//! over two legs; standard roughing practice. No vendor material.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::machining2d::{ARC_FIT_TOL, moves_cross_prior};
use crate::verify::crossed_pairs;

/// Does a feed of `new` cross a feed of the coarse leg at a shared depth?
/// The band test runs first: it is cheap, and the law runs only where two
/// bands meet.
pub(super) fn crosses(new: &[Move], coarse: &[Move]) -> bool {
    if coarse.is_empty() || !moves_cross_prior(new, coarse) {
        return false;
    }
    let old = coarse.len();
    let path = Toolpath::new(coarse.iter().chain(new).cloned().collect());
    crossed_pairs(&path, ARC_FIT_TOL).iter().any(|&[a, b]| a < old && b >= old)
}

/// The keep-down link from the tool's point to `to` on the plane `z`,
/// asked the same: a link on a plane that the coarse leg also cut.
pub(super) fn link_crosses(b: &PathBuilder, to: Point2, z: f64, coarse: &[Move]) -> bool {
    let at = b.at();
    crosses(&[Move::new(MoveKind::Feed, Point3::new(at.x, at.y, z), Point3::new(to.x, to.y, z), None)], coarse)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(a: (f64, f64, f64), b: (f64, f64, f64)) -> Move {
        Move::new(MoveKind::Feed, Point3::new(a.0, a.1, a.2), Point3::new(b.0, b.1, b.2), Some(100.0))
    }

    #[test]
    fn a_ramp_over_a_coarse_ramp_crosses_only_at_one_depth() {
        let coarse = [feed((-5.0, 0.0, 1.0), (5.0, 0.0, 0.0))];
        // Both pass (0, 0) at Z 0.5.
        assert!(crosses(&[feed((0.0, -5.0, 1.0), (0.0, 5.0, 0.0))], &coarse));
        // The bands overlap, but this one passes (0, 0) at Z 0.8.
        let over = [feed((0.0, -5.0, 1.0), (0.0, 5.0, 0.6))];
        assert!(moves_cross_prior(&over, &coarse), "the band test alone would refuse it");
        assert!(!crosses(&over, &coarse));
        assert!(!crosses(&[feed((0.0, -5.0, 1.0), (0.0, 5.0, 0.0))], &[]), "no coarse leg");
    }

    #[test]
    fn a_link_crosses_a_coarse_cut_on_its_own_plane_only() {
        let coarse = [feed((-5.0, 0.0, 1.0), (5.0, 0.0, 1.0))];
        let b = PathBuilder::new(Point3::new(0.0, -5.0, 1.0));
        assert!(link_crosses(&b, Point2::new(0.0, 5.0), 1.0, &coarse));
        assert!(!link_crosses(&b, Point2::new(0.0, 5.0), 0.5, &coarse));
    }

    /// The rest leg of a 40 x 40 pocket around a 10 mm boss, planned by
    /// the ladder itself after the coarse moves `coarse`.
    fn rest_leg(coarse: &[Move]) -> Vec<Move> {
        use super::super::{Entry3D, Pocket3DParams, ladder::ladder};
        use crate::geo2d::{Loop, Region};
        use crate::machining2d::{AdaptiveMethod, PocketStrategy};
        use crate::stock_sim::{Backend, Stock};

        let p = Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 4.0,
            stepover: 2.0,
            stock_to_leave: 0.0,
            clearance_z: 10.0,
            top_z: 4.0,
            bottom_z: 0.0,
            stepdown: 4.0,
            feed: 1000.0,
            plunge_feed: 300.0,
            climb: true,
            strategy: PocketStrategy::Zigzag,
            retract_z: None,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            optimal_load: crate::load::DEFAULT_OPTIMAL_LOAD,
            links: crate::links::Links::ROUGH3D,
        };
        let square = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
        let footprint = Loop::new(square.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
        let footprint = Region::new(vec![footprint]).expect("region");
        let boss = crate::geometry::cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 4.0));
        let stock = Stock::block(Backend::Column, -20.0, -20.0, 20.0, 20.0, 4.0, 0.5).expect("block");
        let cols = stock.columns().expect("columns");
        let start = Point3::new(0.0, 0.0, 10.0);
        let rest = Some((&cols, &[0.0][..], coarse));
        ladder(&boss.facets, &footprint, &p, (&[0.0], Some(4.0)), rest, None, start, false, None, None, None, AdaptiveMethod::Spiral, 0.0, None, &[])
            .expect("the rest leg cuts")
            .moves
    }

    /// The ladder asks [`link_crosses`]: a keep-down link lifts where a
    /// coarse cut on its plane lies across it, and stays where that cut is
    /// on another plane.
    #[test]
    fn a_rest_legs_keep_down_link_lifts_over_a_coarse_cut_on_its_plane() {
        let plain = rest_leg(&[]);
        // Whether `path` lifts where `m` started, and does not feed `m`.
        let lifts = |path: &[Move], m: &Move| {
            !path.iter().any(|q| q.kind == MoveKind::Feed && q.from == m.from && q.to == m.to)
                && path.iter().any(|q| q.kind == MoveKind::Rapid && q.from == m.from && q.to.z > m.from.z)
        };
        // A short coarse feed across the middle of `m`, on the plane `z`.
        let across = |m: &Move, z: f64| {
            let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
            let l = dx.hypot(dy);
            let (cx, cy, ux, uy) = ((m.from.x + m.to.x) * 0.5, (m.from.y + m.to.y) * 0.5, -dy / l * 0.2, dx / l * 0.2);
            [feed((cx - ux, cy - uy, z), (cx + ux, cy + uy, z))]
        };
        // Only a link is asked, so only a link lifts: a pass's own chords stay.
        let feeds = plain.iter().filter(|m| m.kind == MoveKind::Feed && m.arc.is_none() && m.from.z == m.to.z);
        let links: Vec<&Move> = feeds.filter(|m| lifts(&rest_leg(&across(m, m.from.z)), m)).collect();
        assert!(!links.is_empty(), "no keep-down link of {} moves lifts over a coarse cut", plain.len());
        for m in links {
            assert!(!lifts(&rest_leg(&across(m, m.from.z + 1.0)), m), "a coarse cut 1 mm above the link lifts {m:?}");
        }
    }
}
