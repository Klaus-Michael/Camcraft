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
use super::rest_standing::standing;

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
    let rapid_z = if add_margin { (z0 + ap.plunge_height).min(lvl.tz.max(z0)) } else { z0 };
    b.push(MoveKind::Rapid, Point3::new(xy.x, xy.y, rapid_z), None);
    if rapid_z > z0 {
        b.push(MoveKind::Plunge, Point3::new(xy.x, xy.y, z0), Some(ap.plunge(lvl.p.plunge_feed)));
    }
}

/// Commit `emit` onto `b` only if it stands (it answers `true`) and none of
/// its added moves cross prior moves of `b`.
pub(super) fn commit_clear(b: &mut PathBuilder, emit: impl FnOnce(&mut PathBuilder) -> bool) -> bool {
    let n0 = b.moves().len();
    let mut trial = b.clone();
    if emit(&mut trial) && !moves_cross_prior(&trial.moves()[n0..], &trial.moves()[..n0]) {
        *b = trial;
        return true;
    }
    false
}

/// Post the zig `plan` (its stretch, its count, its top plane), planned
/// again at `angle` from the stock that stands along it now where that is
/// higher (#8610): a taller zig can take a longer stretch, so it is read
/// again. `false`, nothing posted: no room to ramp from there.
pub(super) fn push_zig_at(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, plan: (&[Point2], usize, f64), angle: f64, add_margin: bool) -> bool {
    const LIFTS: usize = 8;
    let (mut pre, mut n, mut z) = (plan.0.to_vec(), plan.1, plan.2);
    let mut lifts = 0;
    loop {
        let top = standing(b, lvl, &pre, 0.0, z);
        if top <= z {
            break;
        }
        lifts += 1;
        match zig(lvl, a, angle, top) {
            Ok((p2, n2)) if lifts <= LIFTS => (pre, n, z) = (p2, n2, top),
            _ => return false,
        }
    }
    traverse(b, lvl, a.entry);
    rapid_to_descent(b, lvl, a.entry, z, add_margin || lifts > 0);
    push_zig(b, &pre, n, z, lvl.z, lvl.p.links.approach.descent_feed(lvl.p.feed));
    true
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
    commit_clear(b, |t| push_zig_at(t, lvl, a, (pre, n, zf), angle, a.restart))
        || prior_plane(lvl, a, true, zf).is_some_and(|pz| {
            zig(lvl, a, angle, pz).is_ok_and(|(pre2, n2)| commit_clear(b, |t| push_zig_at(t, lvl, a, (&pre2, n2, pz), angle, true)))
        })
}

/// The diagonal ramp from `z0`. `false`, nothing posted: stock stands over
/// `z0` along it (#8610) - from its top the one chord would be steeper.
fn push_diag_ramp_at(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, leg: Point2, s: Point2, z0: f64, add_margin: bool) -> bool {
    let p = lvl.p;
    let ap = &p.links.approach;
    let (entry, z) = (a.entry, lvl.z);
    if standing(b, lvl, &[s, entry], 0.0, z0) > z0 {
        return false;
    }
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
    true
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
/// caller stands down to `fallback`. An arc whose start plane is under the
/// stock that stands along it now, or whose capped sweep leaves more than
/// one stepdown of that stock to the axial drop, stands down too (#8610).
pub(super) fn try_push_arc(b: &mut PathBuilder, lvl: &LevelCtx, a: &Ask, l: &ArcLead, leg: Point2, z0: f64) -> bool {
    let (p, ap) = (lvl.p, &lvl.p.links.approach);
    let (fd, pf) = (ap.descent_feed(p.feed), ap.plunge(p.plunge_feed));
    let clear = |b: &PathBuilder, l: &ArcLead, z: f64| {
        let top = standing(b, lvl, &[l.start, a.entry], 0.0, lvl.z);
        top <= z && top - l.top <= p.stepdown + 1e-6
    };
    if clear(b, l, z0) && commit_clear(b, |t| {
        if lvl.kept && (leg.x != l.start.x || leg.y != l.start.y) {
            traverse(t, lvl, l.start);
        }
        push_arc_lead(t, l, lvl.tz, z0, fd, pf);
        true
    }) {
        return true;
    }
    prior_plane(lvl, a, false, z0).is_some_and(|pz| {
        arc_from(lvl, a, pz).is_ok_and(|l2| {
            (ap.center_cutting || l2.top >= pz - 1e-6)
                && clear(b, &l2, pz)
                && commit_clear(b, |t| {
                    traverse(t, lvl, l2.start);
                    rapid_to_descent(t, lvl, l2.start, pz, true);
                    push_vertical_arc(t, &l2, fd, pf);
                    true
                })
        })
    })
}

#[cfg(test)]
#[path = "descent_retry_tests.rs"]
mod tests;
