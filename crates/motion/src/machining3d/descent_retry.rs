//! Crossing-free retry helpers for 3-D ladder descents (`descent.rs`, #6489):
//! when an inter-level plain-ladder descent elevated by `plunge_height` would
//! cross an earlier level's moves, retry from the prior cut plane while still
//! stopping the rapid at `prev_cut + plunge_height` and feeding vertically down
//! to `prev_cut` (preserving #3671's rapid margin and keeping descents disjoint
//! in Z).
//!
//! Provenance: clean-room helper extracted from `machining3d::descent`; entry
//! geometry uses `entry_arc` and `links::push_zig` and crossing checks use
//! `machining2d::moves_cross_prior`. No vendor material consulted.

use super::descent::{Ask, arc_from, zig};
use super::level_ctx::{LevelCtx, dive_link, feed_leg, traverse};

use crate::cl::{MoveKind, PathBuilder};
use crate::entry_arc::{ArcLead, push_arc_lead, push_vertical_arc};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::links::push_zig;
use crate::machining2d::moves_cross_prior;

/// Prior cut plane below `z0` when an inter-level plain-ladder descent
/// elevated by `plunge_height` would overlap and cross an earlier level's
/// descent: starting at `prev_cut` (with the rapid still stopping at
/// `prev_cut + plunge_height` followed by a vertical feed to `prev_cut`,
/// matching pass restarts in #3671) keeps descents disjoint in Z.
pub(super) fn prior_plane(lvl: &LevelCtx, a: &Ask, ramp: bool, z0: f64) -> Option<f64> {
    let pz = a.prev_cut?.min(lvl.tz);
    let keep_top = ramp && lvl.p.links.approach.ramp_to_depth;
    (!a.restart && lvl.field.is_none() && !keep_top && z0 > pz + 1e-6 && pz > lvl.z + 1e-6).then_some(pz)
}

/// Rapid to `(z0 + plunge_height).min(lvl.tz)` when `add_margin` is set
/// (else `z0`), then feed vertically to `z0` when stopped above it (#3671),
/// at the plunge feed (#7498: at the cutting feed a slow Z refused it).
pub(super) fn rapid_to_descent(b: &mut PathBuilder, lvl: &LevelCtx, xy: Point2, z0: f64, add_margin: bool) {
    let ap = &lvl.p.links.approach;
    let rapid_z = if add_margin { (z0 + ap.plunge_height).min(lvl.tz) } else { z0 };
    b.push(MoveKind::Rapid, Point3::new(xy.x, xy.y, rapid_z), None);
    if rapid_z > z0 {
        b.push(MoveKind::Plunge, Point3::new(xy.x, xy.y, z0), Some(ap.plunge(lvl.p.plunge_feed)));
    }
}

/// Commit `emit` onto `b` only if none of its added moves cross prior moves
/// of `b`.
pub(super) fn commit_clear(b: &mut PathBuilder, emit: impl FnOnce(&mut PathBuilder)) -> bool {
    let n0 = b.moves().len();
    let mut trial = b.clone();
    emit(&mut trial);
    if !moves_cross_prior(&trial.moves()[n0..], &trial.moves()[..n0]) {
        *b = trial;
        return true;
    }
    false
}

pub(super) fn push_zig_at(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, pre: &[Point2], n: usize, zf: f64, add_margin: bool) {
    traverse(b, lvl, a.entry);
    rapid_to_descent(b, lvl, a.entry, zf, add_margin);
    push_zig(b, pre, n, zf, lvl.z, lvl.p.links.approach.descent_feed(lvl.p.feed));
}

/// Try a zig-zag ramp from `zf`, then retry from `prior_plane` at the same
/// caller-chosen `angle` if the elevated zig crosses prior moves.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_push_zig(
    b: &mut PathBuilder,
    lvl: &LevelCtx,
    a: &Ask,
    pre: &[Point2],
    n: usize,
    zf: f64,
    angle: f64,
) -> bool {
    commit_clear(b, |t| push_zig_at(t, lvl, a, pre, n, zf, a.restart))
        || prior_plane(lvl, a, true, zf).is_some_and(|pz| {
            zig(lvl, a, angle, pz).is_ok_and(|(pre2, n2)| commit_clear(b, |t| push_zig_at(t, lvl, a, &pre2, n2, pz, true)))
        })
}

fn push_diag_ramp_at(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, leg: Point2, s: Point2, z0: f64, add_margin: bool) {
    let p = lvl.p;
    let ap = &p.links.approach;
    let (entry, z) = (a.entry, lvl.z);
    if s.x != leg.x || s.y != leg.y {
        b.push(MoveKind::Rapid, Point3::new(s.x, s.y, b.at().z), None);
    }
    rapid_to_descent(b, lvl, s, z0, add_margin);
    let fd = ap.descent_feed(p.feed);
    if lvl.field.is_none() {
        b.push(MoveKind::Feed, Point3::new(entry.x, entry.y, z), Some(fd));
    } else {
        // The shell's ramp rides strictly above the plane until one chord
        // short of its destination, and only then descends to the
        // destination's tip.
        let cap = p.tool_diameter * 0.5;
        let (dx, dy) = (entry.x - s.x, entry.y - s.y);
        let l = (dx * dx + dy * dy).sqrt();
        let t = if l > cap { 1.0 - cap / l } else { 0.0 };
        if t > 0.0 {
            let q1 = Point2::new(s.x + dx * t, s.y + dy * t);
            b.push(MoveKind::Feed, Point3::new(q1.x, q1.y, z), Some(fd));
            // The tail rides the plane this level's passes are cut at, so it
            // answers the dive link's law: fed only when it crosses none of
            // them, flown over to the pass start when it would.
            dive_link(b, lvl, q1, entry);
        } else {
            feed_leg(b, lvl, entry, 0.0);
        }
    }
}

/// Try a diagonal ramp from `z0`, then retry from `prior_plane` if the
/// elevated chord crosses prior moves. Returns `false` if both cross so the
/// caller stands down to `fallback`.
pub(super) fn try_push_diag_ramp(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, leg: Point2, s: Point2, z0: f64) -> bool {
    commit_clear(b, |t| push_diag_ramp_at(t, lvl, a, leg, s, z0, a.restart))
        || prior_plane(lvl, a, true, z0)
            .is_some_and(|pz| commit_clear(b, |t| push_diag_ramp_at(t, lvl, a, leg, s, pz, true)))
}

/// Try a vertical-plane arc entry from `z0`, then retry from `prior_plane`
/// (with rapid margin to `pz + plunge_height` and vertical feed to `pz`) if
/// the elevated arc crosses prior moves. Returns `false` if both cross so the
/// caller stands down to `fallback`.
pub(super) fn try_push_arc(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, l: &ArcLead, leg: Point2, z0: f64) -> bool {
    let (p, ap) = (lvl.p, &lvl.p.links.approach);
    let (fd, pf) = (ap.descent_feed(p.feed), ap.plunge(p.plunge_feed));
    if commit_clear(b, |t| {
        if lvl.kept && (leg.x != l.start.x || leg.y != l.start.y) {
            traverse(t, lvl, l.start);
        }
        push_arc_lead(t, l, lvl.tz, z0, fd, pf);
    }) {
        return true;
    }
    prior_plane(lvl, a, false, z0).is_some_and(|pz| {
        arc_from(lvl, a, pz).is_ok_and(|l2| {
            (ap.center_cutting || l2.top >= pz - 1e-6)
                && commit_clear(b, |t| {
                    traverse(t, lvl, l2.start);
                    rapid_to_descent(t, lvl, l2.start, pz, true);
                    push_vertical_arc(t, &l2, fd, pf);
                })
        })
    })
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::super::descent::{Ask, descend, zig_fallback};
    use super::super::level_ctx::LevelCtx;
    use super::super::params::{Entry3D, Pocket3DParams};
    use crate::approach::Approach;
    use crate::cl::{Move, MoveKind, PathBuilder};
    use crate::geo2d::{Loop, Point2, Region};
    use crate::geometry::Point3;
    use crate::links::Links;
    use crate::machining2d::{PocketStrategy, moves_cross_prior};

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Region {
        Region::new(vec![
            Loop::new(vec![
                Point2::new(x0, y0),
                Point2::new(x1, y0),
                Point2::new(x1, y1),
                Point2::new(x0, y1),
            ])
            .expect("loop"),
        ])
        .expect("region")
    }

    fn base_params(arm: Entry3D, ramp_angle: f64) -> Pocket3DParams {
        let mut links = Links::ROUGH3D;
        links.approach = Approach {
            helix_angle: 3.0,
            helix_pitch: 0.4,
            ramp_angle,
            ramp_feed: 150.0,
            plunge_feed: 120.0,
            plunge_height: 2.0,
            ..Approach::DEFAULT
        };
        Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 6.0,
            stepover: 2.0,
            stock_to_leave: 0.0,
            clearance_z: 20.0,
            top_z: 14.0,
            bottom_z: 4.0,
            stepdown: 0.7,
            feed: 400.0,
            plunge_feed: 120.0,
            climb: true,
            strategy: PocketStrategy::Waterline,
            retract_z: Some(16.0),
            entry: arm,
            helix_radius: 1.0,
            optimal_load: 0.15,
            links,
        }
    }

    fn ctx<'a>(cen: &'a Region, passes: &'a [Vec<Point2>], p: &'a Pocket3DParams) -> LevelCtx<'a> {
        LevelCtx {
            cen,
            passes,
            z: 9.3,
            hop_z: 16.0,
            p,
            field: None,
            rest: None,
            rest_whole: false,
            tz: 16.0,
            kept: false,
            settle: Cell::new(0.0),
            arcs: None,
            feed_scales: &[],
            active_feed_scale: Cell::new(1.0),
        }
    }

    fn ask<'a>(arm: Entry3D, entry: Point2, first_pass: &'a [Point2]) -> Ask<'a> {
        Ask {
            arm,
            transition: false,
            rest: false,
            entry,
            first_pass,
            prev_z: 10.0,
            prev_cut: Some(10.0),
            air: false,
            restart: false,
        }
    }

    fn has_retry_plunge(moves: &[Move], pz: f64, h: f64, is_arm: impl Fn(&Move) -> bool) -> bool {
        let same_xy = |a: Point3, b: Point3| (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6;
        moves.windows(3).any(|w| {
            w[0].kind == MoveKind::Rapid
                && w[1].kind == MoveKind::Plunge
                && same_xy(w[0].to, w[1].from)
                && same_xy(w[1].from, w[1].to)
                && (w[1].from.z - (pz + h)).abs() < 1e-4
                && (w[1].to.z - pz).abs() < 1e-4
                && is_arm(&w[2])
        })
    }

    #[test]
    fn helix_prior_plane_retry_and_double_crossing_fallback() {
        let cen = rect(0.0, 0.0, 2.4, 2.4);
        let pass = vec![Point2::new(0.2, 1.2), Point2::new(2.2, 1.2)];
        let passes = [pass];
        let p = base_params(Entry3D::Helix, 3.0);
        let lvl = ctx(&cen, &passes, &p);
        let a = ask(Entry3D::Helix, Point2::new(0.2, 1.2), &passes[0]);
        let seed = |z_hi: f64, z_lo: f64| {
            let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 16.0));
            for y in [0.4, 0.8, 1.2, 1.6, 2.0] {
                b.push(MoveKind::Rapid, Point3::new(0.0, y, z_hi), None);
                b.push(MoveKind::Feed, Point3::new(2.4, y, z_lo), Some(400.0));
            }
            b.push(MoveKind::Rapid, Point3::new(0.2, 1.2, 16.0), None);
            b
        };
        // Prior descents Z 11.5..10.5 cross the elevated bore only -> retries from prev_cut 10.0.
        let mut b = seed(11.5, 10.5);
        let n0 = b.moves().len();
        descend(&mut b, &lvl, &a);
        let added = &b.moves()[n0..];
        assert!(!moves_cross_prior(added, &b.moves()[..n0]), "helix retry must not cross");
        assert!(b.notes().is_empty(), "expected clean helix retry, not fallback: {:?}", b.notes());
        assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.arc.is_some() && m.to.z < m.from.z));
        // Prior descents Z 9.9..9.4 cross both elevated and prev_cut helices -> stands down with plain-ladder bore note.
        let mut b2 = seed(9.9, 9.4);
        let n2 = b2.moves().len();
        descend(&mut b2, &lvl, &a);
        assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]), "helix stand-down must not cross");
        assert!(b2.notes().iter().any(|n| n.contains("the bore would cross an earlier cut")), "{:?}", b2.notes());
    }

    #[test]
    fn zig_ramp_prior_plane_retry_and_double_crossing_fallback() {
        let cen = rect(0.0, 0.0, 12.0, 6.0);
        let pass = vec![Point2::new(1.0, 3.0), Point2::new(10.0, 3.0)];
        let passes = [pass];
        let p = base_params(Entry3D::Ramp, 3.0);
        let lvl = ctx(&cen, &passes, &p);
        let a = ask(Entry3D::Ramp, Point2::new(1.0, 3.0), &passes[0]);

        // Elevated zig crosses prior descent Z 11.5..10.5 -> retries from prev_cut 10.0.
        let mut b = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
        b.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 11.5), None);
        b.push(MoveKind::Feed, Point3::new(5.0, 5.5, 10.5), Some(400.0));
        b.push(MoveKind::Rapid, Point3::new(5.0, 5.5, 16.0), None);
        let n0 = b.moves().len();
        descend(&mut b, &lvl, &a);
        let added = &b.moves()[n0..];
        assert!(!moves_cross_prior(added, &b.moves()[..n0]));
        assert!(b.notes().is_empty(), "expected zig retry without fallback: {:?}", b.notes());
        assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

        // Both elevated and prev_cut zig cross Z 9.9..9.4 -> stands down to fallback.
        let mut b2 = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
        b2.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 9.9), None);
        b2.push(MoveKind::Feed, Point3::new(5.0, 5.5, 9.4), Some(400.0));
        b2.push(MoveKind::Rapid, Point3::new(5.0, 5.5, 16.0), None);
        let n2 = b2.moves().len();
        descend(&mut b2, &lvl, &a);
        assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
        assert!(b2.notes().iter().any(|n| n.contains("the ramp would cross an earlier cut")), "{:?}", b2.notes());
    }

    #[test]
    fn diag_ramp_prior_plane_retry_and_double_crossing_fallback() {
        let cen = rect(0.0, 0.0, 12.0, 6.0);
        let pass = vec![Point2::new(9.0, 3.0), Point2::new(11.0, 3.0)];
        let passes = [pass];
        let p = base_params(Entry3D::Ramp, 0.0);
        let lvl = ctx(&cen, &passes, &p);
        let a = ask(Entry3D::Ramp, Point2::new(9.0, 3.0), &passes[0]);

        // Elevated diagonal (1,3)->(9,3) crosses Z 11.5..10.5 -> retries from prev_cut 10.0.
        let mut b = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
        b.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 11.5), None);
        b.push(MoveKind::Feed, Point3::new(5.0, 5.5, 10.5), Some(400.0));
        b.push(MoveKind::Rapid, Point3::new(1.0, 3.0, 16.0), None);
        let n0 = b.moves().len();
        descend(&mut b, &lvl, &a);
        let added = &b.moves()[n0..];
        assert!(!moves_cross_prior(added, &b.moves()[..n0]));
        assert!(b.notes().is_empty(), "expected diag-ramp retry without fallback: {:?}", b.notes());
        assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

        // Both elevated and prev_cut diagonals cross Z 9.9..9.4 -> stands down to fallback.
        let mut b2 = PathBuilder::new(Point3::new(5.0, 0.5, 16.0));
        b2.push(MoveKind::Rapid, Point3::new(5.0, 0.5, 9.9), None);
        b2.push(MoveKind::Feed, Point3::new(5.0, 5.5, 9.4), Some(400.0));
        b2.push(MoveKind::Rapid, Point3::new(1.0, 3.0, 16.0), None);
        let n2 = b2.moves().len();
        descend(&mut b2, &lvl, &a);
        assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
        assert!(b2.notes().iter().any(|n| n.contains("the ramp would cross an earlier cut")), "{:?}", b2.notes());
    }

    #[test]
    fn arc_entry_prior_plane_retry_and_double_crossing_fallback() {
        let cen = rect(0.0, 0.0, 20.0, 10.0);
        let pass = vec![Point2::new(10.0, 5.0), Point2::new(16.0, 5.0)];
        let passes = [pass];
        let p = base_params(Entry3D::Arc, 3.0);
        let lvl = ctx(&cen, &passes, &p);
        let a = ask(Entry3D::Arc, Point2::new(10.0, 5.0), &passes[0]);

        // Prior descent Z 11.5..10.5 crosses the arc lead behind (10, 5) -> retries from prev_cut 10.0.
        let mut b = PathBuilder::new(Point3::new(8.5, 1.0, 16.0));
        b.push(MoveKind::Rapid, Point3::new(8.5, 1.0, 11.5), None);
        b.push(MoveKind::Feed, Point3::new(8.5, 9.0, 10.5), Some(400.0));
        b.push(MoveKind::Rapid, Point3::new(8.5, 9.0, 16.0), None);
        let n0 = b.moves().len();
        descend(&mut b, &lvl, &a);
        let added = &b.moves()[n0..];
        assert!(!moves_cross_prior(added, &b.moves()[..n0]));
        assert!(b.notes().is_empty(), "expected arc retry without fallback: {:?}", b.notes());
        assert!(has_retry_plunge(added, 10.0, 2.0, |m| m.kind == MoveKind::Feed && m.to.z < m.from.z && m.to.x > m.from.x));

        // Prior descent Z 9.9..9.4 crosses both elevated and prev_cut arcs -> stands down to fallback.
        let mut b2 = PathBuilder::new(Point3::new(9.2, 1.0, 16.0));
        b2.push(MoveKind::Rapid, Point3::new(9.2, 1.0, 9.9), None);
        b2.push(MoveKind::Feed, Point3::new(9.2, 9.0, 9.4), Some(400.0));
        b2.push(MoveKind::Rapid, Point3::new(9.2, 9.0, 16.0), None);
        let n2 = b2.moves().len();
        descend(&mut b2, &lvl, &a);
        assert!(!moves_cross_prior(&b2.moves()[n2..], &b2.moves()[..n2]));
        assert!(b2.notes().iter().any(|n| n.contains("the arc entry would cross an earlier cut")), "{:?}", b2.notes());
    }

    #[test]
    fn zig_fallback_keeps_approach_angle_on_transitions() {
        let cen = rect(0.0, 0.0, 20.0, 10.0);
        let pass = vec![Point2::new(1.0, 5.0), Point2::new(18.0, 5.0)];
        let passes = [pass];
        let mut p = base_params(Entry3D::Helix, 2.0);
        p.links.ramp_angle = 10.0;
        let lvl = ctx(&cen, &passes, &p);
        let mut a_plain = ask(Entry3D::Helix, Point2::new(1.0, 5.0), &passes[0]);
        let mut a_trans = ask(Entry3D::Helix, Point2::new(1.0, 5.0), &passes[0]);
        a_plain.transition = false;
        a_trans.transition = true;
        assert_eq!(zig_fallback(&lvl, &a_plain), zig_fallback(&lvl, &a_trans));
    }
}
