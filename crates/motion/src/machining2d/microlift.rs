//! The microlift return (M11.4 C round 4): the HSM plan's link between
//! two biting pieces of its spiral (`adaptive::lift` proved it: inside
//! the center area, its swept disc over cleared stock only, crossing no
//! other return and no entry orbit). Posted as feeds: a climb to its
//! lift over the floor (`adaptive::MICROLIFT`, or a multiple of it where
//! the returns below would cross), the lifted traverse
//! (straight, or routed through its via points), and the ramp down
//! along the next piece's own air lead (the spiral's path there, so the
//! descent reads only the air the plan read) - the tool never drags its
//! end face over the floor it just cut and never rides the walls to get
//! there: the lifted, non-cutting return of trochoidal and adaptive
//! clearing (Otkur & Lazoglu 2007, Int. J. Mach. Tools Manuf. 47). The
//! ramp's run is ours.

use crate::cl::{MoveKind, PathBuilder, lattice};
use crate::geo2d::Point2;
use crate::geometry::Point3;

use super::adaptive::Return;
use super::levels::Motion;

/// A ramp runs this many times its rise (about 18 degrees).
pub(super) const RUN_PER_RISE: f64 = 3.0;

/// The return's vertices from `a` (on the plane): each XY point with its
/// height over the plane, lattice-snapped. Up along `ret.up` (straight up
/// where it is empty), across at its lift through `ret.via` to the
/// ramp's top, down `ret.down` by its own length (ending on the next
/// pass's start) - a one-point `down` descends along the traverse's own
/// last run.
pub(super) fn profile(a: Point2, ret: &Return) -> Vec<(Point2, f64)> {
    let mut out = vec![(a, 0.0)];
    let Some(&e) = ret.down.last() else { return out };
    let snap = |p: Point2| Point2::new(lattice(p.x), lattice(p.y));
    let seg = |w: &[Point2]| (w[1].x - w[0].x).hypot(w[1].y - w[0].y);
    let hz = lattice(ret.lift);
    if ret.high {
        // Over the retract plane: the feeds start at the ramp's top.
        let mut out = vec![(snap(ret.down[0]), hz)];
        let total: f64 = ret.down.windows(2).map(seg).sum();
        let mut acc = 0.0;
        for w in ret.down.windows(2) {
            acc += seg(w);
            let f = if total > 1e-12 { (acc / total).min(1.0) } else { 1.0 };
            out.push((snap(w[1]), lattice(hz * (1.0 - f))));
        }
        return out;
    }
    // A polyline from `from` walked by its own length, the height running
    // from `h0` to `h1`.
    let ramp = |out: &mut Vec<(Point2, f64)>, from: Point2, pts: &[Point2], (h0, h1): (f64, f64)| {
        let mut poly = vec![from];
        poly.extend_from_slice(pts);
        let total: f64 = poly.windows(2).map(seg).sum();
        let mut acc = 0.0;
        for w in poly.windows(2) {
            acc += seg(w);
            let f = if total > 1e-12 && total.is_finite() { (acc / total).min(1.0) } else { 1.0 };
            out.push((snap(w[1]), lattice(h0 + (h1 - h0) * f)));
        }
    };
    // The climb.
    let top = ret.up.last().copied().unwrap_or(a);
    if ret.up.is_empty() {
        out.push((snap(a), hz));
    } else {
        ramp(&mut out, a, &ret.up, (0.0, hz));
    }
    // The traverse, all at the lift but a one-point ramp's last run.
    let mut trav: Vec<Point2> = ret.via.clone();
    trav.push(ret.down[0]);
    if ret.down.len() >= 2 {
        for &q in &trav {
            out.push((snap(q), hz));
        }
        ramp(&mut out, ret.down[0], &ret.down[1..], (hz, 0.0));
        return out;
    }
    let mut poly = vec![top];
    poly.extend_from_slice(&trav);
    let total: f64 = poly.windows(2).map(seg).sum();
    let fall = (ret.lift * RUN_PER_RISE).min(total);
    let mut acc = 0.0;
    for w in poly.windows(2) {
        let l = seg(w);
        // The ramp's top, where it falls inside this leg.
        let c = total - fall;
        if c > acc + 1e-9 && c < acc + l - 1e-9 && l.is_finite() {
            let t = (c - acc) / l;
            out.push((snap(Point2::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t)), hz));
        }
        acc += l;
        let h = if fall > 1e-12 { hz * ((total - acc) / fall).clamp(0.0, 1.0) } else { 0.0 };
        out.push((snap(w[1]), lattice(h)));
    }
    if let Some(last) = out.last_mut() {
        *last = (snap(e), 0.0);
    }
    out
}

/// The plunge law's two hands for the returns' axial descents (the
/// review of #8527): the fallback descends as the plain join does, at
/// the plunge feed, and its landing is proved before anything posts.
/// `land` reads the moves already posted and returns true where the
/// full tool disc at the lead, down to the plane, is not proved
/// against them - the law cannot prove the landing and the named
/// refusal stays; `descend` posts the plain join's dive: its own
/// plunge feed and its own guards. Provenance: this crate's plunge
/// law (`plunge_law`, `descent_dive`, `machining3d::descent`).
pub(crate) struct PlungeLaw<'l> {
    pub land: &'l (dyn Fn(&PathBuilder, Point2) -> bool + 'l),
    pub descend: &'l (dyn Fn(&mut PathBuilder, Point2) + 'l),
}

/// Feed from where the tool stands on plane `z` along [`profile`] onto
/// the next pass's start on plane `z`. The plain join's own descent
/// carries the fallback: the planar dive at the plunge feed, and the
/// full-disc landing law over the material top.
pub(super) fn link(b: &mut PathBuilder, ret: &Return, z: f64, mat_top: f64, m: &Motion) {
    let hz = crate::fed_retract::switch_z(&m.links.approach, mat_top, m.hop_z);
    let land = |pb: &PathBuilder, e: Point2| crate::plunge_law::disc_into_solid(pb, e, z, mat_top, m.tool_r());
    let descend = |pb: &mut PathBuilder, e: Point2| super::descent_dive::feed_down(pb, e, z, mat_top, m, m.plunge_feed);
    let law = PlungeLaw { land: &land, descend: &descend };
    link_at_retract(b, ret, z, m.hop_z, m.feed, hz, m.links.approach.retract_feed, &law);
}

fn push_prof(b: &mut PathBuilder, prof: &[(Point2, f64)], z: f64, hop_z: f64, feed: f64, high: bool, ret_lift: (f64, Option<f64>)) {
    if high {
        // Up, across and down to the lift (fed to switch height if retract_feed is set, #4719).
        let Some(&(top, hz)) = prof.first() else { return };
        let hop = hop_z.max(z + hz);
        crate::fed_retract::lift_up(b, hop, ret_lift.0, ret_lift.1);
        b.push(MoveKind::Rapid, Point3::new(top.x, top.y, hop), None);
        b.push(MoveKind::Rapid, Point3::new(top.x, top.y, lattice(z + hz)), None);
    }
    for &(p, dz) in prof.iter().skip(1) {
        let zz = if dz > 0.0 { lattice(z + dz) } else { z };
        b.push(MoveKind::Feed, Point3::new(p.x, p.y, zz), Some(feed));
    }
}

fn try_prof(b: &mut PathBuilder, prof: &[(Point2, f64)], z: f64, hop_z: f64, feed: f64, high: bool, ret_lift: (f64, Option<f64>)) -> bool {
    if high && prof.len() < 2 {
        return false;
    }
    let mut probe = PathBuilder::new(b.at());
    push_prof(&mut probe, prof, z, hop_z, feed, high, ret_lift);
    if super::arc_cross::moves_cross_prior(probe.moves(), b.moves()) {
        return false;
    }
    push_prof(b, prof, z, hop_z, feed, high, ret_lift);
    true
}

/// [`link`] on bare numbers: the hop plane a `high` return rides and
/// the cutting feed (the 3-D ladder's per-level port, `machining3d::hsm`).
/// `law` is the caller's plain-join descent (the review of #8527).
pub(crate) fn link_at(b: &mut PathBuilder, ret: &Return, z: f64, hop_z: f64, feed: f64, law: &PlungeLaw) {
    link_at_retract(b, ret, z, hop_z, feed, hop_z, None, law);
}

#[allow(clippy::too_many_arguments)] // the review of #8527 adds the caller's plain-join law beside the link's own numbers
fn link_at_retract(b: &mut PathBuilder, ret: &Return, z: f64, hop_z: f64, feed: f64, hz: f64, retract_feed: Option<f64>, law: &PlungeLaw) {
    let at = b.at();
    let Some(end) = ret.down.last().or(ret.via.last()).or(ret.up.last()).copied() else {
        return;
    };
    let prior = b.moves();
    // Nearest earlier horizontal cut plane strictly above `z` (scanned
    // before this level's own moves so same-level plateaus never ratchet).
    let first_at_z = prior.iter().position(|m| m.kind != MoveKind::Rapid && (m.to.z - z).abs() <= 1e-6).unwrap_or(prior.len());
    let gap = prior[..first_at_z]
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - m.to.z).abs() <= 1e-6 && m.from.z > z + 1e-6)
        .map(|m| m.from.z - z)
        .reduce(f64::min);
    if let Some(g) = gap
        && g <= 0.02
    {
        let hop = hop_z.max(z + 0.1);
        crate::fed_retract::lift_up(b, hop, hz, retract_feed);
        b.push(MoveKind::Rapid, Point3::new(end.x, end.y, hop), None);
        (law.descend)(b, end);
        return;
    }
    let lift = match gap {
        Some(g) if g <= 1.5 + 1e-2 || ret.lift >= g - 1e-2 => {
            let ceil = g - 0.01;
            let denom = ret.lift.max(1.5);
            lattice((ret.lift * ceil / denom).max(0.005)).min(lattice(ceil))
        }
        _ => ret.lift,
    };
    let adjusted = Return { lift, ..ret.clone() };
    let prof = profile(Point2::new(at.x, at.y), &adjusted);
    if try_prof(b, &prof, z, hop_z, feed, adjusted.high, (hz, retract_feed)) {
        return;
    }
    if adjusted.high {
        let hop = hop_z.max(z + lift);
        crate::fed_retract::lift_up(b, hop, hz, retract_feed);
        b.push(MoveKind::Rapid, Point3::new(end.x, end.y, hop), None);
        (law.descend)(b, end);
        return;
    }
    // Issue #8419 (the review of #8527): a crossing low return falls
    // back to a full retract for that one return instead of refusing
    // the operation - the shape the planner's plain join rides (the
    // 3-D ladder's `None` join) and the proved high return takes:
    // lift to the retract plane, rapid across to the lead, and back
    // down as the plain join descends - at the plunge feed, through
    // the plain join's own dive with its guards. The retract plane
    // (`hop_z`, the caller's retract-or-clearance plane) carries the
    // traverse above the part; a low return's own scaled lift is no
    // proved landing plane and never rides the traverse. The landing
    // is tested, not the crossing: the full tool disc at the lead
    // down to the plane against the moves already posted. Where the
    // law cannot prove the landing, the named refusal stays and
    // nothing posts - an unproved post is never emitted.
    let hop = hop_z.max(z + lift);
    if (law.land)(b, end) {
        b.note_once(crate::approach::MICROLIFT_REFUSAL);
        return;
    }
    crate::fed_retract::lift_up(b, hop, hz, retract_feed);
    b.push(MoveKind::Rapid, Point3::new(end.x, end.y, hop), None);
    (law.descend)(b, end);
}

#[cfg(test)]
#[path = "microlift_tests.rs"]
mod tests;
